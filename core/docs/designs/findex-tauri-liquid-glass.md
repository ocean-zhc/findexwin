# Findex Tauri Shell: Liquid Glass UI & Rust DiskIndex Integration

*   **Author:** zseawin
*   **Status:** Approved (EGM Goldfish Spec Review Resolved)
*   **Date:** 2026-12-11

--------------------------------------------------------------------------------

## Overview

Findex is a local desktop file search application combining two complementary search engines in a single query interface:

1.  **Semantic Multimodal Engine (`findex-engine`):** A Swift binary (`core/Sources/findex-engine/`) running Google DeepMind's EmbeddingGemma 2 model locally via `llama.cpp` to match meaning across text, screenshots, images, PDFs, audio, video, and source code. It indexes only the user-selected semantic folders under `~/Library/Application Support/core/` on macOS.
2.  **Disk-Wide Fast Index (`findex-index`):** A Rust daemon/CLI (`indexer/`, built to `indexer/target/release/findex-index` and bundled on macOS as `Contents/Helpers/findex-index`) using FSEvents and `getattrlistbulk` on macOS to maintain a disk-wide filename index plus a Git-aware readable text/symbol content index under `~/Library/Application Support/Findex/DiskIndex/`.

Previously, the unified Findex interface combining both engines existed only in the native macOS SwiftUI/AppKit target (`core/Sources/FindexApp/`), while the cross-platform Tauri 2 shell (`core/shell/`) used plain vanilla HTML/CSS/JS (`core/shell/ui/`) that talked only to `findex-engine search-service` and had no `findex-index` integration, no bilingual localization, and multiple macOS blocks.

This specification refactors `core/shell/` into a React 19, TypeScript, Tailwind CSS v4, and WebGL2 Liquid Glass desktop shell (`https://liquidglass.onemorethink.dev/r/liquid-glass.json` installed verbatim) backed by a Rust `SearchSession`, direct `findex-index.sock` socket transport, capability-gated media streaming (`findex-media://`), native macOS clipboard (`NSPasteboard`), and bilingual `en`/`zh-Hans` localization—with upstream `ocean-zhc/findexmac` auto-updates removed.

## The Problem

1.  **Legacy Vanilla Web UI & Incompatible Stack:** `core/shell/ui/` consists of four independent imperative DOM apps (`index.html`/`panel.js`, `window.html`/`window.js`, `settings.html`/`settings.js`, `setup.html`/`setup.js`). It lacks React 19, Tailwind CSS v4, and the `@/` import alias required to install and run `liquidglass.onemorethink.dev`.
2.  **Missing Integrated Search & Session Parity in Tauri:** `core/shell/src-tauri/` lacks `findex-index` integration, `Automatic` multi-engine search, Reciprocal Rank Fusion (RRF), source evidence badges (`Meaning`, `Name`, `Content`, `Symbol`, `Recent`), metadata filters (`DiskIndexFilters`), UTF-16 highlighting for `findex-index` UTF-8 byte offsets, recent search history, and shared live state between the floating hotkey panel and the main search window.
3.  **macOS Launch Blocks, Stubs & Fork Safety Risks:** `options.rs` aborts on macOS when `--index` is omitted and falls back to Linux XDG directories; `clipboard.rs` returns `Err` for `copy_file` on macOS; `editors.rs` misses `/Applications/*.app` editors and macOS line-jump launchers; `tauri.conf.json` enables `withGlobalTauri: true` and hardcodes upstream `ocean-zhc/findexmac` update feeds/pubkeys; and `assetProtocol` scope only covers semantic roots (breaking thumbnails/previews for whole-disk `findex-index` hits unless widened dangerously).
4.  **WebGL2 GPU & Focus Constraints:** `liquidglass.onemorethink.dev` snapshots behind-glass DOM nodes and renders them via WebGL2 canvases (`dom-snapshot.ts` + `engine.ts`). Creating WebGL2 glass instances inside 50–120 scrolling result rows hurts scrolling frame rates, and launching `qlmanage -p` on macOS steals window focus and triggers `WindowEvent::Focused(false)` panel dismissal.

## Goals

*   **Verbatim Liquid Glass UI Installation:** Install all 31 files from `https://liquidglass.onemorethink.dev/r/liquid-glass.json` (`@ui-sdk/core@0.1.0-beta.13`, `@ui-sdk/react@0.1.0-beta.13`) unmodified into `core/shell/frontend/src/components/liquid-glass/`, verified byte-for-byte via SHA-256 checksums.
*   **Constant `O(1)` WebGL2 GPU Budget:** Apply Liquid Glass components strictly to persistent floating chrome and active overlays (`GlassInput`, `GlassTabs`, `GlassButton`, `GlassButtonGroup`, `GlassCard`, `GlassPopover`, `GlassSelect`, `GlassDropdownMenu`, `GlassDialog`, `GlassToaster`, `GlassActionButton`, `GlassBadge`, `Switch`, `Checkbox`, `RangeSlider`), keeping scrollable result rows in lightweight HTML DOM that scrolls behind sticky frosted headers/footers.
*   **Unified Rust `SearchSession` & Direct `findex-index.sock` Client:** Connect directly to `findex-index.sock` via Tokio `UnixStream` (auto-launching `<findex-index> serve` detached if offline; never stopping the shared daemon on exit), orchestrate `findex-engine` + `findex-index` in Rust, perform RRF merging and metadata filtering, convert UTF-8 byte match offsets to UTF-16 indices, and broadcast full state snapshots across `panel` and `main`.
*   **Safe Whole-Disk Media Serving:** Replace direct `asset:` exposure of user files with `findex-media://localhost/{thumb,file}/<token>` backed by a bounded LRU `MediaRegistry` (512 tokens max, minted solely from active `SearchSession` hits).
*   **Native macOS Parity & Bilingual Support:** Support `en` (first-launch default) and `zh-Hans` across React UI and tray menus, `light`/`dark`/`system` themes, macOS `NSPasteboard` file copy via `objc2-app-kit`, macOS `~/Library/Application Support/Findex` helper defaults, and editor line-jump opening matching `CodeEditors.swift`.
*   **Zero Upstream Auto-Update Risk:** Remove `tauri-plugin-updater` and upstream `ocean-zhc/findexmac` feed/pubkey entries completely.

