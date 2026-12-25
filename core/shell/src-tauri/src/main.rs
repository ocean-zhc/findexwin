// Findex's shell for Windows and Linux (tried out on the Mac first): the tray icon, the hotkey, the search panel, the
// window, and the setup and settings windows. The work is Findex's helper, `findex-engine`, run as processes speaking JSON lines
// (helper.rs): `search-service` answers the panel and the window, `index-service` keeps the index current,
// `download-model` fetches the model, `estimate` sizes up folders. The Mac app (Sources/FindexApp) is the reference for
// behavior.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod code;
mod editors;
mod disk_index;
mod helper;
mod hotkey;
mod hours;
mod launch;
mod license;
mod media;
mod moments;
mod options;
mod session;
mod settings;
mod status;
mod tray_icon;
mod updates;
mod watcher;
mod wayland;

use disk_index::DiskIndexClient;
use helper::{IndexService, Launch, ModelDownload, SearchService};
use hotkey::Method;
use media::{MediaRegistry, TextPreview};
use options::{Options, DEFAULT_HOTKEY};
use serde_json::{json, Value};
use session::{DiskIndexFilters, MatchSource, ResultKind, SearchMode, SearchSession, SessionSnapshot};
use settings::Settings;
use status::{tray_menu_labels, Status};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindowBuilder,
    WindowEvent, Wry,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
use watcher::FolderWatcher;

const PANEL_WIDTH: f64 = 780.0;
/// The panel's window, under one name or the other: made anew when the person turns centering on or off.
const PANEL: &str = "panel";
const CENTERED_PANEL: &str = "panel-centered";
const FIELD_HEIGHT: f64 = 56.0;
/// The window's label.
const WINDOW: &str = "main";
/// Liquid Glass menu bar popover window on macOS.
const TRAY_POPOVER: &str = "tray-menu";
const TRAY_POPOVER_WIDTH: f64 = 304.0;
const TRAY_POPOVER_HEIGHT: f64 = 376.0;

/// What the commands and events share.
struct Shell {
    options: Options,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    /// How the panel's shortcut reaches Findex on this desktop (hotkey.rs).
    shortcut: Method,
    /// The desktop places windows itself (GTK on Wayland), so the panel sits where it puts it unless the person has it
    /// centered (Settings): its window then fills the screen and the page places the panel (wayland.rs).
    wayland: bool,
    /// The panel's window now: PANEL, or CENTERED_PANEL when it fills the screen.
    panel_label: Mutex<&'static str>,
    search: Arc<SearchService>,
    session: Arc<SearchSession>,
    media: Arc<MediaRegistry>,
    license: Arc<license::LicenseManager>,
    index: IndexService,
    model: ModelDownload,
    /// The model for the setup window and the tray: {"state": "checking|downloading|waiting|ready|failed", …}.
    model_state: Mutex<Value>,
    /// What indexing is doing, from the index helper's events (status.rs).
    status: Mutex<Status>,
    watcher: Mutex<Option<FolderWatcher>>,
    /// Code search's folders, watched apart: their changes reach the code index a minute after the code goes quiet.
    code_watcher: Mutex<Option<FolderWatcher>>,
    /// The tray menu's items so language and status updates synchronize live.
    status_item: Mutex<Option<MenuItem<Wry>>>,
    search_item: Mutex<Option<MenuItem<Wry>>>,
    open_item: Mutex<Option<MenuItem<Wry>>>,
    folders_item: Mutex<Option<MenuItem<Wry>>>,
    index_item: Mutex<Option<MenuItem<Wry>>>,
    pause_item: Mutex<Option<MenuItem<Wry>>>,
    settings_item: Mutex<Option<MenuItem<Wry>>>,
    quit_item: Mutex<Option<MenuItem<Wry>>>,
    /// The tray's menu, and the waiting update's line in it with a line under it (while one waits).
    tray_menu: Mutex<Option<Menu<Wry>>>,
    tray_menu_closed_at: Mutex<Option<Instant>>,
    update_item: Mutex<Option<(MenuItem<Wry>, PredefinedMenuItem<Wry>)>>,
    /// In-app updates (updates.rs).
    updates: updates::Updates,
    /// What the tray icon shows now (tray_icon.rs): redrawn only when that changes.
    tray_look: Mutex<Option<tray_icon::Look>>,
    /// Whether something draws the tray icon (Linux: a StatusNotifier host on the bus), and when that was last asked.
    #[allow(dead_code)]
    tray_host: Mutex<Option<(bool, std::time::Instant)>>,
    /// When the search service last reloaded the index (while indexing, at most every few seconds).
    reloaded: Mutex<Instant>,
    /// When the index helper's watchdog ended it lately (on a file whose reading ran away).
    watchdog_stops: Mutex<Vec<Instant>>,
    /// The window's size inside its frame, as its page last reported it (GTK's own counts its title bar and shadow).
    window_inner: Mutex<Option<(f64, f64)>>,
    /// A search the panel hands the window (its query, and the kind of results to show): taken when the window opens.
    window_search: Mutex<Option<(String, Option<String>)>>,
    /// An in-window overlay command ("settings", "settings:folders", "folders", "code-folders") to open when the main window loads.
    window_overlay: Mutex<Option<String>>,
    /// Global shortcut registration error, if another app already claimed the configured hotkey.
    hotkey_conflict: Mutex<Option<String>>,
    /// True while onboarding's shortcut step waits for the user to try pressing the global hotkey.
    hotkey_testing: AtomicBool,
    /// Debug runs with setup: the panel's query waits until the first index is in.
    debug_query_sent: AtomicBool,
    /// Quit was chosen: no helper starts again (an index event arriving meanwhile would start the search service).
    quitting: AtomicBool,
    /// The speed check is running (`measure_then_index`): indexing waits for it, so that the two don't share the
    /// processor.
    measuring: AtomicBool,
    /// The model download was run once more after it ended without a final word (model_event).
    model_rerun: AtomicBool,
    /// Folder estimates running (setup's list): the speed check waits for them, for the same reason.
    estimating: AtomicUsize,
    /// A folder was taken out: the next index helper drops its files from the index (`--prune`).
    prune: AtomicBool,
    /// Guards programmatic panel placement and resizing from being recorded as a user drag.
    panel_placing: AtomicBool,
    panel_resizing: AtomicBool,
    panel_placed_pos: Mutex<Option<(i32, i32)>>,
    panel_resized_at: Mutex<Option<Instant>>,
    panel_moved_dirty: AtomicBool,
    logs: PathBuf,
}

impl Shell {
    /// The folders searched: the launch arguments' in dev runs, else the settings'.
    fn folders(&self) -> Vec<String> {
        if !self.options.roots.is_empty() {
            return self.options.roots.iter().map(|root| root.display().to_string()).collect();
        }
        self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).folders.clone()
    }

    /// Code search's folders: the launch arguments' in dev runs, else the settings'.
    fn code_folders(&self) -> Vec<String> {
        if !self.options.code_roots.is_empty() {
            return self.options.code_roots.iter().map(|root| root.display().to_string()).collect();
        }
        self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).code_folders.clone()
    }

    fn is_set_up(&self) -> bool {
        !self.options.roots.is_empty() || self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).set_up
    }

    fn hotkey(&self) -> String {
        let chosen = self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).hotkey.clone();
        self.options.hotkey.clone().unwrap_or(if chosen.is_empty() { DEFAULT_HOTKEY.to_string() } else { chosen })
    }

    /// The shortcut as people read it: the desktop's, once Findex's is there (it may have been changed there).
    fn hotkey_text(&self) -> String {
        #[cfg(target_os = "linux")]
        match self.shortcut {
            Method::Gnome => {
                if let Some(binding) = hotkey::gnome::binding() {
                    return hotkey::gnome::shown(&binding);
                }
            }
            Method::Kde => {
                if let Some(key) = hotkey::kde::current() {
                    return key;
                }
            }
            _ => {}
        }
        shortcut_text(&self.hotkey())
    }

    /// A background helper (indexing, the download), below the person's own programs for the processor.
    /// `download-model`: fetches what's missing of the model, verifies what's there, says done.
    fn download_launch(&self) -> Launch {
        let (source, mirror) = {
            let settings = self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (settings.model_source.clone(), settings.model_mirror_url.clone())
        };
        let mut download = vec!["download-model".to_string()];
        if let Some(models) = &self.options.models {
            download.extend(["--to".to_string(), models.display().to_string()]);
        }
        download.extend(["--source".to_string(), source.clone()]);
        if source == "custom" && !mirror.trim().is_empty() {
            download.extend(["--mirror".to_string(), mirror.trim().to_string()]);
        }
        self.launch(download, "model.log")
    }

    /// `import-model`: validates and imports user-selected local `.gguf` files.
    fn import_model_launch(&self, files: &[String]) -> Launch {
        let mut args = vec!["import-model".to_string()];
        if let Some(models) = &self.options.models {
            args.extend(["--to".to_string(), models.display().to_string()]);
        }
        args.extend(files.iter().cloned());
        self.launch(args, "model.log")
    }

    /// What every helper gets: where the model is, UI language, mirror config, and `FINDEX_DEVICE=cpu` when chosen.
    fn helper_env(&self) -> Vec<(String, String)> {
        let settings = self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        helper_env_for(&self.options, &settings)
    }

    /// `search-service` for the folders and runtime environment as they are now.
    fn search_launch(&self) -> Launch {
        let settings = self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let mut args = vec!["search-service".to_string()];
        args.extend(self.index_arguments());
        args.extend(folder_arguments(&settings, &self.code_folders()));
        args.extend(self.folders());
        Launch {
            program: self.options.helper.clone(),
            args,
            env: helper_env_for(&self.options, &settings),
            log: Some(self.logs.join("search.log")),
            background: false, // it answers typing
        }
    }

    fn launch(&self, args: Vec<String>, log: &str) -> Launch {
        Launch {
            program: self.options.helper.clone(),
            args,
            env: self.helper_env(),
            log: Some(self.logs.join(log)),
            background: true,
        }
    }

    fn index_arguments(&self) -> Vec<String> {
        self.options.index.iter().flat_map(|index| ["--index".to_string(), index.display().to_string()]).collect()
    }

    /// `index-service` for the folders as they are now.
    fn index_launch(&self) -> Launch {
        let settings = self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let mut args = vec!["index-service".to_string(), "--backfill".to_string()];
        if self.prune.swap(false, Ordering::SeqCst) {
            args.push("--prune".into());
        }
        args.extend(self.index_arguments());
        args.extend(folder_arguments(&settings, &self.code_folders()));
        args.extend(self.folders());
        self.launch(args, "index.log")
    }

    /// Where the code index is (deleted when code search is turned off).
    fn code_index_files(&self) -> Vec<PathBuf> {
        let Some(index) = self.options.index_folder() else { return Vec::new() };
        ["", "-wal", "-shm"].iter().map(|end| index.join(format!("code.sqlite{end}"))).collect()
    }

    fn model_ready(&self) -> bool {
        self.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)["state"] == "ready"
    }

    /// The panel sits centered in a window that fills the screen (Settings, on Wayland only).
    fn centers_panel(&self) -> bool {
        self.wayland && self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).center_panel
    }

    /// A dev run: its own index, folders or settings file. It leaves alone what an installed Findex keeps outside its
    /// settings (the entry that opens it at login, GNOME's shortcut), which would otherwise point at the dev build.
    fn dev_run(&self) -> bool {
        self.options.index.is_some() || !self.options.roots.is_empty() || self.options.settings.is_some()
    }

    /// Findex may open at login when not running as a dev sandbox.
    fn opens_at_login(&self) -> bool {
        !self.dev_run()
    }

    /// What the pages show about indexing and the model (status.rs).
    fn snapshot(&self) -> Value {
        let model = self.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let lang = self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).language.clone();
        let has_folders = !self.folders().is_empty();
        let mut snapshot = self.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).snapshot_for_lang(&lang, has_folders, &model);
        snapshot["hasFolders"] = json!(has_folders);
        snapshot["hasCode"] = json!(!self.code_folders().is_empty());
        snapshot["hotkey"] = json!(self.hotkey_text());
        snapshot["update"] = self.updates.snapshot();
        snapshot
    }

    /// Snapshot enriched for the macOS Liquid Glass menu bar popover.
    fn tray_menu_snapshot(&self) -> Value {
        let mut snapshot = self.snapshot();
        let (language, theme, appearance) = {
            let settings = self.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            (settings.language.clone(), settings.theme.clone(), settings.appearance.clone())
        };
        snapshot["language"] = json!(language);
        snapshot["theme"] = json!(theme);
        snapshot["appearance"] = json!(appearance);
        snapshot["license"] = json!(self.license.status());
        snapshot["updateMenu"] = match self.updates.menu_text() {
            Some((text, enabled)) => json!({ "text": text, "enabled": enabled }),
            None => Value::Null,
        };
        snapshot
    }
}

/// What both helpers are told besides the folders: what's skipped in them, and code search's folders.
fn helper_env_for(options: &Options, settings: &Settings) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> =
        options.models.iter().map(|models| ("FINDEX_MODELS".to_string(), models.display().to_string())).collect();
    if settings.processor_only {
        env.push(("FINDEX_DEVICE".to_string(), "cpu".to_string()));
    }
    env.push(("FINDEX_LANG".to_string(), settings.language.clone()));
    env.push(("FINDEX_MODEL_SOURCE".to_string(), settings.model_source.clone()));
    if !settings.model_mirror_url.trim().is_empty() {
        env.push(("FINDEX_MODEL_MIRROR".to_string(), settings.model_mirror_url.trim().to_string()));
    }
    env
}

fn folder_arguments(settings: &Settings, code_folders: &[String]) -> Vec<String> {
    let mut args = Vec::new();
    for folder in &settings.skipped {
        args.extend(["--exclude".to_string(), folder.clone()]);
    }
    for extension in &settings.skip_types {
        args.extend(["--exclude-ext".to_string(), extension.clone()]);
    }
    for folder in code_folders {
        args.extend(["--code-root".to_string(), folder.clone()]);
    }
    for folder in &settings.code_skipped {
        args.extend(["--code-exclude".to_string(), folder.clone()]);
    }
    args
}

// MARK: Commands

fn validate_existing_path(raw: &str) -> Result<PathBuf, String> {
    if raw.is_empty() || raw.contains('\0') {
        return Err("Invalid file path.".into());
    }
    let path = PathBuf::from(raw);
    if !path.exists() {
        return Err("This file is no longer available.".into());
    }
    Ok(path)
}

fn persist_recents(shell: &Shell, recents: Vec<String>) {
    let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if settings.recent_searches != recents {
        settings.recent_searches = recents;
        let _ = settings.save(&shell.settings_path);
    }
}

fn resolved_tauri_theme(theme: &str) -> Option<tauri::Theme> {
    match theme {
        "dark" => Some(tauri::Theme::Dark),
        "light" => Some(tauri::Theme::Light),
        _ => None,
    }
}

fn current_theme(app: &AppHandle) -> String {
    app.state::<Arc<Shell>>().settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).theme.clone()
}

fn apply_native_theme(app: &AppHandle, theme: &str) {
    let native = resolved_tauri_theme(theme);
    for window in app.webview_windows().values() {
        let _ = window.set_theme(native);
    }
}

fn current_appearance(app: &AppHandle) -> String {
    app.state::<Arc<Shell>>().settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).appearance.clone()
}

fn is_dark_for_window(app: &AppHandle, window: &tauri::WebviewWindow) -> bool {
    match current_theme(app).as_str() {
        "dark" => true,
        "light" => false,
        _ => matches!(window.theme().ok(), Some(tauri::Theme::Dark)),
    }
}

fn is_dark_default(app: &AppHandle) -> bool {
    match current_theme(app).as_str() {
        "dark" => true,
        "light" => false,
        _ => app
            .webview_windows()
            .values()
            .find_map(|w| w.theme().ok())
            .is_some_and(|t| matches!(t, tauri::Theme::Dark)),
    }
}

#[cfg(target_os = "macos")]
fn window_effect_radius(label: &str) -> Option<f64> {
    if label == TRAY_POPOVER {
        Some(26.0)
    } else if label == PANEL {
        Some(26.0)
    } else {
        None
    }
}

#[cfg(target_os = "macos")]
fn effects_for_appearance(
    appearance: &str,
    dark: bool,
    radius: Option<f64>,
) -> tauri::utils::config::WindowEffectsConfig {
    use tauri::window::{Color, Effect, EffectState, EffectsBuilder};
    let effects = match appearance {
        "liquid-glass-clear" => vec![Effect::LiquidGlassClear, Effect::HudWindow],
        "frosted-clear" => vec![Effect::HudWindow],
        "frosted" => vec![Effect::Popover],
        _ => vec![Effect::LiquidGlassRegular, Effect::Popover],
    };
    let mut builder = EffectsBuilder::new().effects(effects).state(EffectState::Active);
    if dark {
        match appearance {
            "liquid-glass-clear" => {
                builder = builder.color(Color(15, 20, 34, 148));
            }
            "frosted-clear" | "frosted" => {}
            _ => {
                builder = builder.color(Color(13, 18, 30, 175));
            }
        }
    }
    if let Some(r) = radius {
        builder = builder.radius(r);
    }
    builder.build()
}

