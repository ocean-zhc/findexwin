# Contributing to Findex

Thank you for your interest in contributing to Findex!

## Getting Started

1. Open an issue before starting large changes so we can align on scope and design.
2. Keep pull requests focused on one fix or feature, and explain the motivation clearly.
3. Keep everything local and privacy-first: avoid adding telemetry, cloud uploads, or unnecessary network calls.

## Local Checks

- Rust disk indexer: `cargo test --manifest-path indexer/Cargo.toml --locked`
- Tauri shell backend: `cargo test --manifest-path core/shell/src-tauri/Cargo.toml --locked`
- Tauri shell frontend: `pnpm --dir core/shell/frontend run typecheck && pnpm --dir core/shell/frontend run test && pnpm --dir core/shell/frontend run build`
- Swift core & engine: `swift test --package-path core`
- Helper & policy checks: `./core/scripts/test-disk-index-kit.sh`, `./core/scripts/test-disk-index-model.sh`, `./core/scripts/test-update-policy.sh`, `./core/scripts/test-localization.sh`
- Website: `npm --prefix website run typecheck && npm --prefix website run build`

## Reporting Bugs

Please include your macOS version, chip/memory, Findex version, steps to reproduce, and what you expected.
Before attaching logs, review them for personal file names or search queries.
