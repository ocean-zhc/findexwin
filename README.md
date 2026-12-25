# Findex for Windows

<p align="center">
  <strong>100% 免费开源本地多模态语义检索 + 全盘毫秒级文件名/全文即时搜索（Windows x64 / ARM64）</strong>
</p>

<p align="center">
  <a href="https://findexmac.com/win"><strong>Windows 官网：findexmac.com/win</strong></a> ·
  <a href="https://findexmac.com/"><strong>macOS 官网：findexmac.com</strong></a> ·
  <a href="https://github.com/ocean-zhc/findexmac">macOS 开源仓库</a> ·
  <a href="LICENSE">MIT License</a>
</p>

<p align="center">
  <strong>永久免费 · MIT 开源 · 无试用期、无付费墙、无激活码 · 完全本地离线</strong>（原付费结账与授权校验已永久锁定关闭）
</p>

## 官网与开源仓库

- **Windows 官网**：[https://findexmac.com/win](https://findexmac.com/win)
- **macOS 官网**：[https://findexmac.com/](https://findexmac.com/)
- **Windows 仓库**：[https://github.com/ocean-zhc/findexwin](https://github.com/ocean-zhc/findexwin)
- **macOS 仓库**：[https://github.com/ocean-zhc/findexmac](https://github.com/ocean-zhc/findexmac)
- **开源协议**：[MIT License](LICENSE)（所有功能永久免费开放，不设试用期限，无需注册账号或输入密钥）

## 架构概览

| 组件 | 路径 | 技术栈 | 职责 |
| :--- | :--- | :--- | :--- |
| 桌面外壳 | `core/shell/` | Tauri 2 + React + TypeScript + Liquid Glass | 系统托盘、全局热键、混合检索 RRF 融合、快速预览、NSIS 安装包 |
| 语义引擎 | `core/` | Swift 6.4 (`findex-engine.exe`) + `llama.cpp` (Vulkan/CPU) | EmbeddingGemma 2 多模态向量索引、音视频/PDF/文档解析、经由 `findex-index.exe ocr` 调用 WinRT OCR |
| 全盘检索服务 | `indexer/` | Rust (`findex-index.exe`, `+crt-static`) | 统一 `/C:/...` 虚拟路径模型、L2 NTFS `$MFT`/`USN` 与 L1 无提权 `FindFirstFileExW`/`ReadDirectoryChangesW` 双层引擎、代际 `mmap`、Named Pipes IPC、离线 WinRT OCR |

更多内部设计细节见 [docs/windows-architecture.md](docs/windows-architecture.md)。

## 核心特性

- **双层 Windows 磁盘索引**：
  - **L2（提权 / NTFS 快速通道）**：`FSCTL_ENUM_USN_DATA` 枚举 `$MFT` + `FSCTL_READ_USN_JOURNAL` 增量追踪，并通过 `OpenFileById` + `GetFinalPathNameByHandleW` 将父目录 FRN 精确解析为目录级变更事件（目录重命名/删除时自动清理子树缓存）。
  - **L1（普通权限 / 通用卷回退）**：遇到 `ERROR_ACCESS_DENIED` 或非 NTFS 卷时自动回退至 `FindFirstFileExW(LARGE_FETCH)` + `ReadDirectoryChangesW`。
- **代际 `mmap` 持久化**：写入 `index.<gen>.bin` 并原子切换 `index.current`，避开 Windows 下覆写正在映射文件的锁定问题，切换完成后清理旧代际文件。
- **跨进程 IPC**：使用按数据目录 FNV-1a 64-bit 派生的 Windows Named Pipe（`\\.\pipe\findex-index-<hash>`），`indexer` 与 Tauri Shell 共享完全一致的路径归一化算法。
- **内置离线 OCR**：`findex-index.exe ocr <image>` 调用 Windows WinRT `Windows.Media.Ocr.OcrEngine`，无需外部模型或联网；Swift 语义引擎在 Windows 下自动桥接。
- **原生 Windows 体验**：适配 `Ctrl` / `Alt` / `Shift` 快捷键文案、`在资源管理器中显示`、任务栏深浅色托盘图标反色、底部任务栏向上弹出，以及 NSIS 卸载清理 `%LOCALAPPDATA%\Findex`。
- **完全离线与免费开源**：无试用期、无付费墙、无授权校验请求，全部索引与检索在本机完成。

## Windows 本地构建步骤

在 Visual Studio Developer 环境（Git for Windows Bash）中执行，需提前安装 Swift 6.4、Rust (`x86_64-pc-windows-msvc` / `aarch64-pc-windows-msvc`)、Node.js、`pnpm`、MSYS2（编译 LGPL `ffmpeg`）与 Vulkan SDK 1.4+：

```bash
# 1. 在 MSYS2 MINGW64 / CLANGARM64 shell 中编译精简版 LGPL ffmpeg
core/scripts/build-ffmpeg.sh

# 2. 在 VS Developer + Git Bash 中确保 MSVC 工具链优先于 Git coreutils
export PATH="$(dirname "$(command -v cl)"):$PATH"
core/scripts/fetch-vendor.sh
core/scripts/build-llama.sh
core/scripts/package-windows.sh
```

安装包输出至 `core/shell/src-tauri/target/release/bundle/nsis/`，可通过以下脚本做静默安装与端到端校验：

```bash
MODELS=/path/to/models core/scripts/check-windows-package.sh \
  core/shell/src-tauri/target/release/bundle/nsis/*-setup.exe
```

## GitHub Actions CI

工作流位于 [.github/workflows/windows-packages.yml](.github/workflows/windows-packages.yml)，支持 `v*` tag 自动触发及手动 `workflow_dispatch`（可选 `x64` / `arm64` / `all`）。

## 数据目录与环境变量

- **索引与模型目录**：`%LOCALAPPDATA%\Findex\{Models,index,DiskIndex}`
- **`FINDEX_INDEX_BIN`**：运行期可选覆盖 `findex-index.exe` 路径（用于 OCR 与磁盘搜索辅助调试）

## 请我喝杯咖啡 ☕

Findex 坚持以 MIT 协议完全免费开源，所有功能永久免费、无试用期、无付费墙。如果它帮你找回过重要文件、省下了不少时间，欢迎点个 **Star ⭐**，或者自愿请作者喝杯咖啡，支持 macOS 与 Windows 双端持续维护与迭代：

<table>
  <tr>
    <td align="center">
      <img src="docs/donate-wechat.jpg" width="220" alt="微信赞赏码（zseawin）" /><br />
      <strong>微信赞赏（WeChat Pay）</strong>
    </td>
    <td align="center">
      <img src="docs/donate-alipay.jpg" width="220" alt="支付宝赞赏码（ocean）" /><br />
      <strong>支付宝（Alipay）</strong>
    </td>
  </tr>
</table>

> 完全自愿 · 无论是否赞赏，都享有完全一致的全部功能。

## 许可证与致谢

本项目以 [MIT License](LICENSE) 开源，永久免费使用。完整第三方许可证声明见 [core/Resources/Acknowledgements.txt](core/Resources/Acknowledgements.txt) 与安装包内的 `THIRD-PARTY-NOTICES.txt`。