#[cfg(target_os = "macos")]
fn tray_effects_for_appearance(
    appearance: &str,
    dark: bool,
) -> tauri::utils::config::WindowEffectsConfig {
    use tauri::window::{Color, Effect, EffectState, EffectsBuilder};
    let effects = match appearance {
        "frosted-clear" => vec![Effect::HudWindow],
        "frosted" => vec![Effect::Popover],
        _ => vec![Effect::LiquidGlassClear, Effect::HudWindow],
    };
    let mut builder = EffectsBuilder::new()
        .effects(effects)
        .state(EffectState::Active)
        .radius(26.0);
    if dark {
        match appearance {
            "liquid-glass-clear" => {
                builder = builder.color(Color(12, 16, 28, 86));
            }
            "frosted-clear" | "frosted" => {}
            _ => {
                builder = builder.color(Color(12, 16, 28, 120));
            }
        }
    }
    builder.build()
}

#[cfg(target_os = "macos")]
fn effects_for_window(
    label: &str,
    appearance: &str,
    dark: bool,
) -> tauri::utils::config::WindowEffectsConfig {
    if label == TRAY_POPOVER {
        tray_effects_for_appearance(appearance, dark)
    } else {
        effects_for_appearance(appearance, dark, window_effect_radius(label))
    }
}

fn apply_native_appearance(app: &AppHandle, appearance: &str) {
    #[cfg(target_os = "macos")]
    {
        for (label, window) in app.webview_windows() {
            if label == CENTERED_PANEL {
                continue;
            }
            let dark = is_dark_for_window(app, &window);
            let _ = window.set_effects(Some(effects_for_window(&label, appearance, dark)));
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, appearance);
}

fn emit_settings_changed(app: &AppHandle, shell: &Shell) {
    let settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let _ = app.emit(
        "settings-changed",
        json!({
            "language": settings.language,
            "theme": settings.theme,
            "appearance": settings.appearance,
            "modelSource": settings.model_source,
            "modelMirrorUrl": settings.model_mirror_url,
            "hotkey": shell.hotkey_text(),
            "folders": shell.folders(),
            "codeFolders": shell.code_folders(),
            "hasCode": !shell.code_folders().is_empty(),
        }),
    );
}

#[tauri::command]
fn session_register_surface(shell: State<'_, Arc<Shell>>, surface: String) -> SessionSnapshot {
    shell.session.register_surface(&surface)
}

#[tauri::command]
fn session_unregister_surface(shell: State<'_, Arc<Shell>>, surface: String) -> SessionSnapshot {
    shell.session.unregister_surface(&surface)
}

#[tauri::command]
fn session_snapshot(shell: State<'_, Arc<Shell>>) -> SessionSnapshot {
    shell.session.snapshot()
}

#[tauri::command]
fn session_set_query(shell: State<'_, Arc<Shell>>, query: String) -> SessionSnapshot {
    shell.session.set_query(query)
}

#[tauri::command]
fn session_set_mode(shell: State<'_, Arc<Shell>>, mode: SearchMode) -> SessionSnapshot {
    shell.session.set_mode(mode)
}

#[tauri::command]
fn session_set_filters(shell: State<'_, Arc<Shell>>, filters: DiskIndexFilters) -> SessionSnapshot {
    shell.session.set_filters(filters)
}

#[tauri::command]
fn session_set_kind_filter(shell: State<'_, Arc<Shell>>, kind: Option<ResultKind>) -> SessionSnapshot {
    shell.session.set_kind_filter(kind)
}

#[tauri::command]
fn session_set_source_filter(shell: State<'_, Arc<Shell>>, source: Option<MatchSource>) -> SessionSnapshot {
    shell.session.set_source_filter(source)
}

#[tauri::command]
fn session_select(shell: State<'_, Arc<Shell>>, id: Option<String>, navigated: bool) -> SessionSnapshot {
    shell.session.select(id, navigated)
}

#[tauri::command]
fn session_move(shell: State<'_, Arc<Shell>>, delta: i32) -> SessionSnapshot {
    shell.session.move_selection(delta)
}

#[tauri::command]
fn session_toggle_weaker(shell: State<'_, Arc<Shell>>) -> SessionSnapshot {
    shell.session.toggle_weaker()
}

#[tauri::command]
fn session_load_more(shell: State<'_, Arc<Shell>>) {
    shell.session.load_more();
}

#[tauri::command]
fn session_refresh(shell: State<'_, Arc<Shell>>) -> SessionSnapshot {
    shell.session.refresh()
}

#[tauri::command]
fn session_cancel_composition(shell: State<'_, Arc<Shell>>) -> u64 {
    shell.session.cancel_composition()
}

#[tauri::command]
fn session_open_result(app: AppHandle, shell: State<'_, Arc<Shell>>, id: String, line: Option<u32>) -> Result<(), String> {
    if !shell.license.is_unlocked() {
        return Err("Trial expired. Please activate Findex with a license key.".into());
    }
    let path = shell
        .session
        .resolve_result_path(&id)
        .ok_or_else(|| "This file is no longer in the current search results.".to_string())?;
    validate_existing_path(&path)?;
    let _ = shell.session.record_recent_search();

    let snapshot = shell.session.snapshot();
    let hit = snapshot.results.into_iter().find(|r| r.id == id);
    hide_panel(app.clone());

    if let Some(target_line) = line {
        shell.session.record_disk_index_open(path.clone());
        return open_code(app, shell, path, target_line);
    }
    if let Some(row) = hit {
        if let Some(sem) = &row.semantic {
            if sem.kind == "code" {
                let code_line = if sem.segment == "lines" {
                    sem.focus.or(sem.loc).unwrap_or(1.0).max(1.0).trunc() as u32
                } else {
                    1
                };
                shell.session.record_disk_index_open(path.clone());
                return open_code(app, shell, path, code_line);
            }
            let page = ((sem.kind == "pdf")
                && (sem.segment == "page" || sem.segment == "page_image")
                && sem.loc.unwrap_or(0.0) > 1.0)
                .then(|| sem.loc.unwrap_or(1.0).trunc() as u32);
            let seconds = ((sem.kind == "video" || sem.kind == "audio")
                && (sem.segment == "frame" || sem.segment == "audio")
                && sem.loc.unwrap_or(0.0) >= 1.0)
                .then(|| sem.loc.unwrap_or(0.0));
            shell.session.record_disk_index_open(path.clone());
            return open_path(app, path, page, seconds);
        }
        if let Some(first_line) = row.file.as_ref().and_then(|f| f.matches.first()).map(|m| m.line as u32) {
            shell.session.record_disk_index_open(path.clone());
            return open_code(app, shell, path, first_line);
        }
    }
    shell.session.record_disk_index_open(path.clone());
    open_path(app, path, None, None)
}

#[tauri::command]
fn session_reveal_result(app: AppHandle, shell: State<'_, Arc<Shell>>, id: String) -> Result<(), String> {
    if !shell.license.is_unlocked() {
        return Err("Trial expired. Please activate Findex with a license key.".into());
    }
    let path = shell
        .session
        .resolve_result_path(&id)
        .ok_or_else(|| "This file is no longer in the current search results.".to_string())?;
    validate_existing_path(&path)?;
    let _ = shell.session.record_recent_search();
    reveal(app, path)
}

#[tauri::command]
fn session_copy_result(
    window: tauri::WebviewWindow,
    shell: State<'_, Arc<Shell>>,
    id: String,
    path_only: bool,
) -> Result<Option<String>, String> {
    if !shell.license.is_unlocked() {
        return Err("Trial expired. Please activate Findex with a license key.".into());
    }
    let path = shell
        .session
        .resolve_result_path(&id)
        .ok_or_else(|| "This file is no longer in the current search results.".to_string())?;
    validate_existing_path(&path)?;
    let _ = shell.session.record_recent_search();
    if path_only {
        #[cfg(target_os = "macos")]
        {
            clipboard::copy_text(&window, &path)?;
            return Ok(None);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = window;
            return Ok(Some(path));
        }
    }
    clipboard::copy_file(&window, Path::new(&path))?;
    Ok(None)
}

#[tauri::command]
fn session_remove_recent(shell: State<'_, Arc<Shell>>, text: String) -> SessionSnapshot {
    shell.session.remove_recent(&text)
}

#[tauri::command]
fn session_clear_recents(shell: State<'_, Arc<Shell>>) -> SessionSnapshot {
    shell.session.clear_recents()
}

#[tauri::command]
fn disk_index_status_refresh(shell: State<'_, Arc<Shell>>) {
    shell.session.refresh_disk_index_status();
}

#[tauri::command]
fn disk_index_restart_daemon(shell: State<'_, Arc<Shell>>) {
    shell.session.restart_disk_index_daemon();
}

#[tauri::command]
fn set_language(app: AppHandle, shell: State<'_, Arc<Shell>>, language: String) -> Result<(), String> {
    if language != "en" && language != "zh-Hans" {
        return Err(format!("Unsupported language: {language}"));
    }
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if settings.language == language {
            return Ok(());
        }
        settings.language = language.clone();
        settings.save(&shell.settings_path).map_err(|e| format!("can't save the settings: {e}"))?;
    }
    refresh_tray_labels(&shell, &language);
    emit_settings_changed(&app, &shell);
    changed(&app);
    Ok(())
}

#[tauri::command]
fn set_theme(app: AppHandle, shell: State<'_, Arc<Shell>>, theme: String) -> Result<(), String> {
    if !matches!(theme.as_str(), "system" | "light" | "dark") {
        return Err(format!("Unsupported theme: {theme}"));
    }
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if settings.theme == theme {
            return Ok(());
        }
        settings.theme = theme.clone();
        settings.save(&shell.settings_path).map_err(|e| format!("can't save the settings: {e}"))?;
    }
    apply_native_theme(&app, &theme);
    apply_native_appearance(&app, &current_appearance(&app));
    emit_settings_changed(&app, &shell);
    Ok(())
}

#[tauri::command]
fn set_appearance(app: AppHandle, shell: State<'_, Arc<Shell>>, appearance: String) -> Result<(), String> {
    if !matches!(
        appearance.as_str(),
        "liquid-glass-clear" | "liquid-glass" | "frosted-clear" | "frosted"
    ) {
        return Err(format!("Unsupported appearance: {appearance}"));
    }
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if settings.appearance == appearance {
            return Ok(());
        }
        settings.appearance = appearance.clone();
        settings.save(&shell.settings_path).map_err(|e| format!("can't save the settings: {e}"))?;
    }
    apply_native_appearance(&app, &appearance);
    emit_settings_changed(&app, &shell);
    Ok(())
}

#[tauri::command]
fn open_privacy_settings(app: AppHandle) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use tauri_plugin_opener::OpenerExt;
        return app
            .opener()
            .open_url("x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles", None::<&str>)
            .map_err(|e| e.to_string());
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Ok(())
    }
}

#[tauri::command]
fn show_disk_index_helper(app: AppHandle, shell: State<'_, Arc<Shell>>) -> Result<(), String> {
    let exe = disk_index::resolve_executable(shell.options.disk_index.as_deref())
        .ok_or_else(|| "Index helper executable was not found.".to_string())?;
    launch::reveal(&app, &exe.display().to_string())
}

#[tauri::command]
fn show_disk_index_folder(app: AppHandle) -> Result<(), String> {
    let dir = disk_index::index_dir().ok_or_else(|| "Disk index folder could not be determined.".to_string())?;
    let _ = std::fs::create_dir_all(&dir);
    launch::open(&app, &dir.display().to_string())
}

#[tauri::command]
fn read_text_preview(shell: State<'_, Arc<Shell>>, token: String) -> Result<TextPreview, String> {
    media::read_text_preview(&shell.media, &token)
}

#[tauri::command]
fn open_with_apps(shell: State<'_, Arc<Shell>>, id: String) -> Result<Vec<editors::OpenWithApp>, String> {
    let path = shell
        .session
        .resolve_result_path(&id)
        .ok_or_else(|| "This file is no longer in the current search results.".to_string())?;
    validate_existing_path(&path)?;
    Ok(editors::open_with_apps(&path))
}

#[tauri::command]
fn open_with_app(app: AppHandle, shell: State<'_, Arc<Shell>>, id: String, app_path: String) -> Result<(), String> {
    if !shell.license.is_unlocked() {
        return Err("Trial expired. Please activate Findex with a license key.".into());
    }
    let path = shell
        .session
        .resolve_result_path(&id)
        .ok_or_else(|| "This file is no longer in the current search results.".to_string())?;
    validate_existing_path(&path)?;
    let _ = shell.session.record_recent_search();
    hide_panel(app);
    shell.session.record_disk_index_open(path.clone());
    editors::open_with_app(&path, &app_path)
}

#[tauri::command]
async fn choose_open_with_app(
    app: AppHandle,
    shell: State<'_, Arc<Shell>>,
    id: String,
) -> Result<bool, String> {
    if !shell.license.is_unlocked() {
        return Err("Trial expired. Please activate Findex with a license key.".into());
    }
    let path = shell
        .session
        .resolve_result_path(&id)
        .ok_or_else(|| "This file is no longer in the current search results.".to_string())?;
    validate_existing_path(&path)?;
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app.dialog().file().set_title("Open With");
    #[cfg(target_os = "macos")]
    {
        dialog = dialog.set_directory("/Applications").add_filter("Applications", &["app"]);
    }
    dialog.pick_file(move |file| {
        let _ = tx.send(file);
    });
    let chosen = rx
        .await
        .ok()
        .flatten()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.display().to_string());
    let Some(app_path) = chosen else {
        return Ok(false);
    };
    let _ = shell.session.record_recent_search();
    hide_panel(app);
    shell.session.record_disk_index_open(path.clone());
    editors::open_with_app(&path, &app_path)?;
    Ok(true)
}

#[tauri::command]
async fn pick_scope_folder(app: AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title("Search Here").pick_folder(move |folder| {
        let _ = tx.send(folder);
    });
    rx.await
        .ok()
        .flatten()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.display().to_string())
}

#[tauri::command]
async fn pick_near_file(app: AppHandle) -> Option<String> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title("Prefer Nearby Files").pick_file(move |file| {
        let _ = tx.send(file);
    });
    rx.await
        .ok()
        .flatten()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.display().to_string())
}

#[tauri::command]
fn copy_text(window: tauri::WebviewWindow, text: String) -> Result<(), String> {
    clipboard::copy_text(&window, &text)
}

/// The panel's and the window's questions for `search-service`.
#[tauri::command]
async fn ask(shell: State<'_, Arc<Shell>>, request: Value) -> Result<Value, String> {
    let op = request.get("op").and_then(Value::as_str).unwrap_or_default();
    if !["search", "embed_ahead", "text", "render", "prewarm", "status", "summaries"].contains(&op) {
        return Err(format!("not a question the panel asks: {op}"));
    }
    shell.search.ask(request).await
}

/// What indexing these folders would take, one answer per folder (`findex-engine estimate --json`): files by kind, the first
/// pass's seconds, the rest of long files, subfolders. For setup.
#[tauri::command]
async fn estimate(shell: State<'_, Arc<Shell>>, folders: Vec<String>, code: Option<bool>) -> Result<Vec<Value>, String> {
    let helper = shell.options.helper.clone();
    // Code folders: what the code index would read in them (its time and size, repository by repository).
    let code = if code == Some(true) { vec!["--code".to_string()] } else { Vec::new() };
    // The index's costs.json: what indexing costs on this computer, once it has indexed enough.
    let index = shell.index_arguments();
    shell.estimating.fetch_add(1, Ordering::SeqCst);
    let answers = tauri::async_runtime::spawn_blocking(move || {
        let mut command = std::process::Command::new(&helper);
        command.arg("estimate").args(&folders).args(&index).args(&code).arg("--json");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let child = command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn()
            .map_err(|error| format!("can't run {}: {error}", helper.display()))?;
        helper::adopt(&child);
        let output = child.wait_with_output().map_err(|error| format!("can't run {}: {error}", helper.display()))?;
        let parsed: Vec<Value> = String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();
        if !output.status.success() && parsed.is_empty() {
            return Err(format!("estimate exited with status {}", output.status));
        }
        Ok(parsed)
    })
    .await;
    shell.estimating.fetch_sub(1, Ordering::SeqCst);
    answers.map_err(|error| error.to_string())?
}

/// What the setup window starts from: the folders it offers, the hotkey, the model, the folders already chosen.
#[tauri::command]
fn setup_info(app: AppHandle, shell: State<'_, Arc<Shell>>) -> Value {
    let offered: Vec<PathBuf> = match &shell.options.offered {
        Some(folders) => folders.clone(),
        None => {
            let paths = app.path();
            [paths.document_dir(), paths.picture_dir(), paths.video_dir(), paths.audio_dir(), paths.desktop_dir(),
             paths.download_dir()]
                .into_iter()
                .filter_map(Result::ok)
                .filter(|folder| folder.is_dir())
                .collect()
        }
    };
    json!({
        "offered": offered.iter().map(|folder| folder.display().to_string()).collect::<Vec<_>>(),
        "chosen": shell.folders(),
        "skipped": shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).skipped.clone(),
        // A first launch asks about code search too when there's code (a step after the folders).
        "codeOffered": if shell.is_set_up() { Vec::new() } else { offered_code(&app, &shell) },
        "setUp": shell.is_set_up(),
        "hotkey": shell.hotkey_text(),
        "hotkeyConflict": shell.hotkey_conflict.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone(),
        "fullDiskAccess": if cfg!(target_os = "macos") {
            json!(crate::disk_index::app_has_full_disk_access())
        } else {
            Value::Null
        },
        "shortcut": {"method": shell.shortcut.name(), "command": hotkey::toggle_command()},
        "model": shell.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone(),
        "state": shell.snapshot(),
        "auto": shell.options.debug_setup,
    })
}

