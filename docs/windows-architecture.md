# Windows Architecture (`findexwin`)

本文档记录 `findexwin` 在 Windows 平台上的核心架构设计与跨进程契约，作为维护 `indexer/`、`core/` 和 `core/shell/` 的技术参考。

## 1. 统一内部路径模型

`findex-index` 内部索引、前缀过滤、Git 忽略、内容分段与 overlay 均运行在以 `/` 分隔的 UTF-8 虚拟根路径下：

- Windows 驱动器路径：`C:\Users\Alice\doc.txt` ↔ `/C:/Users/Alice/doc.txt`
- 卷根目录：`D:\` ↔ `/D:`
- 长路径（>240 字符）与扩展前缀：`\\?\C:\...` 与 `\\?\UNC\server\share\...` 在进入内部模型前统一剥离；调用 Win32 API 时按需重新补全 `\\?\`
- UNC 网络路径：`\\server\share\dir\file.txt` ↔ `//server/share/dir/file.txt`

对应实现位于 `indexer/src/os/mod.rs`（`win_to_internal`、`internal_to_win`、`win_with_long_prefix`）。

## 2. 双层磁盘索引与实时监听

### L2：提权 NTFS 快速通道 (`indexer/src/os/windows_ntfs.rs`)
- **全量扫描**：通过 `CreateFileW("\\.\C:", ...)` + `FSCTL_QUERY_USN_JOURNAL` + `FSCTL_ENUM_USN_DATA` 直接读取 `$MFT` 记录，在内存中构建父子目录树并产出 `Vec<Listing>`。
- **实时监听**：通过 `FSCTL_READ_USN_JOURNAL` 持续追踪 USN Change Journal。
  - 利用 `OpenFileById` + `GetFinalPathNameByHandleW(FILE_NAME_NORMALIZED | VOLUME_NAME_DOS)` 将父目录 FRN 解析为 `/C:/...` 并缓存（上限 50,000 条）。
  - 对普通文件修改仅发送 `flags: 0` 的单目录重列事件，避免全盘递归扫描。
  - 当检测到目录的 `USN_REASON_RENAME_OLD_NAME | USN_REASON_RENAME_NEW_NAME | USN_REASON_FILE_DELETE` 时，失效该目录及其 `old/` 子树缓存，并向父目录发送 `MUST_SCAN_SUBDIRS`。
  - 若父目录 FRN 在竞态删除中已失效（`OpenFileById` 返回 `INVALID_HANDLE_VALUE`），跳过该条记录，由存活祖先目录的删除事件负责收敛。

### L1：无提权通用回退 (`indexer/src/os/windows.rs`)
- 当 `FSCTL_ENUM_USN_DATA` / `FSCTL_QUERY_USN_JOURNAL` 返回 `ERROR_ACCESS_DENIED` 或目标卷非 NTFS（如 exFAT/FAT32/ReFS）时自动回退。
- 使用 `FindFirstFileExW`（配合 `FindExInfoBasic` 与 `FIND_FIRST_EX_LARGE_FETCH`）并发扫描目录，并通过 `ReadDirectoryChangesW` 监听目录变动。
- 解析 `FILE_NOTIFY_INFORMATION` 时使用 `std::mem::offset_of!(FILE_NOTIFY_INFORMATION, FileName)`（12 字节，避免尾部对齐填充导致的 `size_of - 2 == 14` 偏移错位）并逐 `u32` 安全解码头部字段。

## 3. 代际 `mmap` 持久化 (`indexer/src/index.rs`)

Windows 无法覆写正在被进程 `mmap` 映射的 `index.bin`。`findexwin` 采用代际写入：

1. 将新快照写入 `index.<next_gen>.bin`。
2. 原子替换指针文件 `index.current`（通过 `index.current.tmp` → `atomic_replace`）。
3. 进程切换为新映射后调用 `cleanup_old_generations`，删除旧 `index.<gen>.bin` / `index.bin` 与临时文件。
4. 启动加载优先解析 `index.current`，不存在时兼容回退至旧版 `index.bin`。

## 4. Named Pipes IPC 契约

- 命名规则：`\\.\pipe\findex-index-<fnv1a64>`。
- 哈希输入：将数据目录路径按 `win_to_internal` 规范化（去 `\\?\` / `\\?\UNC\`、转 `/`、合并连续 `/`、大写盘符、去尾 `/`、转 ASCII 小写）后计算 FNV-1a 64-bit（offset basis `0xcbf2_9ce4_8422_2325`，prime `0x0100_0000_01b3`）。
- 两端一致性：`indexer/src/os/mod.rs::pipe_name` 与 `core/shell/src-tauri/src/disk_index.rs::pipe_name` 均通过单元测试断言路径 `C:\Users\Alice\AppData\Local\Findex\DiskIndex` 及其多种变形统一映射到 `\\.\pipe\findex-index-060933eb9533c1ae`。
- 停止服务：Tauri Shell 通过向 Named Pipe 发送 `{"op":"stop"}` 优雅通知守护进程退出。

## 5. WinRT 离线 OCR 桥接

- `findex-index.exe ocr <image>` 调用 Windows 内置 `Windows.Media.Ocr.OcrEngine`（`windows 0.61` crate，同步 `.get()` 获取 WinRT `IAsyncOperation` 结果）。
- `core/Sources/FindexKit/Platform/Portable/Images+Portable.swift` 在 `#if os(Windows)` 下按 `FINDEX_INDEX_BIN` → 可执行文件同目录 `findex-index.exe` → `PATH` 的顺序定位工具；若存在则 `OCR.isAvailable` 为 `true`，并分块读取 stdout 避免管道死锁，失败时静默返回空串以保护索引流程。

## 6. Tauri 2 Shell 与 NSIS 安装包

- **混合检索与降级**：`session.rs` 规范化 Windows `\\?\` 与混合斜杠路径进行 RRF 去重；当 `findex-index` 暂不可用且用户已配置语义目录时自动降级为纯语义模式。
- **硬件授权指纹**：`license.rs` 读取 `HKLM\SOFTWARE\Microsoft\Cryptography\MachineGuid`（`KEY_WOW64_64KEY`），支持构建期环境变量 `FINDEX_PURCHASE_URL`。
- **托盘与窗口**：`tray_icon.rs` 读取 `SystemUsesLightTheme` 为深色任务栏自动反色图标（保留红点徽标）；`main.rs` 的 `resolve_tray_popover_position` 在底部任务栏自动向上展开面板。
- **静态运行库与打包布局**：`indexer/.cargo/config.toml` 与 `core/shell/src-tauri/.cargo/config.toml` 均为 MSVC 目标启用 `+crt-static`。`package-windows.sh` 将 `findex-engine.exe`、`findex-index.exe`、`ffmpeg.exe`、`ffprobe.exe` 与所需 DLL 统一放入 `helper/` 目录，并由 `notices.py` 将 `findex-index` 的 `LICENSE` 与正常 Rust 依赖合并写入 `THIRD-PARTY-NOTICES.txt`。
- **卸载清理**：`windows/hooks.nsh` 在卸载时清理 `%LOCALAPPDATA%\Findex\{Models,index,DiskIndex}` 及旧版 `Findex` 目录。