## Non-Goals

*   Modifying the SwiftUI/AppKit target (`core/Sources/FindexApp/`), `core/Package.swift`, or `core/build.sh`.
*   Editing any file inside `core/shell/frontend/src/components/liquid-glass/`.
*   Implementing OS-desktop pixel refraction outside the WebView bounds (WebGL2 refracts HTML DOM behind glass chrome inside the window; window translucency relies on Tauri's transparent window settings).
*   Implementing DOM windowing/virtualization for `>500` results (`limit=50` per DiskIndex page plus `Load More` keeps rendered row counts bounded without virtual-scroll complexity).
*   Executing Windows NSIS or Linux `.deb`/AppImage packaging on macOS (non-macOS code remains cleanly gated behind `#[cfg(...)]` and verified structurally).

## Critical User Journeys (CUJs)

### CUJ 1: Unified Search, Filtering & Preview in Main Window (`?view=window`)
*   **Given**: Findex launches on macOS (or browser preview mode). First-launch language is `"en"`, switchable to `"zh-Hans"` in Settings or transiently via `?lang=zh-Hans`. Even if no semantic `findex-engine` folders are configured yet, `findex-index` searches accessible disks immediately in `Automatic` / `Names` / `Content` / `Regex` / `Symbols` / `Query` / `Recent` modes.
*   **When**: The user types a query (including CJK IME composition), clicks category tabs (`All`, `Screenshots`, `Images`, `Documents`, `Video`, `Audio`, `Code`, `Folders`, `Other`) or `⌘1`..`⌘7`, clicks a result's evidence badge (`Meaning`, `Name`, `Content`, `Symbol`, `Recent`), or opens the `Filters` `GlassPopover`.
*   **Then**: Intermediate IME composition never dispatches premature searches or `embed_ahead` calls. Committed queries update Rust `SearchSession`, bump `generation`, abort stale lanes, run parallel DiskIndex + Findex searches, merge results via RRF, mint `findex-media://` tokens, and display rows with UTF-16-safe match highlighting and a `GlassCard` right preview pane.

### CUJ 2: Floating Hotkey Panel (`?view=panel`) & `⌘O` Hand-off
*   **Given**: User presses global shortcut (`⇧⌘Space` on macOS, `Ctrl+Shift+Space` elsewhere).
*   **When**: The `780px` floating panel expands (`56px` -> `480px`, or `640px` during inline big preview on `Space` / `⌘Y`), user navigates with `↑`/`↓`, copies with `⌘C`, or presses `⌘O` (Expand).
*   **Then**: `⌘C` copies the file URL natively via `NSPasteboard` (macOS). Pressing `⌘O` hides `panel` and opens `main` hydrated directly from the shared Rust `SearchSession` snapshot (preserving query, mode, filters, results, loaded page count, and selection without restarting searches).

### CUJ 3: Bilingual Settings, Setup & Fork Safety (`?view=settings|setup|code-folders`)
*   **Given**: User opens Settings (`⌘,`) or Onboarding (`setup` / `code-folders`).
*   **When**: User changes Language (`English` / `简体中文`), Theme (`System` / `Light` / `Dark`), folders, exclusions, index hours, shortcut, or code editor.
*   **Then**: Settings save atomically (`settings.json.new` -> `settings.json`), `"settings-changed"` syncs all open WebViews and tray menus, and Storage displays macOS index/model sizes with upstream updates disabled.

## Technical Plan (Architecture)

```mermaid
flowchart LR
  subgraph ReactSPA["Vite + React 19 + Tailwind v4 SPA (core/shell/dist/)"]
    Router["App.tsx (?view=window|panel|settings|setup|code-folders)"]
    IME["Pure IME Guard (ime.ts)"]
    LG["Liquid Glass Chrome (components/liquid-glass/*)"]
    I18N["i18n (en / zh-Hans) + Theme (light / dark)"]
    Router --> IME
    Router --> LG
    Router --> I18N
  end

  subgraph RustShell["Tauri 2 Rust Backend (core/shell/src-tauri/)"]
    Session["session.rs (SearchSession, RRF, Filters, Epoch)"]
    DiskIndex["disk_index.rs (UnixSocket findex-index.sock, UTF-16 map)"]
    Findex["helper.rs (findex-engine search-service / index-service / model)"]
    Media["media.rs (findex-media:// LRU Tokens, Thumbnails, Range)"]
    Mac["clipboard.rs / editors.rs / options.rs (macOS Native)"]
    Session --> DiskIndex
    Session --> Findex
    Session --> Media
    Session --> Mac
  end

  ReactSPA -- "Tauri invoke (no withGlobalTauri)" --> Session
  Session -- "session-state & settings-changed events" --> ReactSPA
  ReactSPA -- "findex-media://localhost/{thumb,file}/<token>" --> Media
  DiskIndex <-- "Per-lane UnixStream NDJSON" --> FDaemon["findex-index serve daemon"]
  Findex <-- "NDJSON stdio" --> DHelper["findex-engine helper"]
```

### 1. Single-SPA Frontend & Verbatim Liquid Glass Integration
*   **Routing (`index.html`):** Single entrypoint parsing `URLSearchParams`:
    *   `view=window` (default when `view` omitted) -> `SearchWindow.tsx`
    *   `view=panel` (optional `&fills=1` or `&fills` for Wayland full-screen positioning) -> `SearchPanel.tsx`
    *   `view=settings` -> `SettingsView.tsx`
    *   `view=setup` -> `SetupView.tsx` (`codeMode = false`)
    *   `view=code-folders` -> `SetupView.tsx` (`codeMode = true`)
    *   Optional transient preview overrides: `&lang=en|zh-Hans` (applies to UI without overwriting persisted `settings.json`), `&theme=light|dark|system`, `&big=1` (dev snapshot flag).
*   **Verbatim Kit Policy:** Every file from `https://liquidglass.onemorethink.dev/r/liquid-glass.json` is written unmodified under `core/shell/frontend/src/components/liquid-glass/`. `App.tsx` wraps routes in a React `ErrorBoundary` and attaches a window-level `webglcontextlost` listener (setting `data-glass-fallback="true"` on `<html>` so all controls degrade gracefully to Tailwind CSS glass surfaces if WebGL2 fails or loses context).
*   **Domain Terminology:**
    *   **Weaker matches:** `findex-engine` semantic search marks hits scoring below half the top semantic score as `weaker` (`strong` count splits `hits`). `session_toggle_weaker` reveals or hides those weaker semantic matches.
    *   **`embed_ahead`:** Sends `{ "op": "embed_ahead", "q": text, "code": is_code }` to `findex-engine search-service` immediately on committed typing (before the 120 ms debounce fires `op: "search"`) so the EmbeddingGemma 2 vector is pre-computed by the time `search` runs.
    *   **`Recent` mode vs `Recent` badge vs `recent_searches`:** `recent_searches` is the persisted list of up to 10 past search strings shown as home starter pills; `mode = "recent"` executes DiskIndex `op: "recent"` returning recently opened/modified files tagged with the `Recent` evidence badge.
    *   **`Query` mode:** Exposes DiskIndex's full inline query language (`type:image size:>5mb mtime:<7d ext:rs regex:fn\s+\w+ sym:foo src/**/*.rs !test/`) without automatic semantic search, omitting `limit` so inline `limit:` works.
    *   **`UpdateChannelPolicy`:** Upstream Findex update checks/downloads are permanently stripped (`configured: false`); UI explains clearly in Settings that fork updates are disabled to protect custom local changes.

### 2. Direct `findex-index.sock` Client (`core/shell/src-tauri/src/disk_index.rs`)
*   **Executable Discovery (`resolve_executable`):** Checks in order:
    1. `--disk-index <path>` CLI override (`Options.findex-index`)
    2. `<exe_dir>/../Helpers/findex-index` (macOS `.app/Contents/Helpers/findex-index`)
    3. `<exe_dir>/findex-index` (`Contents/MacOS/findex-index`)
    4. `<exe_dir>/helper/findex-index`
    5. `<workspace_root>/indexer/target/release/findex-index` (checked via `FINDEX_INDEX_BIN` env or relative repo paths when running `cargo run`)
    6. `~/.local/bin/findex-index`
*   **Socket Path & Auto-Launch (`#[cfg(unix)]`):**
    *   Socket path: `~/Library/Application Support/Findex/DiskIndex/findex-index.sock` on macOS; `$XDG_DATA_HOME/indexer/findex-index.sock` (or `~/.local/share/indexer/findex-index.sock`) on Linux.
    *   Connects via `tokio::net::UnixStream::connect(&sock)`. On `NotFound` or `ConnectionRefused`, acquires a process-local async `Mutex` startup guard, spawns `<findex-index> serve` detached (`stdin/stdout/stderr = null`), and retries every 50 ms for up to 2.0 s. Never sends `"stop"` to the shared daemon on quit.
    *   On `#[cfg(not(unix))]`, `DiskIndexClient::request` returns `Err(DiskIndexError::Unavailable)`.
*   **Framing, Protocol & Offsets:**
    *   Request JSON max 65,536 bytes; response NDJSON line max 32 MiB (`33_554_432` bytes); default timeout 15 s (per `DiskIndexClient.swift`).
    *   Always sets `offset` (never `cursor`); sets `limit = Some(50)` for all modes except `query` (`None`). Pagination advances only when `response.next` satisfies `next > sent_offset`.
    *   Polymorphic `read` field modeled as `#[serde(untagged)] pub enum DiskIndexRead { Files(usize), GitReady(bool) }`.
    *   **UTF-8 to UTF-16 Mapping:** `findex-index` emits `match.col` and `match.ranges` (`[[start_byte, end_byte]]`) as **0-based half-open `[start, end)` UTF-8 byte offsets into `match.text`**. Rust converts each byte index to a UTF-16 code-unit offset via `utf8_byte_to_utf16(text, byte_idx)` (clamping `byte_idx <= text.len()` and snapping to valid UTF-8 char boundaries if mid-codepoint) and returns `ranges_utf16: Vec<[usize; 2]>` + `col_utf16: usize`. JS slices `match.text` cleanly and renders plain React `<span>`/`<mark>` nodes (zero `innerHTML`).

### 3. Unified Rust `SearchSession` & RRF Engine (`core/shell/src-tauri/src/session.rs`)
*   **Empty Folder Support:** Unlike `findex-engine`-only legacy mode, empty `settings.folders` still allows searching accessible disks via `findex-index` cleanly (`SearchWindow` shows results and optionally links "Add Folders for Meaning Search…" on home). First-launch Setup still opens once until `set_up = true` unless `--roots` or `--debug-window` is passed.
*   **Lanes & Monotonic Epoch (`generation: u64`):**
    *   Any call to `set_query`, `set_mode`, `set_filters`, `refresh`, or `cancel_composition` increments `generation` and aborts all active Tokio search tasks (closing in-flight DiskIndex `UnixStream`s immediately to stop slow greps!).
    *   `automatic` runs 3 async tasks under `generation`:
        1. `findex-engine`: sends `embed_ahead` immediately, waits 120 ms, sends `{"op": "search", "q": query, "code": is_code_query, "meaning": true, "limit": 120}` (skipped cleanly with no error banner if `findex-engine` binary is absent or semantic folders are empty).
        2. `disk_index_names`: waits 180 ms (unless `immediate`), sends `op: "search"`, `q: trimmed_query (+ " git:<git>")`, `offset: 0`, `limit: 50`, filters, `git: true`, `boost`, `near`.
        3. `disk_index_content`: waits 180 ms (unless `immediate`), sends `op: "grep"`, `q: "" (+ " git:<git>")`, `pattern: query`, `mode: "literal"`, `offset: 0`, `limit: 50`, `case`, `context`, `per_file: 20`, `defs: true`, `git: true`.
    *   `meaning`: runs `findex-engine` only (`matchedMeaning` hits only), temporarily clearing `git` and `hide_ignored` filters per `SearchSession.swift:38-42`.
    *   `names | content | regex | symbols | query | recent`: runs single DiskIndex lane (`content` also runs `findex-engine` `meaning: false` keyword/OCR search if `findex-engine` is ready).
*   **RRF Merge & Canonical Path Dedup:**
    *   Canonical key normalizes symlinks (`std::fs::canonicalize(path)` fallback to cleaned lexical path), applies Unicode NFC (or macOS case-insensitive lowercase comparison map keyed on `canonical.to_lowercase()` while keeping display path intact).
    *   Within `DiskIndex` hits (`names` + `content`), deduplicate rows and merge/sort `matches` by `(line, col_utf16)`.
    *   RRF score per hit: sum over active engines (`semantic`, `findex-index`) of `1.0 / (60.0 + (rank_0_based as f64 + 1.0))` (matching Swift's `1 / (60 + Double(index + 1))`). Tie-break by lexical path ascending.
    *   Semantic-only hits (`findex-index == None`) are checked by `accepts(filters)` (matching `CombinedSearchResult.swift:150-202`: canonical scope prefix, non-empty `git`/`hide_ignored` -> false, `kind` file check, `ext`/`type` union, SI size `1e3`/`1e6`/`1e9`/`1e12`, mtime age `s/m/min/h/d/w/mo/y`, inclusive `>`/`<` and `..` ranges).
    *   Pagination (`session_load_more`): fetches next `offset` from each engine lane where `next > prev_offset`, appends to that lane's cache, and recomputes the RRF merged list stably.
*   **Status Polling (`disk_index_status_refresh`):** If `findex-index` `status` returns `"ok": false, "error": "indexing: ..."` or `content_pending > 0`, polls every 3 s and triggers an immediate re-run once indexing settles (`DiskIndexModel.swift:366-374`).

### 4. Capability-Gated `findex-media://` (`core/shell/src-tauri/src/media.rs`)
*   **Token Lifecycle:** `MediaRegistry` maps `u64` / 128-bit hex token strings (generated via `std::time::SystemTime` + monotonic atomic counter + splitmix64/siphash, no external RNG crate needed) to canonicalized `PathBuf` inside an `lru`/bounded `VecDeque` + `HashMap` of capacity 512. Calling `mint(path)` returns the stable token for an already-registered canonical path so re-renders never churn URLs.
*   **URL Format:** Cross-platform safe scheme: Tauri maps custom URI schemes on macOS/Linux to `findex-media://localhost/<route>` and on Windows to `http://findex-media.localhost/<route>`. Frontend builds URLs via helper `mediaUrl(kind, token, query?)` checking `navigator.userAgent` / platform or using `tauri.core.convertFileSrc` pattern / explicit scheme check.
*   **Routes:**
    *   `GET /thumb/<token>?size=<px>` (`px` clamped `32..=512`):
        *   If extension is `png|jpg|jpeg|gif|webp|bmp`, decode via `image` crate (`0.25.10`), resize preserving aspect ratio (`thumbnail(px, px)`), encode JPEG, return `200 image/jpeg`.
        *   On macOS (`#[cfg(target_os = "macos")]`), if extension is `heic|heif|tiff|tif|pdf`, invoke headless `sips -Z <px> -s format jpeg -- <in_path> --out <unique_temp_jpg>` with a RAII temp-file guard and 5 s timeout (`qlmanage` is never called).
        *   If result is `findex-engine` video/PDF render (`render_id`), serve cached JPEG from `findex-engine` `op: "render"` or index previews directory; for `video`/`audio`/other/code, return `404` so UI renders crisp SVG kind icons immediately with zero blocking.
    *   `GET /file/<token>`: Validates token, detects MIME by extension, parses optional `Range: bytes=start-end` header, streams exact slice with `206 Partial Content`, `Accept-Ranges: bytes`, `Content-Range`, and `Content-Length` (or `200 OK` without Range) for `<video>`/`<audio>` `#t=` playback and image inspection.
    *   `read_text_preview(token: String)` Tauri command: verifies `token` in `MediaRegistry`, reads up to 131,072 bytes (`128 KiB`), splits/caps to 500 lines (`truncated: bool`), converts with `String::from_utf8_lossy`, returns structured `TextPreview`.
*   **CSP Note:** `asset:` remains in CSP only for `findex-engine`'s own `<index>/previews` directory compatibility; all user-file thumbnails/media go through `findex-media://`.

### 5. Exact IPC & Data Contracts (Zero-Decision Spec)

All Rust structs crossing Tauri IPC use `#[serde(rename_all = "camelCase")]` unless explicitly tagged for `findex-index` wire compatibility. All commands return `Result<T, String>` (human-readable error message) unless infallible.

```typescript
// core/shell/frontend/src/lib/types.ts (mirrors Rust session.rs / disk_index.rs / settings.rs)
export type SearchMode = 'automatic' | 'meaning' | 'names' | 'content' | 'regex' | 'symbols' | 'query' | 'recent'
export type ResultKind = 'screenshots' | 'images' | 'documents' | 'video' | 'audio' | 'code' | 'folders' | 'other'
export type MatchSource = 'meaning' | 'name' | 'content' | 'symbol' | 'recent'
export type Language = 'en' | 'zh-Hans'
export type ThemeMode = 'system' | 'light' | 'dark'

export interface DiskIndexFilters {
  scope: string
  ext: string
  type: string
  kind: string
  size: string
  mtime: string
  git: string
  caseMode: 'smart' | 'sensitive' | 'insensitive'
  context: number
  boost: boolean
  near: string
  hideIgnored: boolean
}

export interface MatchLineDto {
  line: number
  text: string
  colUtf16: number
  rangesUtf16: [number, number][]
  isDefinition: boolean
  before: string[]
  after: string[]
}

export interface SemanticHitDto {
  kind: string           // screenshot | image | pdf | doc | video | audio | code
  excerpt: string
  place: string | null   // e.g. "p. 3", "0:06", "♪ 0:25", "lines 12–40"
  segment: string        // image | ocr | frame | audio | page | page_image | chunk | lines | cells | name
  loc: number | null
  locEnd: number | null
  focus: number | null
  size: number
  modified: number       // unix seconds
  matchedMeaning: boolean
  matchedWords: boolean
  openTitle: string
  renderArgs: [string, number | null] | null // passed to findex-engine op:"render"
  info: Record<string, unknown>
}

export interface DiskIndexHitDto {
  kind: string           // file | dir | link | other
  size: number | null
  modified: number | null
  git: string | null
  matches: MatchLineDto[]
}

export interface CombinedResultDto {
  id: string             // canonical path
  path: string           // display path
  name: string
  folder: string         // ~ abbreviated folder path
  kind: ResultKind
  sources: MatchSource[]
  mediaToken: string     // MediaRegistry token for findex-media://
  isWeakOnly: boolean    // true when only semantic weaker hit matched
  semantic: SemanticHitDto | null
  file: DiskIndexHitDto | null
}

export interface DiskIndexStatusDto {
  entries: number | null
  dirs: number | null
  indexBytes: number | null
  contentDocs: number | null
  contentSegments: number | null
  contentBytes: number | null
  contentPending: number | null
  fullDiskAccess: boolean | null
  statusError: string | null
  checkingStatus: boolean
  helperPath: string | null
  indexDir: string | null
}

export interface SessionSnapshot {
  generation: number
  query: string
  mode: SearchMode
  filters: DiskIndexFilters
  kindFilter: ResultKind | null
  sourceFilter: MatchSource | null
  selection: string | null
  navigated: boolean
  showWeaker: boolean
  hasMore: boolean
  weakerCount: number
  searching: boolean
  partial: boolean
  contentPending: number
  tookUs: number | null
  error: string | null
  encoder: string
  hasFolders: boolean
  hasCode: boolean
  recentSearches: string[]
  results: CombinedResultDto[]
  findex-indexStatus: DiskIndexStatusDto
}

export interface TextPreview {
  text: string
  truncated: boolean
  lineCount: number
}

export interface OpenWithApp {
  name: string
  path: string
  bundleId: string | null
}
```

*   **Rust Tauri Commands (`main.rs`):**
    *   `session_register_surface(surface: String)` / `session_unregister_surface(surface: String)` (`"panel"` | `"window"`) -> `SessionSnapshot`
    *   `session_snapshot() -> SessionSnapshot`
    *   `session_set_query(query: String) -> SessionSnapshot`
    *   `session_set_mode(mode: SearchMode) -> SessionSnapshot`
    *   `session_set_filters(filters: DiskIndexFilters) -> SessionSnapshot`
    *   `session_set_kind_filter(kind: Option<ResultKind>) -> SessionSnapshot`
    *   `session_set_source_filter(source: Option<MatchSource>) -> SessionSnapshot`
    *   `session_select(id: Option<String>, navigated: bool) -> SessionSnapshot`
    *   `session_move(delta: i32) -> SessionSnapshot`
    *   `session_toggle_weaker() -> SessionSnapshot`
    *   `session_load_more() -> Result<(), String>`
    *   `session_refresh() -> SessionSnapshot`
    *   `session_cancel_composition() -> u64`
    *   `session_open_result(id: String, line: Option<u32>) -> Result<(), String>` (records recent search + sends DiskIndex `op: "open"` + opens file/moment/code editor)
    *   `session_reveal_result(id: String) -> Result<(), String>`
    *   `session_copy_result(id: String, path_only: bool) -> Result<(), String>` (macOS `NSPasteboard` file URL when `path_only == false`)
    *   `session_remove_recent(text: String) -> SessionSnapshot`
    *   `session_clear_recents() -> SessionSnapshot`
    *   `disk_index_status_refresh() -> ()`
    *   `set_language(language: String) -> Result<(), String>` (validates `"en"` | `"zh-Hans"`, saves settings, updates tray menu strings, emits `"settings-changed"`)
    *   `set_theme(theme: String) -> Result<(), String>` (validates `"system"` | `"light"` | `"dark"`, saves settings, emits `"settings-changed"`)
    *   `open_privacy_settings() -> Result<(), String>` (opens `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles` on macOS)
    *   `show_disk_index_helper() -> Result<(), String>` (reveals resolved `findex-index` binary in Finder)
    *   `show_disk_index_folder() -> Result<(), String>` (opens `~/Library/Application Support/Findex/DiskIndex` in Finder)
    *   `read_text_preview(token: String) -> Result<TextPreview, String>`
    *   `open_with_apps(id: String) -> Result<Vec<OpenWithApp>, String>` (macOS `/Applications` + `mdfind`/bundle scan; empty vec elsewhere)
    *   `open_with_app(id: String, app_path: String) -> Result<(), String>` (records recent + DiskIndex `open`, runs `open -a <app_path> -- <file_path>`)
    *   `pick_scope_folder() -> Option<String>` / `pick_near_file() -> Option<String>` (Tauri dialog file/folder pickers for Filters)
*   **Events Emitted by Rust:**
    *   `"session-state"`: Always emits the full `SessionSnapshot` (bounded by `limit=50`/page, ~10–40 KB JSON) whenever query, results, selection, filters, or DiskIndex status changes. Full snapshots eliminate missed incremental patch races when `main` opens or rehydrates.
    *   `"settings-changed"`: Emits `{ language, theme, hotkey, folders, codeFolders, hasCode }`.
*   **macOS Paths & Settings Safety (`options.rs`, `settings.rs`, `main.rs`):**
    *   `findex-engine` index & models on macOS default to `~/Library/Application Support/core/{index.noindex,Models}` (sharing the user's core/Findex semantic index intentionally, while `findex-index.sock` lives in `~/Library/Application Support/Findex/DiskIndex/`; `shell`'s own `settings.json` and logs stay in Tauri's `com.findex.shell` config/log folders so there is zero settings collision). `main.rs::storage()` reuses `options.index_folder()` and `options.models_folder()`.
    *   `Settings::load(path)`: if `path.exists()` and `fs::read` + `serde_json::from_slice` fails (corrupt JSON), copy `path` to `path.with_extension("json.corrupt")` before returning `Settings::default()`. Missing file (`NotFound`) simply returns defaults with no backup file created.
    *   `editors.rs`: Uses unified macOS bundle IDs (`com.microsoft.VSCode`, `com.todesktop.230313mzl4w4u92`, `dev.zed.Zed`, `com.sublimetext.4`, `com.apple.dt.Xcode`, etc.) alongside CLI lookup (`/Applications/<App>.app/Contents/...` + `PATH`) so opening code preserves exact `--line`/`-g`/`<path>:<line>` arguments! Legacy `"vscode"`/`"zed"` settings values map cleanly to the same `Editor` entries.
*   **Keyboard Shortcuts (`SearchWindow.tsx` & `SearchPanel.tsx`):**
    *   `⌘F` / `⌘L`: Focus & select search field
    *   `⌘R`: Refresh session
    *   `↑` / `↓`: Move selection
    *   `↩`: Open selected result (or toggle weaker row in panel)
    *   `⌘↩`: Reveal in Finder
    *   `Space` / `⌘Y`: Toggle inline `QuickPreviewDialog` (in `panel`, expands panel to `640px` or renders `GlassDialog` overlay; `↑`/`↓` step results while open)
    *   `⌘O` (panel): Open in main window sharing session
    *   `⌘1`..`⌘6`: Filter `All`, `Screenshots`, `Images`, `Documents`, `Video`, `Audio`; `⌘7`: Filter `Code` (matching `SearchWindow.swift:230-235`)
    *   `⌘C` (when `navigated` and no text selected): Copy file natively; `⌥⌘C`: Copy file path
    *   `⌘,`: Open Settings; `⌘W`: Close window; `Esc`: Close modal -> clear query -> hide panel.
*   **i18n API (`core/shell/frontend/src/i18n/`):**
    *   Keys extracted from `core/Sources/FindexApp/Resources/{en,zh-Hans}.lproj/*.strings`.
    *   `t(key, ...args)` substitutes Apple format specifiers `%@`, `%lld`, `%1$@`, `%2$@` sequentially/positionally in TypeScript so every existing `.strings` translation works verbatim.
*   **Preserving `debug_report` Contract:** `SearchWindow.tsx` and `SearchPanel.tsx` preserve `--debug-window`, `--debug-query`, `--debug-settings`, `--debug-copy`, `--debug-quit` reporting (`selected`, `results`, `groups`, `preview.tag`, `thumbnails`, `status`/`footer`).

## Alternatives Considered

### Alternative A: Swift `FindexApp` Host + Embedded `WKWebView`
*   **Pros**: Reuses Swift `DiskIndexClient`, `QLPreviewPanel`, `PDFKit`, `AVPlayer`, and `build.sh`.
*   **Cons**: Duplicates UI hosting outside `core/shell/` and requires custom Swift-to-JS message/scheme bridges.
*   **Reason for Rejection**: Rejected by author: explicit selection of Option 2 (Tauri 2 shell + React 19 + Liquid Glass + Rust DiskIndex port).

### Alternative B: Pure Native macOS 26+ SwiftUI Liquid Glass (`NSGlassEffectView` / `.glassEffect()`)
*   **Pros**: Native desktop refraction, minimal RAM, keeps existing Swift views.
*   **Cons**: Does not install or use `https://liquidglass.onemorethink.dev/docs/installation`.
*   **Reason for Rejection**: Rejected by author: explicit requirement to install and build with the `liquidglass.onemorethink.dev` component kit.

## Non-Functional Requirements

*   **Security:** `withGlobalTauri: false`; `findex-media://` LRU token registry prevents arbitrary filesystem reads; external launches (`open`, `sips`, editors) validate paths (reject NUL bytes, verify existence/canonical path) and pass `argv` arrays without shell interpretation; upstream updater completely removed.
*   **Performance:** Zero WebGL2 canvases inside scrollable result rows; `findex-index` uses separate non-blocking Unix socket streams per lane; `findex-media://` uses HTTP `Range` streaming for video/audio.
*   **Availability & Resilience:** `webglcontextlost` fallback to Tailwind CSS glass; graceful degradation when `findex-engine` or `findex-index` binary is missing.

--------------------------------------------------------------------------------

## Detailed Implementation Plan

### Exact Cargo & NPM Dependencies

*   **`core/shell/src-tauri/Cargo.toml` changes:**
    *   Remove `tauri-plugin-updater = "2.13.3"`.
    *   `tokio = { version = "1", features = ["sync", "time", "net", "io-util", "rt"] }`
    *   `image = { version = "0.25.10", default-features = false, features = ["png", "jpeg", "gif", "webp", "bmp"] }`
    *   `[target.'cfg(target_os = "macos")'.dependencies]`:
        *   `objc2 = "0.6.5"`
        *   `objc2-app-kit = { version = "0.3.2", default-features = false, features = ["NSPasteboard"] }`
        *   `objc2-foundation = { version = "0.3.2", default-features = false, features = ["NSArray", "NSString", "NSURL"] }`
*   **`core/shell/frontend/package.json` dependencies:**
    *   Runtime: `react@^19.0.0`, `react-dom@^19.0.0`, `@tauri-apps/api@^2.0.0`, `lucide-react@^0.500.0`, `@ui-sdk/core@0.1.0-beta.13`, `@ui-sdk/react@0.1.0-beta.13`, `clsx@^2.1.1`, `tailwind-merge@^3.0.0`
    *   Dev: `vite@^6.0.0`, `@vitejs/plugin-react@^4.3.4`, `tailwindcss@^4.0.0`, `@tailwindcss/vite@^4.0.0`, `typescript@^5.7.0`, `@types/react@^19.0.0`, `@types/react-dom@^19.0.0`, `vitest@^3.0.0`, `jsdom@^26.0.0`, `@testing-library/react@^16.0.0`, `@types/node@^22.0.0`

### Verbatim Liquid Glass File Manifest (37 Files)

Installed verbatim from `https://liquidglass.onemorethink.dev/r/liquid-glass.json` under `core/shell/frontend/src/components/liquid-glass/`:
`controls/Checkbox.tsx`, `controls/Icon.tsx`, `controls/RangeSlider.tsx`, `controls/Switch.tsx`, `controls/glass/draw.ts`, `controls/glass/physics.ts`, `controls/glass/runtime.ts`, `controls/glass/tokens.ts`, `controls/glass/useGlassCanvas.ts`, `controls/shared.ts`, `dom-snapshot.ts`, `engine.ts`, `glass-accordion.tsx`, `glass-action-button.tsx`, `glass-badge.tsx`, `glass-button-group.tsx`, `glass-button.tsx`, `glass-card.tsx`, `glass-date-reel.tsx`, `glass-dialog.tsx`, `glass-dropdown-menu.tsx`, `glass-gather.ts`, `glass-input.tsx`, `glass-layer.tsx`, `glass-lens.tsx`, `glass-menu.tsx`, `glass-popover.tsx`, `glass-popup.tsx`, `glass-search.tsx`, `glass-select.tsx`, `glass-slide-to-confirm.tsx`, `glass-sweep.ts`, `glass-tabs.tsx`, `glass-toast.tsx`, `glass-wave-model.ts`, `glass-wave-renderer.ts`, `index.ts`. (Verified byte-for-byte SHA-256 match against the fetched registry JSON.)

### Target Scope & File Boundary

1.  `core/.gitignore` (**Modify**): Add `shell/dist/` and `shell/frontend/node_modules/`.
2.  `core/shell/src-tauri/Cargo.toml` & `core/shell/src-tauri/Cargo.lock` (**Modify**): Update crates and lockfile cleanly (`notices.py --locked` compatibility).
3.  `core/shell/src-tauri/build.rs` (**Modify**): `cargo:rerun-if-changed=../dist`.
4.  `core/shell/src-tauri/capabilities/default.json` (**Modify**): Add `"core:window:allow-start-dragging"` alongside `"core:default"`.
5.  `core/shell/src-tauri/tauri.conf.json`, `tauri.macos.conf.json`, `tauri.windows.conf.json` (**Modify**): Rebrand to `Findex` / `com.findex.shell`, `frontendDist: "../dist"`, `devUrl`, `beforeDevCommand`, `beforeBuildCommand`, `withGlobalTauri: false`, strict CSP with `findex-media:`/`data:`/`blob:`, remove `plugins.updater`.
6.  `core/shell/src-tauri/icons/{icon.icns,icon.png,128x128@2x.png,128x128.png,32x32.png,icon.ico}` & `core/shell/src-tauri/src/tray_icon.rs` (**Modify**): Findex brand icons and tray branding.
7.  `core/shell/src-tauri/src/disk_index.rs` (**Create**): Direct `findex-index.sock` client, `resolve_executable`, `index_dir`, `DiskIndexRequest`/`DiskIndexResponse`/`DiskIndexRead`, UTF-8->UTF-16 range conversion, `#[cfg(not(unix))]` stub, unit tests.
8.  `core/shell/src-tauri/src/media.rs` (**Create**): `MediaRegistry` LRU token map (512 cap), `findex-media://` thumbnail/HTTP-Range responder (`image` + macOS `sips` RAII temp), `read_text_preview`, unit tests.
9.  `core/shell/src-tauri/src/session.rs` (**Create**): `SearchSession` actor, multi-lane dispatch, RRF merge, canonical APFS/NFC dedup, `DiskIndexFilters` evaluator, pagination, media token minting, snapshot broadcast, unit tests.
10. `core/shell/src-tauri/src/options.rs` (**Modify**): Remove macOS `--index` exit, add `--disk-index`, add macOS `~/Library/Application Support/core/{index.noindex,Models}` defaults (`index_folder()`, `models_folder()`), macOS helper discovery, unit tests.
11. `core/shell/src-tauri/src/settings.rs` (**Modify**): Add `language` (`"en"`), `theme` (`"system"`), `recent_searches` (max 10), corrupt-file `.corrupt` backup, unit tests.
12. `core/shell/src-tauri/src/clipboard.rs` (**Modify**): Implement macOS `NSPasteboard` file-URL write via `objc2-app-kit` + `MainThreadMarker` on main thread.
13. `core/shell/src-tauri/src/editors.rs` (**Modify**): Add macOS `/Applications` + bundle ID editor discovery with line-jump args + `open_with_apps`/`open_with_app`, unit tests.
14. `core/shell/src-tauri/src/hotkey.rs` (**Modify**): Update Linux D-Bus single-instance name/path from `com.findex.app` to `com.findex.shell`.
15. `core/shell/src-tauri/src/updates.rs` (**Modify**): Fork-safe stub (all network checks disabled; `snapshot()` returns `Value::Null`; `menu_text()` returns `None`).
16. `core/shell/src-tauri/src/status.rs` (**Modify**): Bilingual `en`/`zh-Hans` status strings + structured fields.
17. `core/shell/src-tauri/src/main.rs` (**Modify**): `SIGPIPE` ignore, `findex-media` protocol, `SearchSession`/`MediaRegistry` wiring, SPA `?view=` URLs, macOS overlay titlebar, bilingual tray labels, all new IPC commands, path validation, `storage()` reuse of `options.rs`.
18. `core/scripts/{package-linux.sh,package-windows.sh,check-linux-package.sh,check-windows-package.sh,notices.py}` (**Modify**): Ensure frontend `pnpm build`, updater removal, and Findex product/binary checks remain consistent.
19. `core/shell/frontend/{package.json,vite.config.ts,tsconfig.json,components.json,index.html,public/findex-app-icon.png}` (**Create**).
20. `core/shell/frontend/src/components/liquid-glass/**` (**Create Verbatim**).
21. `core/shell/frontend/src/lib/{utils.ts,types.ts,ime.ts,format.ts,tauri.ts,useSession.ts,theme.ts}` (**Create**).
22. `core/shell/frontend/src/i18n/{en.ts,zh-Hans.ts,index.tsx}` (**Create**).
23. `core/shell/frontend/src/components/{ErrorBoundary.tsx,SearchOptionsPopover.tsx,IndexStatusPopover.tsx,PreviewDetail.tsx,QuickPreviewDialog.tsx,QuerySyntaxDialog.tsx}` (**Create**).
24. `core/shell/frontend/src/views/{SearchWindow.tsx,SearchPanel.tsx,SettingsView.tsx,SetupView.tsx}` + `src/{App.tsx,main.tsx,index.css}` (**Create**).
25. `core/shell/frontend/src/__tests__/{ime.test.ts,format.test.ts,i18n.test.ts}` (**Create**).
26. `core/shell/tests/composition.test.cjs` (**Modify**): Exercise `core/shell/frontend/src/lib/ime.ts` directly.
27. `core/shell/ui/**` (**Delete**): Remove replaced vanilla web assets after `dist/` and tests are green.

### Verification Plan

*   **Rust Unit Tests & Compilation:** `cargo test --manifest-path core/shell/src-tauri/Cargo.toml` and `cargo build --manifest-path core/shell/src-tauri/Cargo.toml` (plus headless binary smoke test with `--debug-window "" --debug-quit --disk-index <indexer_bin>`).
*   **Frontend Checks:** `pnpm --dir core/shell/frontend run typecheck`, `pnpm --dir core/shell/frontend run test`, `pnpm --dir core/shell/frontend run build`.
*   **Node Composition Test:** `node --test core/shell/tests/composition.test.cjs`.
*   **Verbatim Liquid Glass Integrity:** Python SHA-256 verification matching every file in `core/shell/frontend/src/components/liquid-glass/` against `https://liquidglass.onemorethink.dev/r/liquid-glass.json`.
*   **Live Visual Verification:** Headless/browser screenshots across `window` (`zh-Hans` light/dark, home + results + popovers), `panel`, and `settings` with WebGL2 verified and zero console errors.

--------------------------------------------------------------------------------

*Drafted with EGM*