/// Folders chosen in the system's folder picker (none when it's cancelled).
#[tauri::command]
async fn pick_folders(app: AppHandle) -> Vec<String> {
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.dialog().file().set_title("Add Folders").pick_folders(move |folders| {
        let _ = sender.send(folders);
    });
    let picked = receiver.await.ok().flatten().unwrap_or_default();
    picked.into_iter().filter_map(|folder| folder.into_path().ok()).map(|path| path.display().to_string()).collect()
}

/// Setup's folders, kept on leaving its folders step (or on Save, choosing folders later): indexing starts on them at
/// once (once the model is in), while the rest of setup goes on, as on the Mac. `skipped`: folders inside them that
/// aren't searched.
#[tauri::command]
fn apply_setup_folders(app: AppHandle, shell: State<'_, Arc<Shell>>, folders: Vec<String>, skipped: Vec<String>)
    -> Result<(), String> {
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.folders = folders;
        settings.skipped = skipped;
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    apply_folders(&app);
    Ok(())
}

/// Setup's last step, Done (indexing has started already): the first time, Findex opens at login from now on, gets its
/// shortcut on GNOME, and its window comes up.
#[tauri::command]
fn finish_setup(app: AppHandle, shell: State<'_, Arc<Shell>>) -> Result<(), String> {
    let first = !shell.is_set_up();
    if first {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.set_up = true;
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    // The first setup has Findex open at login (it lives in the tray; Settings turns that off), as the Mac app does.
    if first && shell.opens_at_login() {
        if let Err(error) = app.autolaunch().enable() {
            eprintln!("findex-shell: can't open at login: {error}");
        }
        #[cfg(target_os = "linux")]
        repair_login_entry(&app);
    }
    // The first setup adds the shortcut to GNOME's settings; a later one (Choose Folders…) leaves it as the person has
    // it there.
    #[cfg(target_os = "linux")]
    if first && shell.shortcut == Method::Gnome && !shell.dev_run() {
        if let Err(error) = hotkey::gnome::bind(&shell.hotkey(), &hotkey::toggle_command()) {
            set_status(&app, &format!("The shortcut couldn't be added to GNOME's settings: {error}"));
        }
    }
    if let Some(window) = app.get_webview_window("setup") {
        let _ = window.close();
    }
    // The first time, the window comes up: searching starts there while indexing goes on.
    if first && !shell.options.debug_setup {
        later(&app, |app| {
            let _ = show_window(app);
        });
    }
    Ok(())
}

/// Opens a result in its default app: at `page` (a PDF's, from 1) or at `seconds` (a recording's or video's) when that
/// app can be told where.
fn open_path(app: AppHandle, path: String, page: Option<u32>, seconds: Option<f64>) -> Result<(), String> {
    validate_existing_path(&path)?;
    hide_panel(app.clone());
    if (page.is_some() || seconds.is_some()) && moments::open_at(&path, page, seconds) {
        return Ok(());
    }
    launch::open(&app, &path)
}

/// Opens a code result at its line in the editor chosen in Settings (or the first one installed), else in its default
/// app.
fn open_code(app: AppHandle, shell: State<'_, Arc<Shell>>, path: String, line: u32) -> Result<(), String> {
    validate_existing_path(&path)?;
    hide_panel(app.clone());
    let choice = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).code_editor.clone();
    if let Some((editor, program)) = editors::chosen(&choice) {
        match editor.open(&program, &path, line.max(1)) {
            Ok(()) => return Ok(()),
            Err(error) => eprintln!("findex-shell: {} didn't start: {error}", program.display()),
        }
    }
    launch::open(&app, &path)
}

#[cfg(target_os = "linux")]
#[tauri::command]
fn drag_out() {}

#[cfg(not(target_os = "linux"))]
#[tauri::command]
fn drag_out(window: tauri::WebviewWindow, shell: State<'_, Arc<Shell>>, path: String, icon: Option<String>) -> Result<(), String> {
    let resolved = shell
        .session
        .resolve_result_path(&path)
        .ok_or_else(|| "This file is no longer in the current search results.".to_string())?;
    let file = validate_existing_path(&resolved)?;
    let file = if cfg!(windows) {
        PathBuf::from(file.to_string_lossy().replace('/', "\\"))
    } else {
        file
    };
    let image = match icon {
        Some(icon) if !icon.contains('\0') && Path::new(&icon).is_file() => drag::Image::File(icon.into()),
        _ => drag::Image::Raw(include_bytes!("../icons/128x128.png").to_vec()),
    };
    let source = window.clone();
    window
        .run_on_main_thread(move || {
            let started = drag::start_drag(&source, drag::DragItem::Files(vec![file]), image, |_, _| {},
                                           drag::Options::default());
            if let Err(error) = started {
                eprintln!("findex-shell: can't drag the file out: {error}");
            }
        })
        .map_err(|error| error.to_string())
}

/// The licenses of what Findex ships (THIRD-PARTY-NOTICES.txt, which the packages put beside the app; dev builds
/// have none).
fn licenses_file(app: &AppHandle) -> Option<PathBuf> {
    let file = app.path().resource_dir().ok()?.join("THIRD-PARTY-NOTICES.txt");
    file.is_file().then_some(file)
}

/// Settings → Storage → Licenses: the notices, in the system's text viewer.
#[tauri::command]
fn open_licenses(app: AppHandle) -> Result<(), String> {
    let file = licenses_file(&app).ok_or("this build has no license notices")?;
    launch::open(&app, &file.display().to_string())
}

/// Shows a result in the file manager, selected.
#[tauri::command]
fn reveal(app: AppHandle, path: String) -> Result<(), String> {
    validate_existing_path(&path)?;
    hide_panel(app.clone());
    launch::reveal(&app, &path)
}

#[tauri::command]
fn hide_panel(app: AppHandle) {
    flush_panel_place(&app);
    if let Some(panel) = panel_window(&app) {
        let _ = panel.hide();
    }
}

/// The panel grows to show results and shrinks back to its field.
#[tauri::command]
fn panel_height(app: AppHandle, height: f64) {
    if let Some(panel) = panel_window(&app) {
        let shell = app.state::<Arc<Shell>>();
        shell.panel_resizing.store(true, Ordering::SeqCst);
        let _ = panel.set_size(LogicalSize::new(PANEL_WIDTH, height.clamp(FIELD_HEIGHT, 640.0)));
        *shell.panel_resized_at.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Instant::now());
        shell.panel_resizing.store(false, Ordering::SeqCst);
    }
}

#[tauri::command]
fn reset_panel_position(app: AppHandle) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    shell.panel_moved_dirty.store(false, Ordering::SeqCst);
    let snapshot = {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.panel = None;
        settings.clone()
    };
    let _ = snapshot.save(&shell.settings_path);
    if let Some(panel) = panel_window(&app) {
        if panel.label() == PANEL {
            place_panel(&app, &panel, None);
        }
    }
}

/// Where the page drew the panel in a window that fills the screen (wayland.rs): only there does it take the pointer.
#[tauri::command]
fn panel_area(app: AppHandle, x: f64, y: f64, width: f64, height: f64) {
    #[cfg(target_os = "linux")]
    if let Some(panel) = panel_window(&app) {
        let area = (x.floor() as i32, y.floor() as i32, width.ceil() as i32, height.ceil() as i32);
        wayland::set_area(&panel, area);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (app, x, y, width, height);
}

/// Debug runs: the query the panel types in when it loads (with setup, it comes later as a "debug-query" event).
#[tauri::command]
fn debug_query(shell: State<'_, Arc<Shell>>) -> Option<String> {
    if shell.options.debug_setup {
        return None;
    }
    shell.options.debug_query.clone()
}

/// Debug runs: what the page showed for the debug query, printed and optionally written to a file
/// (Windows GUI release builds detach stdout), then the shell quits if asked.
#[tauri::command]
fn debug_report(app: AppHandle, shell: State<'_, Arc<Shell>>, report: Value) {
    let serialized = report.to_string();
    if let Some(path) = &shell.options.debug_report_file {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, serialized.as_bytes()).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        } else {
            let _ = std::fs::write(path, serialized.as_bytes());
        }
    }
    println!("{serialized}");
    if shell.options.debug_quit {
        quit(&app);
    }
}

// MARK: The window's commands

/// What the window shows besides results: the folders searched, the shortcut (none where the person has to add one),
/// indexing, and a search the panel handed over (taken once).
#[tauri::command]
fn window_info(shell: State<'_, Arc<Shell>>, consume_search: Option<bool>) -> Value {
    let search = if consume_search == Some(true) {
        shell.window_search.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
    } else {
        shell.window_search.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    };
    let overlay = if consume_search == Some(true) {
        shell.window_overlay.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take()
    } else {
        shell.window_overlay.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    };
    let settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    json!({
        "folders": shell.folders(),
        "hotkey": (shell.shortcut != Method::ByHand).then(|| shell.hotkey_text()),
        "state": shell.snapshot(),
        "search": search.map(|(query, kind)| json!({"query": query, "kind": kind})),
        "overlay": overlay,
        "hasCode": !shell.code_folders().is_empty(),
        "language": settings.language,
        "theme": settings.theme,
        "appearance": settings.appearance,
        "hasDiskIndex": disk_index::resolve_executable(shell.options.disk_index.as_deref()).is_some(),
        "diskIndexHelperPath": disk_index::resolve_executable(shell.options.disk_index.as_deref()).map(|p| p.display().to_string()),
        "diskIndexDir": disk_index::index_dir().map(|p| p.display().to_string()),
        "debugQuery": shell.options.debug_window,
        "debugSettings": shell.options.debug_settings,
        "debugCopy": shell.options.debug_copy,
    })
}

/// Indexing and the model, as the pages show them (also sent as "state" events when they change).
#[tauri::command]
fn app_state(shell: State<'_, Arc<Shell>>) -> Value {
    shell.snapshot()
}

/// The panel's search in the window, for a bigger look (Ctrl+O, "Show all…"); `kind` limits it to one group.
#[tauri::command]
fn open_window(app: AppHandle, shell: State<'_, Arc<Shell>>, query: Option<String>, kind: Option<String>) {
    hide_panel(app.clone());
    if let Some(q) = query {
        let parsed_kind = kind.as_deref().and_then(parse_kind_str);
        *shell.window_search.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((q, kind));
        let _ = shell.session.set_kind_filter(parsed_kind);
    }
    later(&app, |app| {
        let _ = show_window(app);
    });
}

fn parse_kind_str(s: &str) -> Option<ResultKind> {
    match s {
        "screenshots" => Some(ResultKind::Screenshots),
        "images" => Some(ResultKind::Images),
        "documents" => Some(ResultKind::Documents),
        "video" => Some(ResultKind::Video),
        "audio" => Some(ResultKind::Audio),
        "code" => Some(ResultKind::Code),
        "folders" => Some(ResultKind::Folders),
        "other" => Some(ResultKind::Other),
        _ => None,
    }
}

fn show_window_with_overlay(app: &AppHandle, overlay: &str) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.emit("window-overlay", overlay);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    *shell.window_overlay.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(overlay.to_string());
    let overlay_owned = overlay.to_string();
    later(app, move |app| {
        if let Err(err) = show_window(app) {
            eprintln!("findex-shell: can't open window for overlay {overlay_owned}: {err}");
        }
    });
}

#[tauri::command]
fn open_settings(app: AppHandle, shell: State<'_, Arc<Shell>>, tab: Option<String>) {
    if shell.options.debug_settings {
        later(&app, |app| {
            let _ = show_settings(app);
        });
        return;
    }
    if shell.is_set_up() || app.get_webview_window(WINDOW).is_some() {
        let overlay = match tab.as_deref() {
            Some(t) if !t.is_empty() => format!("settings:{t}"),
            _ => "settings".to_string(),
        };
        show_window_with_overlay(&app, &overlay);
    } else {
        later(&app, |app| {
            let _ = show_settings(app);
        });
    }
}

#[tauri::command]
fn choose_folders(app: AppHandle, shell: State<'_, Arc<Shell>>) {
    if shell.is_set_up() || app.get_webview_window(WINDOW).is_some() {
        show_window_with_overlay(&app, "folders");
    } else {
        later(&app, |app| {
            let _ = show_setup(app);
        });
    }
}

#[tauri::command]
fn index_now(app: AppHandle) {
    run_index(&app);
}

const MODEL_REPO: &str = "ggml-org/embeddinggemma-2-GGUF";
const MODEL_REVISION: &str = "bfcd298762cc34d0357ece5ebdd31791a3a374d8";
const MODEL_FILES: [&str; 2] = ["embeddinggemma-2-Q8_0.gguf", "mmproj-embeddinggemma-2-Q8_0.gguf"];
const MODEL_TOTAL_BYTES: f64 = 864_676_480.0;

fn format_model_links(base: &str) -> String {
    let trimmed = base.trim();
    let clean = trimmed.trim_end_matches('/');
    MODEL_FILES
        .iter()
        .map(|name| {
            if trimmed.contains("{file}") {
                trimmed.replace("{file}", name)
            } else {
                // Origin-only base (e.g. https://hf-mirror.com) vs directory prefix (e.g. https://cdn.example.com/models)
                let after_scheme = clean.split_once("://").map(|(_, rest)| rest).unwrap_or(clean);
                if !after_scheme.contains('/') {
                    format!("{clean}/{MODEL_REPO}/resolve/{MODEL_REVISION}/{name}")
                } else if clean.ends_with(&format!("/{name}")) {
                    clean.to_string()
                } else {
                    format!("{clean}/{name}")
                }
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn restart_model_download(app: &AppHandle, shell: &Arc<Shell>) -> Result<(), String> {
    shell.model.stop();
    shell.model_rerun.store(false, Ordering::SeqCst);
    let checking = json!({"state": "checking"});
    *shell.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = checking.clone();
    let _ = app.emit("model", checking);
    changed(app);
    if let Err(error) = shell.model.run(&shell.download_launch()) {
        model_event(app, json!({"event": "error", "message": error}));
        return Err(error);
    }
    Ok(())
}

#[tauri::command]
fn download_model(app: AppHandle, shell: State<'_, Arc<Shell>>) -> Result<(), String> {
    let current = shell.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)["state"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    if matches!(current.as_str(), "downloading" | "checking") {
        return Ok(());
    }
    restart_model_download(&app, &shell)
}

#[tauri::command]
fn set_model_source(
    app: AppHandle,
    shell: State<'_, Arc<Shell>>,
    source: String,
    custom_url: Option<String>,
) -> Result<(), String> {
    if !matches!(source.as_str(), "auto" | "hf-mirror" | "huggingface" | "custom") {
        return Err(format!("Unsupported model source: {source}"));
    }
    let normalized_custom = custom_url.unwrap_or_default().trim().to_string();
    if source == "custom"
        && !(normalized_custom.starts_with("http://") || normalized_custom.starts_with("https://"))
    {
        return Err("Custom mirror URL must start with http:// or https://".into());
    }
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.model_source = source;
        if !normalized_custom.is_empty() || settings.model_source == "custom" {
            settings.model_mirror_url = normalized_custom;
        }
        settings
            .save(&shell.settings_path)
            .map_err(|e| format!("can't save the settings: {e}"))?;
    }
    emit_settings_changed(&app, &shell);
    if !shell.model_ready() {
        let _ = restart_model_download(&app, &shell);
    }
    Ok(())
}

#[tauri::command]
fn model_download_links(shell: State<'_, Arc<Shell>>) -> Value {
    let settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let hf_mirror = format_model_links("https://hf-mirror.com");
    let huggingface = format_model_links("https://huggingface.co");
    let preferred = match settings.model_source.as_str() {
        "hf-mirror" => hf_mirror.clone(),
        "huggingface" => huggingface.clone(),
        "custom" if !settings.model_mirror_url.trim().is_empty() => format_model_links(&settings.model_mirror_url),
        _ => {
            if settings.language == "zh-Hans" {
                hf_mirror.clone()
            } else {
                huggingface.clone()
            }
        }
    };
    json!({
        "preferred": preferred,
        "hfMirror": hf_mirror,
        "huggingface": huggingface,
        "files": MODEL_FILES,
    })
}

#[tauri::command]
async fn import_model_files(app: AppHandle, shell: State<'_, Arc<Shell>>) -> Result<Value, String> {
    let is_zh = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).language == "zh-Hans";
    let title = if is_zh {
        "选择已下载的模型文件 (.gguf)"
    } else {
        "Choose Downloaded Model Files (.gguf)"
    };
    let (sender, receiver) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .set_title(title)
        .add_filter("GGUF Models", &["gguf"])
        .pick_files(move |files| {
            let _ = sender.send(files);
        });
    let picked = receiver.await.ok().flatten().unwrap_or_default();
    let paths: Vec<String> = picked
        .into_iter()
        .filter_map(|f| f.into_path().ok())
        .map(|p| p.display().to_string())
        .collect();
    if paths.is_empty() {
        return Ok(json!({"cancelled": true}));
    }

    let shell_arc = shell.inner().clone();
    shell_arc.model.stop();
    let checking = json!({"state": "checking"});
    *shell_arc.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = checking.clone();
    let _ = app.emit("model", checking);
    changed(&app);

    let launch = shell_arc.import_model_launch(&paths);
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let mut command = std::process::Command::new(&launch.program);
        command.args(&launch.args);
        for (k, v) in &launch.env {
            command.env(k, v);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let output = command.output().map_err(|e| format!("failed to run model importer: {e}"))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let parsed = stdout
            .lines()
            .rev()
            .find_map(|line| serde_json::from_str::<Value>(line).ok());
        if output.status.success() {
            if let Some(val) = parsed {
                return Ok(val);
            }
            Ok(json!({"event": "imported", "ready": true}))
        } else {
            let msg = parsed
                .and_then(|v| v["message"].as_str().map(String::from))
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
                    if err.is_empty() { "Model import failed".into() } else { err }
                });
            Err(msg)
        }
    })
    .await
    .map_err(|e| format!("import task failed: {e}"))?;

    match outcome {
        Ok(result) => {
            let ready = result["ready"].as_bool().unwrap_or(false);
            if ready {
                let state = json!({"state": "ready"});
                *shell_arc.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = state.clone();
                let _ = app.emit("model", state);
                changed(&app);
                measure_then_index(&app);
            } else {
                let _ = restart_model_download(&app, &shell_arc);
            }
            Ok(result)
        }
        Err(message) => {
            let failed = json!({"state": "failed", "message": message});
            *shell_arc.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = failed.clone();
            let _ = app.emit("model", failed);
            changed(&app);
            Err(message)
        }
    }
}

