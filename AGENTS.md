# Findex for Windows (`findexwin`) 项目规则

## 仓库结构
- `core/`：跨平台多模态语义引擎（Swift `findex-engine` helper + `FindexKit` 便携层）与 Tauri 2 Liquid Glass 桌面壳（`core/shell/`）。
- `indexer/`：跨平台 Rust 全盘文件名与正文 Trigram 检索引擎（`findex-index`），Windows 支持：
  - L2（提权路径）：NTFS `$MFT` + `USN Journal`；
  - L1（免提权默认路径）：并发 `FindFirstFileExW(FIND_FIRST_EX_LARGE_FETCH)` + `ReadDirectoryChangesW`；
  - Windows Named Pipes IPC、代际 `mmap` 持久化防锁死、`findex-index ocr`（WinRT `Windows.Media.Ocr`）。
- `.github/workflows/windows-packages.yml`：Windows CI/打包工作流（支持 x64 / arm64）。
- `docs/windows-architecture.md`：Windows 移植架构设计与模块边界说明。

## 工作与安全约定
- 严禁提交 `.sign-id`、`.env`、证书私钥、构建产物（`target/`、`build.noindex/`、`Vendor/`、`node_modules/`、`dist/`、`dist-windows/`）。
- 在 Windows 上，所有后台启动的子进程（`findex-index.exe serve`、`git.exe` 等）必须携带 `CREATE_NO_WINDOW`（`0x0800_0000`）。
- `indexer` 内部路径统一使用 UTF-8 正斜杠单根（Windows 为 `/C:/...`），所有 OS 边界转换收敛在 `indexer/src/os/`；Tauri 壳规范化路径必须剥离 `\\?\` / `\\?\UNC\` verbatim 前缀。
- 默认分支为 `main`；未经明确要求，不擅自推送远端或发布新 tag。