#[tauri::command]
fn quit_app(app: AppHandle) {
    quit(&app);
}

#[tauri::command]
fn pause_indexing(app: AppHandle, paused: bool) {
    set_paused(&app, paused);
}

#[tauri::command]
fn tray_menu_state(shell: State<'_, Arc<Shell>>) -> Value {
    shell.tray_menu_snapshot()
}

#[tauri::command]
fn tray_menu_height(app: AppHandle, height: f64) {
    if let Some(window) = app.get_webview_window(TRAY_POPOVER) {
        let clamped = height.clamp(180.0, 540.0);
        let _ = window.set_size(LogicalSize::new(TRAY_POPOVER_WIDTH, clamped));
    }
}

#[tauri::command]
fn hide_tray_menu(app: AppHandle) {
    hide_tray_menu_window(&app);
}

fn emit_license_changed(app: &AppHandle, status: &license::LicenseStatusDto) {
    let _ = app.emit("license-changed", status);
    changed(app);
    if status.unlocked {
        run_index(app);
    }
}

#[tauri::command]
fn license_status(shell: State<'_, Arc<Shell>>) -> license::LicenseStatusDto {
    shell.license.status()
}

#[tauri::command]
async fn license_activate(
    app: AppHandle,
    shell: State<'_, Arc<Shell>>,
    key: String,
) -> Result<license::LicenseStatusDto, String> {
    let status = shell.license.activate(key).await?;
    emit_license_changed(&app, &status);
    Ok(status)
}

#[tauri::command]
async fn license_validate(
    app: AppHandle,
    shell: State<'_, Arc<Shell>>,
) -> Result<license::LicenseStatusDto, String> {
    let prev = shell.license.status();
    let status = shell.license.validate().await;
    if prev.state != status.state
        || prev.unlocked != status.unlocked
        || prev.offline_grace != status.offline_grace
        || prev.last_error != status.last_error
        || prev.last_validated_at != status.last_validated_at
    {
        emit_license_changed(&app, &status);
    }
    Ok(status)
}

#[tauri::command]
async fn license_deactivate(
    app: AppHandle,
    shell: State<'_, Arc<Shell>>,
    instance_id: Option<String>,
) -> Result<license::LicenseStatusDto, String> {
    let status = shell.license.deactivate(instance_id).await?;
    emit_license_changed(&app, &status);
    Ok(status)
}

#[tauri::command]
async fn license_deactivate_all(
    app: AppHandle,
    shell: State<'_, Arc<Shell>>,
) -> Result<license::LicenseStatusDto, String> {
    let status = shell.license.deactivate_all().await?;
    emit_license_changed(&app, &status);
    Ok(status)
}

#[tauri::command]
fn open_license(app: AppHandle) {
    hide_panel(app.clone());
    show_window_with_overlay(&app, "license");
}

#[tauri::command]
fn open_purchase_page(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(license::PURCHASE_URL, None::<&str>)
        .map_err(|err| err.to_string())
}

#[tauri::command]
async fn check_website_update(app: AppHandle) -> updates::WebsiteUpdateStatus {
    let current = app.package_info().version.to_string();
    updates::check_website_update(&current).await
}

#[tauri::command]
fn open_update_download(app: AppHandle, url: Option<String>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let target = updates::resolve_download_url(url.as_deref());
    app.opener()
        .open_url(&target, None::<&str>)
        .map_err(|err| err.to_string())
}

#[tauri::command]
fn tray_action(app: AppHandle, action: String) {
    match action.as_str() {
        "search" => {
            hide_tray_menu_window(&app);
            later(&app, show_panel);
        }
        "open" => {
            hide_tray_menu_window(&app);
            show_window_or_setup(&app);
        }
        "folders" => {
            hide_tray_menu_window(&app);
            if app.state::<Arc<Shell>>().is_set_up() {
                show_window_with_overlay(&app, "folders");
            } else {
                later(&app, |app| {
                    let _ = show_setup(app);
                });
            }
        }
        "index" => {
            hide_tray_menu_window(&app);
            run_index(&app);
        }
        "pause" => {
            let paused = app.state::<Arc<Shell>>().status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).paused;
            set_paused(&app, !paused);
        }
        "settings" => {
            hide_tray_menu_window(&app);
            if app.state::<Arc<Shell>>().is_set_up() {
                show_window_with_overlay(&app, "settings");
            } else {
                later(&app, |app| {
                    let _ = show_settings(app);
                });
            }
        }
        "license" => {
            hide_tray_menu_window(&app);
            show_window_with_overlay(&app, "license");
        }
        "update" => {
            hide_tray_menu_window(&app);
            updates::offer(&app);
        }
        "quit" => {
            hide_tray_menu_window(&app);
            quit(&app);
        }
        _ => {}
    }
}

/// The window's page, at its size now (its inside, in logical pixels).
#[tauri::command]
fn window_resized(shell: State<'_, Arc<Shell>>, width: f64, height: f64) {
    *shell.window_inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((width, height));
}

/// Ctrl+W in a window.
#[tauri::command]
fn close_window(window: tauri::WebviewWindow) {
    let _ = window.close();
}

/// Runs `work` on the main thread from its event loop, after whatever called this has returned. It's asked from another
/// thread: asked on the main thread, `run_on_main_thread` runs it at once, and a window made inside a page's command or
/// inside the message a second launch sends deadlocks WebView2 on Windows (a blank window and a frozen Findex).
fn later(app: &AppHandle, work: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let main = handle.clone();
        let _ = handle.run_on_main_thread(move || work(&main));
    });
}

/// The window, or setup while Findex isn't set up (the tray's Open Findex, a click on the tray icon, a second launch).
fn show_window_or_setup(app: &AppHandle) {
    later(app, |app| {
        let _ = if app.state::<Arc<Shell>>().is_set_up() { show_window(app) } else { show_setup(app) };
    });
}

/// Where crash.log goes: the same logs folder Tauri uses for this app's identifier.
fn crash_log_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("com.findex.shell").join("logs"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|home| PathBuf::from(home).join("Library/Logs/com.findex.shell"))
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".local/share")))
            .map(|base| base.join("com.findex.shell").join("logs"))
    }
}

/// Records every panic (thread, location, message, backtrace) in crash.log before the default hook runs, so a
/// failure is diagnosable instead of the window silently vanishing. The log is capped to stay small.
fn install_crash_logger() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(dir) = crash_log_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join("crash.log");
            if std::fs::metadata(&path).is_ok_and(|m| m.len() > 512 * 1024) {
                let _ = std::fs::rename(&path, dir.join("crash.old.log"));
            }
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let thread = std::thread::current();
            let message = info
                .payload()
                .downcast_ref::<&str>()
                .map(|s| (*s).to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "<non-string panic payload>".to_string());
            let location = info
                .location()
                .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
                .unwrap_or_else(|| "<unknown>".to_string());
            let backtrace = std::backtrace::Backtrace::force_capture();
            let entry = format!(
                "=== panic at unix {now} · Findex {} · {} {}\nthread: {}\nlocation: {location}\nmessage: {message}\n{backtrace}\n\n",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH,
                thread.name().unwrap_or("<unnamed>"),
            );
            if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                use std::io::Write as _;
                let _ = file.write_all(entry.as_bytes());
            }
        }
        default_hook(info);
    }));
}

fn main() {
    install_crash_logger();
    #[cfg(unix)]
    unsafe {
        // Ignore broken pipes from short-lived helper or DiskIndex socket writes.
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
    }
    let options = match Options::from_args() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("findex-shell: {error}");
            std::process::exit(2);
        }
    };
    // A desktop shortcut's `--toggle` while Findex runs goes to it before this process starts GTK (hotkey.rs).
    #[cfg(target_os = "linux")]
    if options.toggle && hotkey::hand_over() {
        return;
    }
    let app = tauri::Builder::default()
        // A second launch (Findex opened again from the app grid or the Start menu) shows the window; a
        // desktop shortcut's `--toggle` shows or hides the panel.
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if args.iter().any(|arg| arg == "--toggle") {
                toggle_panel(app)
            } else {
                show_window_or_setup(app);
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        // The launch at login says so: Findex waits in the tray instead of showing its window.
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--at-login"])))
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state == ShortcutState::Pressed {
                        let testing = app
                            .try_state::<Arc<Shell>>()
                            .is_some_and(|shell| shell.hotkey_testing.load(Ordering::SeqCst));
                        if testing {
                            let _ = app.emit("hotkey-tested", ());
                            if let Some(setup_win) = app.get_webview_window("setup") {
                                let _ = setup_win.emit("hotkey-tested", ());
                            }
                        } else {
                            toggle_panel(app);
                        }
                    }
                })
                .build(),
        )
        .register_asynchronous_uri_scheme_protocol("findex-media", |ctx, request, responder| {
            let registry = ctx.app_handle().state::<Arc<MediaRegistry>>().inner().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let response = media::handle_protocol_request(&registry, request);
                responder.respond(response);
            });
        })
        .setup(move |app| setup(app, options))
        .invoke_handler(tauri::generate_handler![
            ask, estimate, setup_info, pick_folders, apply_setup_folders, finish_setup, reveal, hide_panel, panel_height,
            panel_area, reset_panel_position, settings_info, set_open_at_login, set_center_panel, set_processor_only, debug_query, debug_report, window_info,
            app_state, open_window, open_settings, choose_folders, index_now, quit_app, close_window, pause_indexing,
            remove_folder, set_skipped, set_skip_types, set_index_hours, code_setup_info, set_code_folders, choose_code_folders,
            remove_code_folder, turn_off_code, set_code_editor, window_resized, drag_out, set_hotkey, hold_hotkey,
            set_tray_click, open_licenses, set_hotkey_test_mode, classify_dropped_paths,
            session_register_surface, session_unregister_surface, session_snapshot, session_set_query, session_set_mode,
            session_set_filters, session_set_kind_filter, session_set_source_filter, session_select, session_move,
            session_toggle_weaker, session_load_more, session_refresh, session_cancel_composition, session_open_result,
            session_reveal_result, session_copy_result, session_remove_recent, session_clear_recents, disk_index_status_refresh, disk_index_restart_daemon,
            set_language, set_theme, set_appearance, open_privacy_settings, show_disk_index_helper, show_disk_index_folder, read_text_preview,
            open_with_apps, open_with_app, choose_open_with_app, pick_scope_folder, pick_near_file, copy_text,
            tray_menu_state, tray_menu_height, hide_tray_menu, tray_action, download_model,
            set_model_source, model_download_links, import_model_files,
            license_status, license_activate, license_validate, license_deactivate,
            license_deactivate_all, open_license, open_purchase_page,
            check_website_update, open_update_download
        ])
        .build(tauri::generate_context!())
        .expect("Findex couldn't start");
    app.run(|app, event| match event {
        tauri::RunEvent::Exit => {
            stop_helpers(app);
            #[cfg(target_os = "linux")]
            if app.state::<Arc<Shell>>().shortcut == Method::Kde {
                hotkey::kde::stop();
            }
        }
        #[cfg(target_os = "macos")]
        tauri::RunEvent::WindowEvent {
            label,
            event: tauri::WindowEvent::ThemeChanged(new_theme),
            ..
        } => {
            if label != CENTERED_PANEL && current_theme(app) == "system" {
                if let Some(window) = app.get_webview_window(&label) {
                    let dark = matches!(new_theme, tauri::Theme::Dark);
                    let _ = window.set_effects(Some(effects_for_window(
                        &label,
                        &current_appearance(app),
                        dark,
                    )));
                }
            }
        }
        #[cfg(target_os = "macos")]
        tauri::RunEvent::Reopen { .. } => {
            if let Some(window) = app.get_webview_window(WINDOW) {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            } else if let Some(window) = app
                .get_webview_window("setup")
                .filter(|w| w.is_visible().unwrap_or(false))
                .or_else(|| {
                    app.get_webview_window("settings")
                        .filter(|w| w.is_visible().unwrap_or(false))
                })
            {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            } else {
                show_window_or_setup(app);
            }
        }
        // Closing the last window isn't quitting: Findex lives in the tray.
        tauri::RunEvent::ExitRequested { code: None, api, .. } => api.prevent_exit(),
        _ => {}
    });
}

fn setup(app: &mut tauri::App, options: Options) -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(target_os = "macos")]
    app.set_activation_policy(tauri::ActivationPolicy::Accessory); // the menu bar only, no Dock icon

    let handle = app.handle().clone();
    let logs = app.path().app_log_dir()?;
    std::fs::create_dir_all(&logs)?;
    let settings_path = match &options.settings {
        Some(path) => path.clone(),
        None => app.path().app_config_dir()?.join("settings.json"),
    };
    let settings = Settings::load(&settings_path);
    let roots: Vec<String> = if options.roots.is_empty() {
        settings.folders.clone()
    } else {
        options.roots.iter().map(|root| root.display().to_string()).collect()
    };
    let code_folders: Vec<String> = if options.code_roots.is_empty() {
        settings.code_folders.clone()
    } else {
        options.code_roots.iter().map(|root| root.display().to_string()).collect()
    };
    let mut search_args = vec!["search-service".to_string()];
    search_args.extend(options.index.iter().flat_map(|index| ["--index".to_string(), index.display().to_string()]));
    search_args.extend(folder_arguments(&settings, &code_folders));
    search_args.extend(roots);
    let search = Arc::new(SearchService::new(
        Launch {
            program: options.helper.clone(),
            args: search_args,
            env: helper_env_for(&options, &settings),
            log: Some(logs.join("search.log")),
            background: false,   // it answers typing
        },
        {
            let app = handle.clone();
            move |event| search_event(&app, event)
        },
    ));
    let media = Arc::new(MediaRegistry::new());
    app.manage(media.clone());
    let disk_index_client = DiskIndexClient::new(options.disk_index.clone(), disk_index::DEFAULT_TIMEOUT);
    let has_folders = if !options.roots.is_empty() { true } else { !settings.folders.is_empty() };
    let has_code = if !options.code_roots.is_empty() { true } else { !settings.code_folders.is_empty() };
    let emitter_app = handle.clone();
    let recents_app = handle.clone();
    let license = license::LicenseManager::new(settings_path.with_file_name("license.json"));
    let session = SearchSession::new(
        disk_index_client,
        search.clone(),
        media.clone(),
        has_folders,
        has_code,
        settings.recent_searches.clone(),
        Arc::new(move |snap| {
            let _ = emitter_app.emit("session-state", snap);
        }),
        Arc::new(move |recents| {
            if let Some(shell) = recents_app.try_state::<Arc<Shell>>() {
                persist_recents(&shell, recents);
            }
        }),
        license.unlocked_flag(),
    );
    let index = IndexService::new({
        let app = handle.clone();
        move |event| index_event(&app, event)
    });
    let model = ModelDownload::new({
        let app = handle.clone();
        move |event| model_event(&app, event)
    });
    // Previews for helper renders are scoped only to index/previews; user files stream via findex-media:// tokens.
    if let Some(previews_dir) = options.index_folder().map(|dir| dir.join("previews")) {
        if previews_dir.is_dir() {
            let _ = app.asset_protocol_scope().allow_directory(previews_dir, true);
        }
    }
    let shell = Arc::new(Shell {
        options,
        settings: Mutex::new(settings),
        settings_path,
        shortcut: hotkey::method(),
        wayland: wayland::active(),
        panel_label: Mutex::new(PANEL),
        search,
        session,
        media,
        license: license.clone(),
        index,
        model,
        model_state: Mutex::new(json!({"state": "checking"})),
        watcher: Mutex::new(None),
        code_watcher: Mutex::new(None),
        status: Mutex::new(Status::default()),
        status_item: Mutex::new(None),
        search_item: Mutex::new(None),
        open_item: Mutex::new(None),
        folders_item: Mutex::new(None),
        index_item: Mutex::new(None),
        pause_item: Mutex::new(None),
        settings_item: Mutex::new(None),
        quit_item: Mutex::new(None),
        tray_menu: Mutex::new(None),
        tray_menu_closed_at: Mutex::new(None),
        update_item: Mutex::new(None),
        updates: updates::Updates::default(),
        tray_look: Mutex::new(None),
        tray_host: Mutex::new(None),
        reloaded: Mutex::new(Instant::now()),
        watchdog_stops: Mutex::default(),
        window_inner: Mutex::new(None),
        window_search: Mutex::new(None),
        window_overlay: Mutex::new(None),
        hotkey_conflict: Mutex::new(None),
        hotkey_testing: AtomicBool::new(false),
        debug_query_sent: AtomicBool::new(false),
        quitting: AtomicBool::new(false),
        measuring: AtomicBool::new(false),
        model_rerun: AtomicBool::new(false),
        estimating: AtomicUsize::new(0),
        prune: AtomicBool::new(false),
        panel_placing: AtomicBool::new(false),
        panel_resizing: AtomicBool::new(false),
        panel_placed_pos: Mutex::new(None),
        panel_resized_at: Mutex::new(None),
        panel_moved_dirty: AtomicBool::new(false),
        logs,
    });
    app.manage(shell.clone());
    if shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).delete_code_index {
        delete_code_index(&shell);
    }

    make_panel(&handle, shell.centers_panel())?;
    #[cfg(target_os = "macos")]
    if let Err(error) = make_tray_menu(&handle) {
        eprintln!("findex-shell: can't make the tray popover: {error}");
    }
    // No tray (a session without a taskbar, a Linux desktop without one): the hotkey and the panel still work.
    if let Err(error) = make_tray(&handle, &shell) {
        eprintln!("findex-shell: no tray icon: {error}");
    }
    match shell.shortcut {
        Method::Grab => {
            let hotkey = shell.hotkey();
            if let Err(error) = app.global_shortcut().register(hotkey.as_str()) {
                let msg = format!("The shortcut {} is taken", shortcut_text(&hotkey));
                *shell.hotkey_conflict.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(msg.clone());
                set_status(&handle, &msg);
                eprintln!("findex-shell: can't use {hotkey} as the shortcut: {error}");
            }
        }
        // GNOME runs Findex's custom shortcut (added at setup); its command follows Findex when Findex moves.
        #[cfg(target_os = "linux")]
        Method::Gnome if shell.is_set_up() && !shell.dev_run() => hotkey::gnome::refresh(&hotkey::toggle_command()),
        // KDE signals Findex while it runs.
        #[cfg(target_os = "linux")]
        Method::Kde => {
            let pressed = handle.clone();
            if let Err(error) = hotkey::kde::listen(&shell.hotkey(), move || toggle_panel(&pressed)) {
                set_status(&handle, &format!("The shortcut couldn't be added to KDE's settings: {error}"));
                eprintln!("findex-shell: can't add the shortcut to KDE's: {error}");
            }
        }
        _ => {}
    }

    // The search service starts now (the first search is then quick); the model is checked (and fetched if it's
    // missing: on first launch that runs while setup is open, as on the Mac); indexing waits for both.
    let warm = shell.clone();
    let counted = handle.clone();
    tauri::async_runtime::spawn(async move {
        if let Ok(reply) = warm.search.ask(json!({"op": "status"})).await {
            // What's indexed already, before any index helper says (none runs while indexing is held or paused).
            {
                let mut status = warm.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if status.files == 0 && reply["files"].is_u64() {
                    status.apply(&json!({"event": "counts", "files": reply["files"], "searchable": reply["searchable"],
                                         "pending": reply["pending"], "unfinished": reply["unfinished"]}));
                    if status.activity == status::Activity::Starting && (status.paused || status.held_until.is_some()) {
                        status.activity = status::Activity::Idle;
                    }
                }
            }
            changed(&counted);
        }
    });
    if let Err(error) = shell.model.run(&shell.download_launch()) {
        model_event(&handle, json!({"event": "error", "message": error}));
    }
    if !shell.folders().is_empty() || !shell.code_folders().is_empty() {
        watch_folders(&handle);
    } else {
        changed(&handle);
    }
    if !shell.is_set_up() && shell.options.debug_window.is_none() && shell.options.debug_query.is_none() && !shell.options.toggle {
        show_setup(&handle)?;
    }
    let options = &shell.options;
    if options.toggle || options.debug_show && options.debug_window.is_none() {
        // Started by the shortcut (Findex wasn't running): the panel comes up as it would have.
        show_panel(&handle);
    } else if options.debug_window.is_some() || shell.is_set_up() && !options.at_login && options.debug_query.is_none() {
        // Opened by hand: the window, so opening Findex never looks like nothing happened (at login it waits in the
        // tray).
        if let Err(error) = show_window(&handle) {
            eprintln!("findex-shell: can't open the window: {error}");
        }
    }
    watch_hours(&handle);
    updates::start(&handle);
    let license_app = handle.clone();
    let license_check = license.clone();
    tauri::async_runtime::spawn(async move {
        let prev = license_check.status();
        let next = license_check.validate().await;
        if prev.state != next.state
            || prev.unlocked != next.unlocked
            || prev.offline_grace != next.offline_grace
            || prev.last_error != next.last_error
        {
            emit_license_changed(&license_app, &next);
        }
    });
    // The entry that opens Findex at login is written again: it follows Findex if it moved, and older ones didn't say
    // `--at-login`.
    if shell.opens_at_login() && app.autolaunch().is_enabled().unwrap_or(false) {
        if let Err(error) = app.autolaunch().enable() {
            eprintln!("findex-shell: can't renew opening at login: {error}");
        }
        #[cfg(target_os = "linux")]
        repair_login_entry(app);
    }
    Ok(())
}

/// After setup or a change of folders: the search service, the watcher and indexing follow the new folders.
fn apply_folders(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    let folders = shell.folders();
    shell.session.update_folder_flags(!folders.is_empty(), !shell.code_folders().is_empty());
    shell.search.update_launch(shell.search_launch());
    emit_settings_changed(app, &shell);
    let request = folders_request(&shell);
    let search = shell.clone();
    tauri::async_runtime::spawn(async move {
        let _ = search.search.ask(request).await;
    });
    watch_folders(app);
}

/// The search service's "folders": what it searches (without code folders, it closes the code index).
fn folders_request(shell: &Shell) -> Value {
    let settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    json!({"op": "folders", "roots": shell.folders(), "skipped": settings.skipped, "types": settings.skip_types,
           "code_roots": shell.code_folders(), "code_skipped": settings.code_skipped})
}

/// Watches the folders and code search's, and indexes them now when the model is in.
fn watch_folders(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    let folders: Vec<PathBuf> = shell.folders().iter().map(PathBuf::from).collect();
    let code_folders: Vec<PathBuf> = shell.code_folders().iter().map(PathBuf::from).collect();
    let (skipped, code_skipped) = {
        let settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (settings.skipped.iter().map(PathBuf::from).collect(), settings.code_skipped.iter().map(PathBuf::from).collect())
    };
    changed(app);
    let index = shell.options.index_folder();
    *shell.watcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = (!folders.is_empty()).then(|| {
        let app = app.clone();
        FolderWatcher::start(&folders, skipped, index.clone(), Duration::from_secs(2), Duration::MAX, move || run_index(&app))
    });
    *shell.code_watcher.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = (!code_folders.is_empty()).then(|| {
        let app = app.clone();
        FolderWatcher::start(&code_folders, code_skipped, index, Duration::from_secs(60), Duration::from_secs(600),
                             move || sync_code(&app))
    });
    if !folders.is_empty() || !code_folders.is_empty() || shell.prune.load(Ordering::SeqCst) {
        run_index(app);
    }
}

/// Indexing may run: there's a model and a folder (from setup's folders step on), the speed check isn't running, and
/// indexing isn't paused or waiting for its hours.
fn may_index(shell: &Shell) -> bool {
    if !shell.license.is_unlocked() {
        return false;
    }
    // Removing the last folder still needs a helper to prune the index, even without a model.
    (shell.prune.load(Ordering::SeqCst)
        || ((!shell.folders().is_empty() || !shell.code_folders().is_empty()) && shell.model_ready()))
        && !shell.measuring.load(Ordering::SeqCst) && !shell.quitting.load(Ordering::SeqCst) && {
            let status = shell.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            !status.paused && status.held_until.is_none()
        }
}

/// Has the index helper sync and index.
fn run_index(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>();
    if !may_index(&shell) {
        return;
    }
    if let Err(error) = shell.index.run(&shell.index_launch()) {
        set_status(app, &format!("Indexing couldn't start: {error}"));
    }
}

/// Code changed in code search's folders: the code index syncs.
fn sync_code(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>();
    if !may_index(&shell) {
        return;
    }
    if let Err(error) = shell.index.sync_code(&shell.index_launch()) {
        set_status(app, &format!("Indexing couldn't start: {error}"));
    }
}

/// Deletes the code index once code search is off (the helpers have let it go: the search service closes it when its
/// code folders go, an index helper without code folders never opens it). Tried for a while (Windows won't delete a
/// file still open), then at the next start.
fn delete_code_index(shell: &Arc<Shell>) {
    let shell = shell.clone();
    std::thread::spawn(move || {
        for _ in 0..30 {
            if !shell.code_folders().is_empty() {
                return;   // turned on again meanwhile
            }
            let files = shell.code_index_files();
            if files.iter().all(|file| std::fs::remove_file(file).is_ok() || !file.exists()) {
                let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if settings.delete_code_index {
                    settings.delete_code_index = false;
                    let _ = settings.save(&shell.settings_path);
                }
                return;
            }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}

fn stop_helpers(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>();
    shell.model.stop();
    shell.index.stop();
    shell.search.stop();
}

fn quit(app: &AppHandle) {
    flush_panel_place(app);
    if let Some(window) = app.get_webview_window(WINDOW) {
        remember_place(&window);
    }
    app.state::<Arc<Shell>>().quitting.store(true, Ordering::SeqCst);
    stop_helpers(app);
    app.exit(0);
}

// MARK: Windows

/// The panel's window, hidden: fitted to the panel, or filling the screen with the panel centered in it.
fn make_panel(app: &AppHandle, centered: bool) -> tauri::Result<()> {
    let (label, page) = if centered { (CENTERED_PANEL, "index.html?view=panel&fills") } else { (PANEL, "index.html?view=panel") };
    let mut builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title("Findex")
        .inner_size(PANEL_WIDTH, FIELD_HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        // GTK 3 makes a window that can't be resized at least 200 px tall when its content has no height of its own (a
        // web view's), so the field alone wouldn't fit; resizable, it takes the size asked for. It has no edges to drag.
        .resizable(cfg!(target_os = "linux"))
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .visible(false)
        .theme(resolved_tauri_theme(&current_theme(app)));
    #[cfg(target_os = "macos")]
    if !centered {
        builder = builder.effects(effects_for_appearance(
            &current_appearance(app),
            is_dark_default(app),
            Some(26.0),
        ));
    }
    let panel = builder.build()?;
    #[cfg(target_os = "macos")]
    if !centered {
        let dark = is_dark_for_window(app, &panel);
        let _ = panel.set_effects(Some(effects_for_appearance(
            &current_appearance(app),
            dark,
            Some(26.0),
        )));
    }
    #[cfg(target_os = "linux")]
    if centered {
        wayland::track(&panel);
    }
    *app.state::<Arc<Shell>>().panel_label.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = label;
    let app = app.clone();
    let panel_for_events = panel.clone();
    panel.on_window_event(move |event| {
        match event {
            // Like Spotlight: it steps away when you click elsewhere.
            WindowEvent::Focused(false) => {
                if !app.state::<Arc<Shell>>().options.debug_show {
                    hide_panel(app.clone());
                }
            }
            WindowEvent::Moved(pos) => {
                let shell = app.state::<Arc<Shell>>();
                if panel_for_events.label() != PANEL
                    || !panel_for_events.is_visible().unwrap_or(false)
                    || shell.wayland
                    || shell.panel_placing.load(Ordering::SeqCst)
                    || shell.panel_resizing.load(Ordering::SeqCst)
                {
                    return;
                }
                let last_placed = *shell.panel_placed_pos.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                if last_placed == Some((pos.x, pos.y)) {
                    return;
                }
                let recently_resized = shell
                    .panel_resized_at
                    .lock()
                    .unwrap()
                    .is_some_and(|at| at.elapsed() < Duration::from_millis(80));
                if recently_resized && last_placed.is_some_and(|(lx, _)| lx == pos.x) {
                    return;
                }
                *shell.panel_placed_pos.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((pos.x, pos.y));
                shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).panel = Some(settings::PanelPlace { x: pos.x, y: pos.y });
                shell.panel_moved_dirty.store(true, Ordering::SeqCst);
            }
            _ => {}
        }
    });
    Ok(())
}

/// Borderless macOS Liquid Glass menu bar popover window (backed by NSGlassEffectView on macOS 26+ with Popover fallback).
fn make_tray_menu(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(TRAY_POPOVER).is_some() {
        return Ok(());
    }
    let mut builder = WebviewWindowBuilder::new(app, TRAY_POPOVER, WebviewUrl::App("index.html?view=tray".into()))
        .title("Findex")
        .inner_size(TRAY_POPOVER_WIDTH, TRAY_POPOVER_HEIGHT)
        .decorations(false)
        .transparent(true)
        .shadow(true)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .visible_on_all_workspaces(true)
        .skip_taskbar(true)
        .visible(false)
        .theme(resolved_tauri_theme(&current_theme(app)));
    #[cfg(target_os = "macos")]
    {
        builder = builder.effects(tray_effects_for_appearance(
            &current_appearance(app),
            is_dark_default(app),
        ));
    }
    let window = builder.build()?;
    #[cfg(target_os = "macos")]
    {
        let dark = is_dark_for_window(app, &window);
        let _ = window.set_effects(Some(tray_effects_for_appearance(
            &current_appearance(app),
            dark,
        )));
    }
    let app_handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            hide_tray_menu_window(&app_handle);
        }
    });
    Ok(())
}

fn hide_tray_menu_window(app: &AppHandle) {
    *app.state::<Arc<Shell>>().tray_menu_closed_at.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Instant::now());
    if let Some(window) = app.get_webview_window(TRAY_POPOVER) {
        let _ = window.hide();
    }
}

fn toggle_tray_menu(app: &AppHandle, rect: tauri::Rect) {
    if app.get_webview_window(TRAY_POPOVER).is_none() {
        if let Err(error) = make_tray_menu(app) {
            eprintln!("findex-shell: can't open tray popover: {error}");
            return;
        }
    }
    let Some(window) = app.get_webview_window(TRAY_POPOVER) else { return };
    if window.is_visible().unwrap_or(false) {
        hide_tray_menu_window(app);
        return;
    }
    {
        let shell = app.state::<Arc<Shell>>();
        let mut closed_at = shell.tray_menu_closed_at.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(when) = closed_at.take() {
            if when.elapsed() < Duration::from_millis(300) {
                return;
            }
        }
    }
    let fallback_scale = window.scale_factor().unwrap_or(1.0);
    let raw_pos = rect.position.to_physical::<f64>(fallback_scale);
    let raw_size = rect.size.to_physical::<f64>(fallback_scale);
    let monitor = app
        .monitor_from_point(raw_pos.x + raw_size.width / 2.0, raw_pos.y + raw_size.height / 2.0)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    let scale = monitor.as_ref().map(|m| m.scale_factor()).unwrap_or(fallback_scale);
    let tray_pos = rect.position.to_physical::<f64>(scale);
    let tray_size = rect.size.to_physical::<f64>(scale);
    let win_w = TRAY_POPOVER_WIDTH * scale;
    let win_h = TRAY_POPOVER_HEIGHT * scale;
    let mon_bounds = monitor.as_ref().map(|mon| {
        let p = mon.position();
        let s = mon.size();
        (p.x as f64, p.y as f64, s.width as f64, s.height as f64)
    });
    let (final_x, final_y) = resolve_tray_popover_position(
        tray_pos.x,
        tray_pos.y,
        tray_size.width,
        tray_size.height,
        win_w,
        win_h,
        scale,
        mon_bounds,
    );
    let _ = window.set_position(PhysicalPosition::new(final_x.round() as i32, final_y.round() as i32));
    let _ = window.set_theme(resolved_tauri_theme(&current_theme(app)));
    #[cfg(target_os = "macos")]
    {
        let dark = is_dark_for_window(app, &window);
        let _ = window.set_effects(Some(tray_effects_for_appearance(
            &current_appearance(app),
            dark,
        )));
    }
    let _ = window.show();
    let _ = window.set_focus();
    let snapshot = app.state::<Arc<Shell>>().tray_menu_snapshot();
    let _ = window.emit("tray-shown", snapshot);
}

fn resolve_tray_popover_position(
    tray_x: f64,
    tray_y: f64,
    tray_w: f64,
    tray_h: f64,
    win_w: f64,
    win_h: f64,
    scale: f64,
    monitor: Option<(f64, f64, f64, f64)>,
) -> (f64, f64) {
    let margin = 8.0 * scale;
    let gap = 6.0 * scale;
    let desired_x = tray_x + (tray_w - win_w) / 2.0;
    let Some((mon_x, mon_y, mon_w, mon_h)) = monitor else {
        return (desired_x, tray_y + tray_h + gap);
    };
    let min_x = mon_x + margin;
    let max_x = (mon_x + mon_w - win_w - margin).max(min_x);
    let final_x = desired_x.clamp(min_x, max_x);
    let mon_mid_y = mon_y + mon_h / 2.0;
    let tray_center_y = tray_y + tray_h / 2.0;
    let desired_y = if tray_center_y > mon_mid_y {
        // Windows bottom taskbar: open upward above the notification icon.
        tray_y - win_h - gap
    } else {
        // macOS menu bar / top taskbar: open downward below the icon.
        tray_y + tray_h + gap
    };
    let min_y = mon_y + margin;
    let max_y = (mon_y + mon_h - win_h - margin).max(min_y);
    (final_x, desired_y.clamp(min_y, max_y))
}

fn panel_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    let label = *app.state::<Arc<Shell>>().panel_label.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    app.get_webview_window(label)
}

/// Settings turned centering on or off: the panel's window is made the other way (a window can't change between the
/// two), then the old one goes.
fn remake_panel(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    let old = panel_window(app);
    if old.as_ref().is_some_and(|panel| (panel.label() == CENTERED_PANEL) == shell.centers_panel()) {
        return;
    }
    if let Err(error) = make_panel(app, shell.centers_panel()) {
        eprintln!("findex-shell: can't make the panel: {error}");
        return;
    }
    if let Some(old) = old {
        let _ = old.destroy();
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct MonitorBounds {
    full_x: i32,
    full_y: i32,
    full_w: i32,
    full_h: i32,
    work_x: i32,
    work_y: i32,
    work_w: i32,
    work_h: i32,
    scale_factor: f64,
}

impl MonitorBounds {
    fn from_tauri(mon: &tauri::Monitor) -> Self {
        let pos = mon.position();
        let size = mon.size();
        let work = mon.work_area();
        Self {
            full_x: pos.x,
            full_y: pos.y,
            full_w: size.width as i32,
            full_h: size.height as i32,
            work_x: work.position.x,
            work_y: work.position.y,
            work_w: work.size.width as i32,
            work_h: work.size.height as i32,
            scale_factor: mon.scale_factor(),
        }
    }
}

fn resolve_panel_position(
    saved: Option<settings::PanelPlace>,
    monitors: &[MonitorBounds],
    pointer_monitor: Option<&MonitorBounds>,
    panel_width_logical: f64,
    panel_min_height_logical: f64,
) -> Option<(i32, i32)> {
    if let Some(place) = saved {
        let best = monitors
            .iter()
            .filter_map(|m| {
                let panel_w = (panel_width_logical * m.scale_factor).round() as i32;
                let panel_h = (panel_min_height_logical * m.scale_factor).round() as i32;
                let x1 = i64::from(place.x).max(i64::from(m.full_x));
                let y1 = i64::from(place.y).max(i64::from(m.full_y));
                let x2 = (i64::from(place.x) + i64::from(panel_w))
                    .min(i64::from(m.full_x) + i64::from(m.full_w));
                let y2 = (i64::from(place.y) + i64::from(panel_h))
                    .min(i64::from(m.full_y) + i64::from(m.full_h));
                let area = if x2 > x1 && y2 > y1 { (x2 - x1) * (y2 - y1) } else { 0 };
                (area > 0).then_some((area, m, panel_w, panel_h))
            })
            .max_by_key(|(area, _, _, _)| *area);
        if let Some((_, m, panel_w, panel_h)) = best {
            let max_x = (m.work_x + m.work_w - panel_w).max(m.work_x);
            let max_y = (m.work_y + m.work_h - panel_h).max(m.work_y);
            return Some((place.x.clamp(m.work_x, max_x), place.y.clamp(m.work_y, max_y)));
        }
    }
    let m = pointer_monitor.or_else(|| monitors.first())?;
    let panel_w = (panel_width_logical * m.scale_factor).round() as i32;
    let x = m.work_x + (m.work_w - panel_w) / 2;
    let y = m.work_y + (m.work_h as f64 * 0.2).round() as i32;
    Some((x, y))
}

fn place_panel(app: &AppHandle, panel: &tauri::WebviewWindow, saved: Option<settings::PanelPlace>) {
    let monitors: Vec<MonitorBounds> = app
        .available_monitors()
        .unwrap_or_default()
        .iter()
        .map(MonitorBounds::from_tauri)
        .collect();
    let pointer_monitor = app
        .cursor_position()
        .ok()
        .and_then(|pointer| app.monitor_from_point(pointer.x, pointer.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())
        .map(|mon| MonitorBounds::from_tauri(&mon));
    if let Some((x, y)) = resolve_panel_position(
        saved,
        &monitors,
        pointer_monitor.as_ref(),
        PANEL_WIDTH,
        FIELD_HEIGHT,
    ) {
        let shell = app.state::<Arc<Shell>>();
        shell.panel_placing.store(true, Ordering::SeqCst);
        *shell.panel_placed_pos.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((x, y));
        let _ = panel.set_position(PhysicalPosition::new(x, y));
        shell.panel_placing.store(false, Ordering::SeqCst);
    }
}

fn flush_panel_place(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>();
    if shell.panel_moved_dirty.swap(false, Ordering::SeqCst) {
        let snapshot = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        let _ = snapshot.save(&shell.settings_path);
    }
}

fn show_panel(app: &AppHandle) {
    if !app.state::<Arc<Shell>>().is_set_up() {
        later(app, |app| {
            let _ = show_setup(app);
        });
        return;
    }
    let Some(panel) = panel_window(app) else { return };
    // On the screen with the pointer, centered, a fifth of the way down (or where the user dragged it):
    // the page puts it there in a window that fills the screen (GTK keeps the window maximized while it's hidden).
    if panel.label() == CENTERED_PANEL {
        let _ = panel.maximize();
    } else {
        let saved = app.state::<Arc<Shell>>().settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).panel;
        place_panel(app, &panel, saved);
    }
    let _ = panel.show();
    let _ = panel.set_focus();
    let _ = panel.emit("panel-shown", ());
    if cfg!(debug_assertions) {
        println!("panel: shown");
    }
}

fn toggle_panel(app: &AppHandle) {
    match panel_window(app) {
        Some(panel) if panel.is_visible().unwrap_or(false) => hide_panel(app.clone()),
        _ => show_panel(app),
    }
}

/// The window: searches bigger than the panel (kind filters, a grid of pictures, the preview beside it), the home
/// Findex opens to by hand, and its menu (Choose Folders, Index Now, Settings, Quit) where a desktop has no tray. It's
/// made when it opens and gone when it closes, so a closed window costs nothing. A search the panel hands over is in
/// `window_search`: a new window takes it as it loads, an open one is told.
fn show_window(app: &AppHandle) -> tauri::Result<()> {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    if let Some(window) = app.get_webview_window(WINDOW) {
        if let Some((query, kind)) = shell.window_search.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take() {
            let _ = window.emit("window-search", json!({"query": query, "kind": kind}));
        }
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    // Debug runs look at it hidden: a window on screen takes the keyboard.
    let hidden = shell.options.debug_window.is_some() && !shell.options.debug_show;
    let mut builder = WebviewWindowBuilder::new(app, WINDOW, WebviewUrl::App("index.html?view=window".into()))
        .title("Findex")
        .min_inner_size(820.0, 520.0)
        .visible(false)
        .theme(resolved_tauri_theme(&current_theme(app)));
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .transparent(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .traffic_light_position(LogicalPosition::new(16.0, 33.0))
            .effects(effects_for_appearance(
                &current_appearance(app),
                is_dark_default(app),
                None,
            ));
    }
    // Where it was left, at the size it had, while that's still on a screen; else sized to this screen, centered.
    let place = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).window.clone().filter(|place| place.width >= 820.0 && place.height >= 520.0);
    let position = place.as_ref().and_then(|place| place.x.zip(place.y)).filter(|&(x, y)| {
        app.monitor_from_point(f64::from(x) + 40.0, f64::from(y) + 20.0).ok().flatten().is_some()
    });
    match &place {
        Some(place) => builder = builder.inner_size(place.width, place.height).maximized(place.maximized),
        None => {
            let (width, height) = window_size(app);
            builder = builder.inner_size(width, height);
        }
    }
    if position.is_none() {
        builder = builder.center();
    }
    let window = builder.build()?;
    #[cfg(target_os = "macos")]
    {
        let dark = is_dark_for_window(app, &window);
        let _ = window.set_effects(Some(effects_for_appearance(
            &current_appearance(app),
            dark,
            None,
        )));
    }
    if let Some((x, y)) = position {
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
    if !hidden {
        let _ = window.show();
        let _ = window.set_focus();
    }
    let closing = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { .. } = event {
            remember_place(&closing);
        }
    });
    Ok(())
}

/// Keeps the window's place as it closes (and as Findex quits with it open), for the next time; not a hidden debug
/// run's.
fn remember_place(window: &tauri::WebviewWindow) {
    let shell = window.state::<Arc<Shell>>();
    if !window.is_visible().unwrap_or(false) {
        return;
    }
    let maximized = window.is_maximized().unwrap_or(false);
    let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut place = settings.window.clone().unwrap_or_default();
    place.maximized = maximized;
    // A maximized window keeps the size and place it comes back to.
    if !maximized {
        let reported = *shell.window_inner.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let measured = || window.inner_size().ok().zip(window.scale_factor().ok())
            .map(|(size, scale)| size.to_logical::<f64>(scale)).map(|size| (size.width, size.height));
        if let Some((width, height)) = reported.or_else(measured) {
            (place.width, place.height) = (width, height);
        }
        if !shell.wayland {
            if let Ok(position) = window.outer_position() {
                (place.x, place.y) = (Some(position.x), Some(position.y));
            }
        }
    }
    settings.window = Some(place);
    let _ = settings.save(&shell.settings_path);
}

/// The window's size: 1040 × 700, or less on a small screen (a laptop's 1366 × 768 at 125% has 1093 × 614 to show
/// it in), but never under its least, 820 × 520.
fn window_size(app: &AppHandle) -> (f64, f64) {
    let screen = app.cursor_position().ok().and_then(|pointer| app.monitor_from_point(pointer.x, pointer.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let Some(screen) = screen else { return (1040.0, 700.0) };
    let area = screen.work_area().size.to_logical::<f64>(screen.scale_factor());
    ((area.width * 0.9).clamp(820.0, 1040.0), (area.height * 0.9).clamp(520.0, 700.0))
}

/// Code search's folders: setup's folder list for code, with Save.
fn show_code_folders(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("code-folders") {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    let mut builder = WebviewWindowBuilder::new(app, "code-folders", WebviewUrl::App("index.html?view=code-folders".into()))
        .title("Code Folders")
        .inner_size(720.0, 600.0)
        .resizable(false)
        .maximizable(false)
        .center()
        .theme(resolved_tauri_theme(&current_theme(app)));
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .transparent(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .traffic_light_position(LogicalPosition::new(16.0, 26.0))
            .effects(effects_for_appearance(
                &current_appearance(app),
                is_dark_default(app),
                None,
            ));
    }
    let window = builder.build()?;
    #[cfg(target_os = "macos")]
    {
        let dark = is_dark_for_window(app, &window);
        let _ = window.set_effects(Some(effects_for_appearance(
            &current_appearance(app),
            dark,
            None,
        )));
    }
    Ok(())
}

/// The setup window (first launch, and Choose Folders… later). Debug runs that click through it keep it hidden.
fn show_setup(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("setup") {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    let hidden = app.state::<Arc<Shell>>().options.debug_setup;
    let mut builder = WebviewWindowBuilder::new(app, "setup", WebviewUrl::App("index.html?view=setup".into()))
        .title("Set Up Findex")
        .inner_size(720.0, 600.0)
        .resizable(false)
        .maximizable(false)
        .center()
        .visible(!hidden)
        .theme(resolved_tauri_theme(&current_theme(app)));
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .transparent(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .traffic_light_position(LogicalPosition::new(16.0, 26.0))
            .effects(effects_for_appearance(
                &current_appearance(app),
                is_dark_default(app),
                None,
            ));
    }
    let window = builder.build()?;
    #[cfg(target_os = "macos")]
    {
        let dark = is_dark_for_window(app, &window);
        let _ = window.set_effects(Some(effects_for_appearance(
            &current_appearance(app),
            dark,
            None,
        )));
    }
    Ok(())
}

/// Settings: opening at login, centering the panel (where the desktop places windows), and where the shortcut is.
fn show_settings(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.show();
        let _ = window.set_focus();
        return Ok(());
    }
    let options = &app.state::<Arc<Shell>>().options;
    let mut builder = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html?view=settings".into()))
        .title("Findex Settings")
        .inner_size(680.0, 660.0)
        .resizable(false)
        .maximizable(false)
        .center()
        .visible(!options.debug_settings || options.debug_show)
        .theme(resolved_tauri_theme(&current_theme(app)));
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .transparent(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            .traffic_light_position(LogicalPosition::new(16.0, 26.0))
            .effects(effects_for_appearance(
                &current_appearance(app),
                is_dark_default(app),
                None,
            ));
    }
    let window = builder.build()?;
    #[cfg(target_os = "macos")]
    {
        let dark = is_dark_for_window(app, &window);
        let _ = window.set_effects(Some(effects_for_appearance(
            &current_appearance(app),
            dark,
            None,
        )));
    }
    Ok(())
}

/// What the Settings window shows.
#[tauri::command]
fn settings_info(app: AppHandle, shell: State<'_, Arc<Shell>>) -> Value {
    let settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    json!({
        "openAtLogin": shell.opens_at_login() && app.autolaunch().is_enabled().unwrap_or(false),
        "canOpenAtLogin": shell.opens_at_login(),
        "centered": settings.center_panel,
        "processorOnly": settings.processor_only,
        "language": settings.language,
        "theme": settings.theme,
        "appearance": settings.appearance,
        "modelSource": settings.model_source,
        "modelMirrorUrl": settings.model_mirror_url,
        "canChooseTrayClick": cfg!(any(windows, target_os = "macos")),
        "trayClick": if settings.tray_click == "panel" { "panel" } else { "window" },
        "canCenter": shell.wayland,
        "hotkey": shell.hotkey_text(),
        "shortcut": {"method": shell.shortcut.name(), "command": hotkey::toggle_command()},
        "folders": shell.folders(),
        "skipped": settings.skipped,
        "skipTypes": settings.skip_types,
        "indexHours": {"on": settings.index_hours_on, "start": settings.index_hours.start, "end": settings.index_hours.end},
        "storage": storage(&shell),
        "code": {
            "folders": shell.code_folders(),
            "skipped": settings.code_skipped,
            "editor": if settings.code_editor == "default" { "default" } else {
                editors::chosen(&settings.code_editor).map(|(editor, _)| editor.id).unwrap_or("default")
            },
            "editors": editors::installed().iter().map(|(editor, _)| json!({"id": editor.id, "name": editor.name}))
                .collect::<Vec<_>>(),
        },
        "state": shell.snapshot(),
        "updateChecks": !settings.update_checks_off,
        "installsUpdates": updates::installs_itself(),
        "forkUpdatesConfigured": false,
        "version": app.package_info().version.to_string(),
        "licenses": licenses_file(&app).is_some(),
        "diskIndexHelperPath": disk_index::resolve_executable(shell.options.disk_index.as_deref()).map(|p| p.display().to_string()),
        "diskIndexDir": disk_index::index_dir().map(|p| p.display().to_string()),
        "debug": shell.options.debug_settings,
    })
}

/// Recursively sums regular file sizes inside `path` (skipping symlinks to avoid cycles).
fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| {
            let entry_path = entry.path();
            match std::fs::symlink_metadata(&entry_path) {
                Ok(meta) if meta.is_file() => meta.len(),
                Ok(meta) if meta.is_dir() => dir_size(&entry_path),
                _ => 0,
            }
        })
        .sum()
}

/// Where the model and the index are, and how big the index is on disk (its database and write-ahead log).
fn storage(shell: &Shell) -> Value {
    let index = shell.options.index_folder();
    let size = |name: &str| -> u64 {
        let Some(index) = &index else { return 0 };
        ["", "-wal", "-shm"].iter().filter_map(|end| std::fs::metadata(index.join(format!("{name}{end}"))).ok()).map(|file| file.len()).sum()
    };
    let models = shell.options.models_folder();
    let models_bytes = models.as_deref().map(dir_size).unwrap_or(0);
    let disk_index = disk_index::index_dir();
    let disk_index_bytes = disk_index.as_deref().map(dir_size).unwrap_or(0);
    json!({
        "index": index.as_ref().map(|folder| folder.display().to_string()),
        "indexBytes": size("index.sqlite"),
        "codeBytes": size("code.sqlite"),
        "models": models.map(|folder| folder.display().to_string()),
        "modelsBytes": models_bytes,
        "diskIndex": disk_index.as_ref().map(|folder| folder.display().to_string()),
        "diskIndexBytes": disk_index_bytes,
    })
}

/// Settings → General, recording a new shortcut: the current one is let go meanwhile (`held`), so that pressing it
/// reaches the page instead of opening the panel, and taken again after.
#[tauri::command]
fn hold_hotkey(app: AppHandle, shell: State<'_, Arc<Shell>>, held: bool) {
    if shell.shortcut != Method::Grab {
        return;
    }
    let hotkey = shell.hotkey();
    let shortcuts = app.global_shortcut();
    if held {
        let _ = shortcuts.unregister(hotkey.as_str());
    } else if !shortcuts.is_registered(hotkey.as_str()) {
        let _ = shortcuts.register(hotkey.as_str());
    }
}

/// Settings → General: a new shortcut for the panel, where Findex grabs it itself (Windows, X11; GNOME and KDE keep it in
/// their own settings). The new one is registered before the old one goes, so one another app holds is refused and the
/// old one stays. Returns the shortcut as it's shown.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DroppedPathInfo {
    path: String,
    is_dir: bool,
    parent_dir: String,
}

#[tauri::command]
fn classify_dropped_paths(paths: Vec<String>) -> Vec<DroppedPathInfo> {
    paths
        .into_iter()
        .filter_map(|raw| {
            let path = PathBuf::from(&raw);
            let meta = std::fs::metadata(&path).ok()?;
            let is_dir = meta.is_dir();
            let parent_dir = if is_dir {
                raw.clone()
            } else {
                path.parent()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| raw.clone())
            };
            Some(DroppedPathInfo {
                path: raw,
                is_dir,
                parent_dir,
            })
        })
        .collect()
}

#[tauri::command]
fn set_hotkey_test_mode(shell: State<'_, Arc<Shell>>, active: bool) {
    shell.hotkey_testing.store(active, Ordering::SeqCst);
}

#[tauri::command]
fn set_hotkey(app: AppHandle, shell: State<'_, Arc<Shell>>, hotkey: String) -> Result<String, String> {
    if shell.shortcut != Method::Grab {
        return Err("This desktop keeps the shortcut in its own settings.".into());
    }
    let old = shell.hotkey();
    if hotkey != old {
        let shortcuts = app.global_shortcut();
        shortcuts.register(hotkey.as_str())
            .map_err(|_| format!("{} can't be used: another app may have it.", shortcut_text(&hotkey)))?;
        if shortcuts.is_registered(old.as_str()) {
            let _ = shortcuts.unregister(old.as_str());
        }
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.hotkey = hotkey;
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    *shell.hotkey_conflict.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    emit_settings_changed(&app, &shell);
    Ok(shell.hotkey_text())
}

/// Settings → Folders: stops searching a folder (and what's skipped inside it); its files leave the index.
#[tauri::command]
fn remove_folder(app: AppHandle, shell: State<'_, Arc<Shell>>, folder: String) -> Result<(), String> {
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let inside = |path: &str| Path::new(path).starts_with(&folder);
        settings.folders.retain(|path| path != &folder);
        settings.skipped.retain(|path| !inside(path));
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    shell.prune.store(true, Ordering::SeqCst);
    apply_folders(&app);
    Ok(())
}

/// The folders with code offered for code search: the home folder's (`code.rs`), or `--offer-code`'s; none in a dev run
/// without it, which never offers real folders.
fn offered_code(app: &AppHandle, shell: &Shell) -> Vec<String> {
    let folders = match (&shell.options.offered_code, shell.dev_run()) {
        (Some(folders), _) => folders.clone(),
        (None, true) => Vec::new(),
        (None, false) => app.path().home_dir().map(|home| code::candidates(&home)).unwrap_or_default(),
    };
    folders.iter().map(|folder| folder.display().to_string()).collect()
}

/// The code folders window (setup's folder list for code): the folders with code it offers, those chosen, and the
/// folders skipped in them.
#[tauri::command]
async fn code_setup_info(app: AppHandle, shell: State<'_, Arc<Shell>>) -> Result<Value, String> {
    let shell = shell.inner().clone();
    let offered = {
        let (app, shell) = (app.clone(), shell.clone());
        tauri::async_runtime::spawn_blocking(move || offered_code(&app, &shell)).await.map_err(|error| error.to_string())?
    };
    Ok(json!({
        "code": true,
        "setUp": true,
        "offered": offered,
        "chosen": shell.code_folders(),
        "skipped": shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).code_skipped.clone(),
    }))
}

/// The code folders window's Save: the folders whose code is searched (code search starts with the first; none turns
/// it off), and the folders skipped in them.
#[tauri::command]
fn set_code_folders(app: AppHandle, shell: State<'_, Arc<Shell>>, folders: Vec<String>, skipped: Vec<String>)
    -> Result<(), String> {
    if folders.is_empty() {
        return turn_off_code(app, shell);
    }
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if settings.code_folders.iter().any(|folder| !folders.contains(folder)) {
            shell.prune.store(true, Ordering::SeqCst);
        }
        settings.code_folders = folders;
        settings.code_skipped = skipped;
        settings.delete_code_index = false;
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    apply_folders(&app);
    Ok(())
}

#[tauri::command]
fn choose_code_folders(app: AppHandle, shell: State<'_, Arc<Shell>>) {
    if shell.is_set_up() || app.get_webview_window(WINDOW).is_some() {
        show_window_with_overlay(&app, "code-folders");
    } else {
        later(&app, |app| {
            let _ = show_code_folders(app);
        });
    }
}

/// Settings → Code: stops searching the code in a folder (its files leave the code index).
#[tauri::command]
fn remove_code_folder(app: AppHandle, shell: State<'_, Arc<Shell>>, folder: String) -> Result<(), String> {
    let off = {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let inside = |path: &str| Path::new(path).starts_with(&folder);
        settings.code_folders.retain(|path| path != &folder);
        settings.code_skipped.retain(|path| !inside(path));
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
        settings.code_folders.is_empty()
    };
    if off {
        return turn_off_code(app, shell);
    }
    shell.prune.store(true, Ordering::SeqCst);
    apply_folders(&app);
    Ok(())
}

/// Settings → Code → Turn Off Code Search: no code folders, and the code index is deleted once the helpers let it go
/// (the search service closes it on hearing there are none; the index helper starts again without it).
#[tauri::command]
fn turn_off_code(app: AppHandle, shell: State<'_, Arc<Shell>>) -> Result<(), String> {
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.code_folders.clear();
        settings.code_skipped.clear();
        settings.delete_code_index = true;
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    shell.session.update_folder_flags(!shell.folders().is_empty(), false);
    shell.search.update_launch(shell.search_launch());
    emit_settings_changed(&app, &shell);
    let shell = shell.inner().clone();
    let request = folders_request(&shell);
    tauri::async_runtime::spawn(async move {
        let _ = shell.search.ask(request).await;
        // Stopped rather than asked to sync: one still reading code holds the code index until it's done.
        shell.index.stop();
        watch_folders(&app);
        delete_code_index(&shell);
    });
    Ok(())
}

/// Settings → General: what a click on the tray icon does ("window" or "panel").
#[tauri::command]
fn set_tray_click(shell: State<'_, Arc<Shell>>, click: String) -> Result<(), String> {
    let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    settings.tray_click = if click == "panel" { click } else { String::new() };
    settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))
}

/// Disabled fork update stubs retained only if referenced internally.
#[allow(dead_code)]
async fn check_for_updates(app: AppHandle) {
    updates::check(&app, true).await;
}

#[allow(dead_code)]
fn offer_update(app: AppHandle) {
    updates::offer(&app);
}

#[allow(dead_code)]
fn set_update_checks(shell: State<'_, Arc<Shell>>, on: bool) -> Result<(), String> {
    let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    settings.update_checks_off = !on;
    settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))
}

/// Settings → Code: the editor code results open in (an editor's id, or "default" for the file's default app).
#[tauri::command]
fn set_code_editor(shell: State<'_, Arc<Shell>>, editor: String) -> Result<(), String> {
    let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    settings.code_editor = editor;
    settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))
}

/// Settings → Folders: the folders skipped inside the ones searched.
#[tauri::command]
fn set_skipped(app: AppHandle, shell: State<'_, Arc<Shell>>, skipped: Vec<String>) -> Result<(), String> {
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.skipped = skipped;
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    apply_folders(&app);
    Ok(())
}

/// Settings → Folders: file types to leave out, as typed ("heic, .txt").
#[tauri::command]
fn set_skip_types(app: AppHandle, shell: State<'_, Arc<Shell>>, types: String) -> Result<Vec<String>, String> {
    let mut list: Vec<String> = types
        .split(|c: char| c == ',' || c.is_whitespace())
        .map(|kind| kind.trim().trim_start_matches('.').to_lowercase())
        .filter(|kind| !kind.is_empty())
        .collect();
    list.dedup();
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if settings.skip_types == list {
            return Ok(list);
        }
        settings.skip_types = list.clone();
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    apply_folders(&app);
    Ok(list)
}

/// Settings → Folders: "Index only at set hours".
#[tauri::command]
fn set_index_hours(app: AppHandle, shell: State<'_, Arc<Shell>>, on: bool, start: u32, end: u32) -> Result<(), String> {
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.index_hours_on = on;
        settings.index_hours = hours::Hours { start: start % 1440, end: end % 1440 };
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    held_now(&app);
    Ok(())
}

#[tauri::command]
fn set_open_at_login(app: AppHandle, shell: State<'_, Arc<Shell>>, on: bool) -> Result<(), String> {
    if !shell.opens_at_login() {
        return Err("not in a dev run".into());
    }
    let autolaunch = app.autolaunch();
    (if on { autolaunch.enable() } else { autolaunch.disable() }).map_err(|error| error.to_string())?;
    #[cfg(target_os = "linux")]
    if on {
        repair_login_entry(&app);
    }
    Ok(())
}

/// An AppImage unpacked with `--appimage-extract` and started through its AppRun has no $APPIMAGE, so the login entry
/// the autostart plugin writes names the inner binary. Started that way at login, WebKit can't find its helper
/// programs (their path is relative to the folder AppRun changes into) and Findex dies before showing anything. The
/// entry is made to run AppRun instead.
#[cfg(target_os = "linux")]
fn repair_login_entry<M: Manager<Wry>>(app: &M) {
    if std::env::var_os("APPIMAGE").is_some() {
        return;
    }
    let Some(appdir) = std::env::var_os("APPDIR") else { return };
    let apprun = PathBuf::from(appdir).join("AppRun");
    if !apprun.is_file() {
        return;
    }
    let Ok(config) = app.path().config_dir() else { return };
    let path = config.join("autostart").join(format!("{}.desktop", app.package_info().name));
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let fixed = with_exec(&text, &format!("\"{}\" --at-login", apprun.display()));
    if fixed != text {
        if let Err(error) = std::fs::write(&path, fixed) {
            eprintln!("findex-shell: can't fix the login entry: {error}");
        }
    }
}

/// A desktop entry with its Exec line replaced.
#[cfg(any(target_os = "linux", test))]
fn with_exec(text: &str, exec: &str) -> String {
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| if line.starts_with("Exec=") { format!("Exec={exec}") } else { line.to_string() })
        .collect();
    lines.push(String::new());
    lines.join("\n")
}

/// The model on the processor from now on (the running search service and indexing helper are ended; they start
/// again with the new environment when next needed).
#[tauri::command]
fn set_processor_only(app: AppHandle, shell: State<'_, Arc<Shell>>, on: bool) -> Result<(), String> {
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.processor_only = on;
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    shell.search.update_launch(shell.search_launch());
    shell.search.stop();
    shell.index.stop();
    later(&app, run_index);
    Ok(())
}

#[tauri::command]
fn set_center_panel(app: AppHandle, shell: State<'_, Arc<Shell>>, on: bool) -> Result<(), String> {
    {
        let mut settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        settings.center_panel = on;
        settings.save(&shell.settings_path).map_err(|error| format!("can't save the settings: {error}"))?;
    }
    later(&app, remake_panel);
    Ok(())
}

/// "CommandOrControl+Shift+Space" as people read it here: "Ctrl+Shift+Space", or "⇧⌘Space" on a Mac.
fn shortcut_text(accelerator: &str) -> String {
    let parts: Vec<&str> = accelerator.split('+').collect();
    if cfg!(target_os = "macos") {
        let mut text = String::new();
        for (name, sign) in [("Ctrl", "⌃"), ("Control", "⌃"), ("Alt", "⌥"), ("Option", "⌥"), ("Shift", "⇧"),
                             ("CommandOrControl", "⌘"), ("CmdOrCtrl", "⌘"), ("Cmd", "⌘"), ("Command", "⌘"),
                             ("Super", "⌘")] {
            if parts.iter().any(|part| part.eq_ignore_ascii_case(name)) && !text.contains(sign) {
                text.push_str(sign);
            }
        }
        return text + parts.last().copied().unwrap_or_default();
    }
    parts
        .iter()
        .map(|part| match *part {
            "CommandOrControl" | "CmdOrCtrl" | "Control" => "Ctrl",
            "Super" if cfg!(windows) => "Win",
            other => other,
        })
        .collect::<Vec<_>>()
        .join("+")
}

// MARK: The tray

fn make_tray(app: &AppHandle, shell: &Arc<Shell>) -> tauri::Result<()> {
    let lang = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).language.clone();
    let labels = tray_menu_labels(&lang);
    let status = MenuItem::with_id(app, "status", "Starting…", false, None::<&str>)?;
    let accelerator = (shell.shortcut == Method::Grab).then(|| shell.hotkey());
    let search = MenuItem::with_id(app, "search", labels.search, true, accelerator.as_deref())?;
    let open = MenuItem::with_id(app, "open", labels.open, true, None::<&str>)?;
    let folders = MenuItem::with_id(app, "folders", labels.folders, true, None::<&str>)?;
    let index = MenuItem::with_id(app, "index", labels.index, true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", labels.pause, true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", labels.settings, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", labels.quit, true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[&status, &separator, &search, &open, &folders, &index, &pause, &settings,
          &PredefinedMenuItem::separator(app)?, &quit_item],
    )?;
    let look = tray_icon::Look::new(None, false);
    *shell.tray_look.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(look);
    let builder = TrayIconBuilder::with_id("findex")
        .icon(tray_icon::image(look))
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip("Findex")
        .show_menu_on_left_click(false);
    let builder = if cfg!(target_os = "macos") {
        builder
    } else {
        builder.menu(&menu)
    };
    builder
        .on_menu_event(|app, event| match event.id().as_ref() {
            "search" => show_panel(app),
            "open" => show_window_or_setup(app),
            "folders" => later(app, |app| {
                let _ = show_setup(app);
            }),
            "index" => run_index(app),
            "pause" => {
                let paused = app.state::<Arc<Shell>>().status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).paused;
                set_paused(app, !paused);
            }
            "settings" => later(app, |app| {
                let _ = show_settings(app);
            }),
            "update" => updates::offer(app),
            "quit" => quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button, button_state: MouseButtonState::Up, rect, .. } = event {
                let app = tray.app_handle();
                #[cfg(target_os = "macos")]
                if button == MouseButton::Left
                    && app.state::<Arc<Shell>>().settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).tray_click == "panel"
                {
                    toggle_panel(app);
                } else if matches!(button, MouseButton::Left | MouseButton::Right) {
                    toggle_tray_menu(app, rect);
                }
                #[cfg(not(target_os = "macos"))]
                if button == MouseButton::Left {
                    if app.state::<Arc<Shell>>().settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).tray_click == "panel" {
                        toggle_panel(app);
                    } else {
                        show_window_or_setup(app);
                    }
                }
            }
        })
        .build(app)?;
    *shell.status_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(status);
    *shell.search_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(search);
    *shell.open_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(open);
    *shell.folders_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(folders);
    *shell.index_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(index);
    *shell.pause_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(pause);
    *shell.settings_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(settings);
    *shell.quit_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(quit_item);
    *shell.tray_menu.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(menu);
    Ok(())
}

fn refresh_tray_labels(shell: &Shell, lang: &str) {
    let labels = tray_menu_labels(lang);
    let paused = shell.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).paused;
    if let Some(item) = shell.search_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = item.set_text(labels.search);
    }
    if let Some(item) = shell.open_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = item.set_text(labels.open);
    }
    if let Some(item) = shell.folders_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = item.set_text(labels.folders);
    }
    if let Some(item) = shell.index_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = item.set_text(labels.index);
    }
    if let Some(item) = shell.pause_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = item.set_text(if paused { labels.resume } else { labels.pause });
    }
    if let Some(item) = shell.settings_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = item.set_text(labels.settings);
    }
    if let Some(item) = shell.quit_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = item.set_text(labels.quit);
    }
}

/// "Index only at set hours": every half minute, whether indexing may run now. Leaving the hours stops the index helper
/// (what it was reading is read again later); entering them starts one.
fn watch_hours(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || loop {
        held_now(&app);
        std::thread::sleep(Duration::from_secs(30));
    });
}

/// Brings the hold up to date with the clock and the setting.
fn held_now(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    let held = {
        let settings = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        (settings.index_hours_on && !settings.index_hours.contains(hours::now())).then(|| hours::clock(settings.index_hours.start))
    };
    let before = std::mem::replace(&mut shell.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).held_until, held.clone());
    if before == held {
        return;
    }
    if held.is_some() {
        let stopping = shell.clone();
        std::thread::spawn(move || stopping.index.stop());
    }
    changed(app);
    if held.is_none() {
        run_index(app);
    }
}

/// Pause Indexing stops the index helper (what it was reading is read again later) and starts none until Resume; search
/// goes on. As on the Mac, a new launch isn't paused.
fn set_paused(app: &AppHandle, paused: bool) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    shell.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).paused = paused;
    if paused {
        // It may take a moment to leave (up to two seconds): not on the main thread.
        let stopping = shell.clone();
        std::thread::spawn(move || stopping.index.stop());
    }
    changed(app);
    if !paused {
        run_index(app);
    }
}

/// A problem to see in the tray's first line (the shortcut is taken…), until indexing next has news.
fn set_status(app: &AppHandle, text: &str) {
    if let Some(status) = app.state::<Arc<Shell>>().status_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = status.set_text(text);
    }
}

/// Indexing or the model moved on: the tray's first line and items, and every page, follow (status.rs has the words).
fn changed(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    let snapshot = shell.snapshot();
    let folders = !shell.folders().is_empty();
    if let Some(status) = shell.status_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = status.set_text(snapshot["line"].as_str().unwrap_or_default());
    }
    if let Some(index) = shell.index_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let _ = index.set_enabled(folders && snapshot["busy"] == false);
    }
    if let Some(pause) = shell.pause_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner).as_ref() {
        let lang = shell.settings.lock().unwrap_or_else(std::sync::PoisonError::into_inner).language.clone();
        let labels = tray_menu_labels(&lang);
        let _ = pause.set_text(if snapshot["paused"] == true { labels.resume } else { labels.pause });
        let _ = pause.set_enabled(folders);
    }
    update_line(app, &shell);
    // The ring when it moves a step, the bars when paused, a dot while an update waits.
    let look = tray_icon::Look::new(snapshot["progress"].as_f64(), snapshot["paused"] == true)
        .with_update(!snapshot["update"].is_null());
    let mut shown = shell.tray_look.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if shown.is_some() && *shown != Some(look) && tray_host_present(&shell) {
        if let Some(tray) = app.tray_by_id("findex") {
            if tray
                .set_icon_with_as_template(Some(tray_icon::image(look)), cfg!(target_os = "macos"))
                .is_ok()
            {
                *shown = Some(look);
            }
        }
    }
    drop(shown);
    let _ = app.emit("state", snapshot);
}

/// Whether something will draw the tray icon. On Linux libappindicator needs a StatusNotifier host (a bar with a
/// tray); without one (Hyprland without a bar's tray, a bare session) every redraw logs a Gtk-CRITICAL, so the icon is
/// left as it is until a host shows up, asked again every 30 s. Elsewhere there's always one.
fn tray_host_present(shell: &Shell) -> bool {
    #[cfg(target_os = "linux")]
    {
        let mut known = shell.tray_host.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((present, asked)) = *known {
            if present || asked.elapsed() < std::time::Duration::from_secs(30) {
                return present;
            }
        }
        let present = (|| -> zbus::Result<bool> {
            let connection = zbus::blocking::Connection::session()?;
            let bus = zbus::blocking::fdo::DBusProxy::new(&connection)?;
            Ok(bus.name_has_owner("org.kde.StatusNotifierWatcher".try_into()?)?)
        })()
        .unwrap_or(true);   // can't tell: draw as before
        if known.map_or(true, |(was, _)| was != present) {
            eprintln!("findex-shell: tray host {}", if present { "found" } else { "not found: the icon isn't redrawn" });
        }
        *known = Some((present, std::time::Instant::now()));
        present
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = shell;
        true
    }
}

/// The waiting update's line in the tray menu, under the status line: added when one is found, its words following the
/// download, gone when there's none.
fn update_line(app: &AppHandle, shell: &Shell) {
    let menu = shell.tray_menu.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(menu) = menu.as_ref() else { return };
    let mut shown = shell.update_item.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match (shell.updates.menu_text(), shown.as_ref()) {
        (Some((text, enabled)), Some((item, _))) => {
            let _ = item.set_text(text);
            let _ = item.set_enabled(enabled);
        }
        (Some((text, enabled)), None) => {
            let made = MenuItem::with_id(app, "update", text, enabled, None::<&str>)
                .and_then(|item| Ok((item, PredefinedMenuItem::separator(app)?)));
            if let Ok((item, line)) = made {
                if menu.insert(&item, 2).is_ok() && menu.insert(&line, 3).is_ok() {
                    *shown = Some((item, line));
                }
            }
        }
        (None, Some((item, line))) => {
            let _ = menu.remove(item);
            let _ = menu.remove(line);
            *shown = None;
        }
        (None, None) => {}
    }
}

// MARK: The helpers' events

fn search_event(app: &AppHandle, event: Value) {
    if cfg!(debug_assertions) {
        println!("search: {event}");
    }
    if event["event"] == "ready" {
        if let Some(index) = event["index"].as_str() {
            let _ = app.asset_protocol_scope().allow_directory(Path::new(index).join("previews"), false);
        }
    }
    if event["event"] == "encoder" {
        if let Some(state) = event["state"].as_str() {
            app.state::<Arc<Shell>>().session.set_encoder_state(state.to_string());
        }
    }
    let _ = app.emit("helper", json!({"from": "search", "event": event}));
}

fn index_event(app: &AppHandle, event: Value) {
    if cfg!(debug_assertions) {
        println!("index: {event}");
    }
    app.state::<Arc<Shell>>().status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).apply(&event);
    match event["event"].as_str().unwrap_or_default() {
        "file" | "rest" => reload(app, false),
        "idle" => {
            reload(app, true);
            // A debug run through setup searches once the first index is in.
            let shell = app.state::<Arc<Shell>>();
            if let Some(query) = &shell.options.debug_query {
                if shell.options.debug_setup && !shell.debug_query_sent.swap(true, Ordering::SeqCst) {
                    let label = *shell.panel_label.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                    let _ = app.emit_to(label, "debug-query", query.clone());
                }
            }
        }
        "exit" => reload(app, true),
        "ended" => index_ended(app, &event),
        _ => {}
    }
    changed(app);
    let _ = app.emit("helper", json!({"from": "index", "event": event}));
}

/// The index helper ended by itself (helper.rs's "ended"). A sync asked of it as it was leaving (it exits a minute after
/// it's done) still has to happen; its watchdog's exit (75: a file whose reading ran away, which the next helper skips)
/// starts another, though not over and over if something else is wrong (as the Mac app's `Engine.helperExited`).
fn index_ended(app: &AppHandle, event: &Value) {
    const STOPPED_ON_FILE: i64 = 75;
    let shell = app.state::<Arc<Shell>>().inner().clone();
    let again = if event["status"].as_i64() == Some(STOPPED_ON_FILE) {
        let mut stops = shell.watchdog_stops.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        stops.retain(|stop| stop.elapsed() < Duration::from_secs(600));
        stops.push(Instant::now());
        if stops.len() > 3 {
            eprintln!("findex-shell: indexing stopped on files 4 times in 10 min");
        }
        stops.len() <= 3
    } else {
        event["owed"] == true && event["status"].as_i64() == Some(0)
    };
    if again {
        run_index(app);
    }
}

fn model_event(app: &AppHandle, event: Value) {
    if cfg!(debug_assertions) && event["event"] != "progress" {
        println!("model: {event}");
    }
    let shell = app.state::<Arc<Shell>>().inner().clone();
    let before = shell.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
    let state = match event["event"].as_str().unwrap_or_default() {
        "progress" => {
            let (bytes, total) = (event["all_bytes"].as_f64().unwrap_or(0.0), event["all_total"].as_f64().unwrap_or(MODEL_TOTAL_BYTES));
            let source = event["source"].as_str().or_else(|| before["source"].as_str());
            let mirror = event["mirror"].as_str().or_else(|| before["mirror"].as_str());
            json!({"state": "downloading", "bytes": bytes, "total": total, "source": source, "mirror": mirror})
        }
        "file" => {
            let bytes = before["bytes"].as_f64().unwrap_or(0.0);
            let total = before["total"].as_f64().unwrap_or(MODEL_TOTAL_BYTES);
            json!({
                "state": "downloading",
                "bytes": bytes,
                "total": total,
                "from": event["from"],
                "source": event["source"],
                "mirror": event["mirror"],
            })
        }
        "verifying" => json!({"state": "checking", "source": before["source"], "mirror": before["mirror"]}),
        "waiting" => json!({"state": "waiting", "source": before["source"], "mirror": before["mirror"]}),
        // Where it got to stays shown while it waits to try again or switches mirror.
        "retry" => json!({
            "state": "downloading",
            "bytes": before["bytes"].as_f64().unwrap_or(0.0),
            "total": before["total"].as_f64().unwrap_or(MODEL_TOTAL_BYTES),
            "source": event["source"].as_str().or_else(|| before["source"].as_str()),
            "mirror": before["mirror"],
            "switching": event["switching"].as_bool().unwrap_or(false),
            "problem": event["message"],
        }),
        "done" => {
            shell.model_rerun.store(false, Ordering::SeqCst);
            json!({"state": "ready"})
        }
        "error" => json!({"state": "failed", "message": event["message"], "source": before["source"], "mirror": before["mirror"]}),
        // The helper ended without saying done or why. The files may all be there (it died after the last one on
        // some Linux systems before 0.7.0-beta.2): run it once more, which verifies them and says done, or goes on.
        "stopped" => {
            if !shell.model_rerun.swap(true, Ordering::SeqCst) && shell.model.run(&shell.download_launch()).is_ok() {
                json!({"state": "checking"})
            } else {
                json!({"state": "failed", "message": "the download stopped"})
            }
        }
        _ => return,
    };
    let ready = state["state"] == "ready";
    *shell.model_state.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = state.clone();
    let _ = app.emit("model", state);
    changed(app);
    if ready {
        measure_then_index(app);
    }
}

/// Once the model is in: this computer's speed with the model (`findex-engine speed --model --if-needed`: once, kept beside
/// the index; estimates on Linux and Windows go by it until indexing has measured enough itself), then indexing.
fn measure_then_index(app: &AppHandle) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    // A Mac times itself without the model (Metal, and Vision for the OCR that indexing runs there).
    if cfg!(target_os = "macos") {
        return run_index(app);
    }
    if shell.measuring.swap(true, Ordering::SeqCst) {
        return;
    }
    shell.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).measuring = true;
    changed(app);
    let app = app.clone();
    std::thread::spawn(move || {
        // Setup's folder estimates (walking folders, reading PDFs and media) would slow the check, and Findex would then
        // take this computer for slower than it is: they go first (two minutes at most).
        let waiting = Instant::now();
        while shell.estimating.load(Ordering::SeqCst) > 0 && waiting.elapsed() < Duration::from_secs(120) {
            std::thread::sleep(Duration::from_millis(250));
        }
        // The check itself waits (a minute at most) for other programs to settle: just after the model's download a
        // virus scanner reads the new files, and at a login everything starts at once.
        let mut command = std::process::Command::new(&shell.options.helper);
        command.args(["speed", "--model", "--if-needed", "--when-quiet", "60", "--json"]).args(shell.index_arguments());
        if let Some(models) = &shell.options.models {
            command.env("FINDEX_MODELS", models);
        }
        // Its reply goes to speed.log after what it said on the way (the model's own lines go to the index's worker.log).
        let log = std::fs::OpenOptions::new().create(true).append(true).open(shell.logs.join("speed.log")).ok();
        if let Some(log) = log.as_ref().and_then(|log| log.try_clone().ok()) {
            command.stderr(log);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let started = hours::clock(hours::now());
        command.stdout(std::process::Stdio::piped());
        let output = command.spawn().and_then(|child| {
            helper::adopt(&child);
            child.wait_with_output()
        });
        let reply = match output {
            Ok(output) => String::from_utf8_lossy(&output.stdout).lines().filter_map(|line| serde_json::from_str(line).ok())
                .last().unwrap_or_else(|| json!({"event": "speed", "error": format!("exit {}", output.status)})),
            Err(error) => json!({"event": "speed", "error": error.to_string()}),
        };
        if let Some(mut log) = log {
            use std::io::Write;
            let _ = writeln!(log, "speed check from {started}: {reply}");
        }
        if cfg!(debug_assertions) {
            println!("speed: {reply}");
        }
        shell.measuring.store(false, Ordering::SeqCst);
        shell.status.lock().unwrap_or_else(std::sync::PoisonError::into_inner).measuring = false;
        let _ = app.emit("speed", reply);
        changed(&app);
        run_index(&app);
    });
}

/// Has the search service read the index again: at once when indexing settles, else at most every three seconds.
fn reload(app: &AppHandle, now: bool) {
    let shell = app.state::<Arc<Shell>>().inner().clone();
    if shell.quitting.load(Ordering::SeqCst) {
        return;
    }
    {
        let mut reloaded = shell.reloaded.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !now && reloaded.elapsed() < Duration::from_secs(3) {
            return;
        }
        *reloaded = Instant::now();
    }
    tauri::async_runtime::spawn(async move {
        let reply = shell.search.ask(json!({"op": "reload"})).await;
        if cfg!(debug_assertions) {
            println!("search: reload {reply:?}");
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn login_entry_exec_is_replaced() {
        let entry = "[Desktop Entry]\nType=Application\nExec=/home/me/.local/opt/findex-engine/usr/bin/findex-shell --at-login\nName=Findex\n";
        let fixed = super::with_exec(entry, "\"/home/me/.local/opt/findex-engine/AppRun\" --at-login");
        assert_eq!(fixed, "[Desktop Entry]\nType=Application\nExec=\"/home/me/.local/opt/findex-engine/AppRun\" --at-login\nName=Findex\n");
    }

    #[test]
    fn dir_size_sums_nested_files() {
        let root = std::env::temp_dir().join(format!("findex-engine-dir-size-{}", std::process::id()));
        let nested = root.join("sub");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(root.join("a.bin"), vec![1u8; 120]).unwrap();
        std::fs::write(nested.join("b.bin"), vec![2u8; 340]).unwrap();
        assert_eq!(super::dir_size(&root), 460);
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(super::dir_size(&root), 0);
    }

    fn test_monitor(full_x: i32, full_y: i32, full_w: i32, full_h: i32, work_y: i32, work_h: i32, scale_factor: f64) -> super::MonitorBounds {
        super::MonitorBounds {
            full_x,
            full_y,
            full_w,
            full_h,
            work_x: full_x,
            work_y,
            work_w: full_w,
            work_h,
            scale_factor,
        }
    }

    #[test]
    fn resolve_panel_position_centers_by_default() {
        let primary = test_monitor(0, 0, 2880, 1800, 60, 1680, 2.0);
        let pos = super::resolve_panel_position(None, &[primary], Some(&primary), 780.0, 56.0);
        // panel_w = 1560, x = (2880 - 1560) / 2 = 660, y = 60 + round(1680 * 0.2) = 396
        assert_eq!(pos, Some((660, 396)));
    }

    #[test]
    fn resolve_panel_position_preserves_and_clamps_saved_position() {
        let primary = test_monitor(0, 0, 2880, 1800, 60, 1680, 2.0);
        let inside = super::resolve_panel_position(
            Some(crate::settings::PanelPlace { x: 420, y: 260 }),
            &[primary],
            Some(&primary),
            780.0,
            56.0,
        );
        assert_eq!(inside, Some((420, 260)));

        // Partially overhanging past bottom-right work area clamps cleanly inside work area
        let clamped = super::resolve_panel_position(
            Some(crate::settings::PanelPlace { x: 2000, y: 1700 }),
            &[primary],
            Some(&primary),
            780.0,
            56.0,
        );
        // max_x = 2880 - 1560 = 1320, max_y = 60 + 1680 - 112 = 1628
        assert_eq!(clamped, Some((1320, 1628)));
    }

    #[test]
    fn resolve_panel_position_falls_back_when_monitor_disconnected() {
        let primary = test_monitor(0, 0, 1920, 1080, 24, 1056, 1.0);
        let pos = super::resolve_panel_position(
            Some(crate::settings::PanelPlace { x: 4000, y: 200 }),
            &[primary],
            Some(&primary),
            780.0,
            56.0,
        );
        assert_eq!(pos, Some((570, 235)));
    }

    #[test]
    fn resolve_tray_popover_position_opens_upward_on_bottom_taskbar() {
        // Windows bottom taskbar: tray icon near bottom-right (1800, 1045, 24x24) on 1920x1080 screen
        let (x, y) = super::resolve_tray_popover_position(1800.0, 1045.0, 24.0, 24.0, 304.0, 376.0, 1.0, Some((0.0, 0.0, 1920.0, 1080.0)));
        assert_eq!(x, 1608.0); // clamped to 1920 - 304 - 8
        assert_eq!(y, 663.0); // 1045 - 376 - 6 (opens upward above taskbar)

        // macOS top menu bar: tray icon near top-right (1200, 4, 24x24) on 1440x900 screen
        let (x2, y2) = super::resolve_tray_popover_position(1200.0, 4.0, 24.0, 24.0, 304.0, 376.0, 1.0, Some((0.0, 0.0, 1440.0, 900.0)));
        assert_eq!(x2, 1060.0); // centered horizontally under icon
        assert_eq!(y2, 34.0); // 4 + 24 + 6 (opens downward below menu bar)
    }
}
