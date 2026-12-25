//! What the shell is told at launch. The folders and the hotkey come from the command line until onboarding and the
//! settings window exist.

use std::path::PathBuf;

/// The panel's hotkey unless told otherwise: ⇧⌘Space on a Mac (the Mac app's), Ctrl+Shift+Space elsewhere.
pub const DEFAULT_HOTKEY: &str = "CommandOrControl+Shift+Space";

pub struct Options {
    /// Findex's helper, `findex-engine` (default: beside this program, where the installers put it).
    pub helper: PathBuf,
    /// The index folder. None: the helper's own default (%LOCALAPPDATA%\Findex\index on Windows,
    /// ~/.local/share/findex-engine/index on Linux).
    pub index: Option<PathBuf>,
    /// Where the model files are (FINDEX_MODELS for the helpers); None: the helper looks where it always does.
    pub models: Option<PathBuf>,
    /// Where the DiskIndex executable lives (`--disk-index` flag, else resolved automatically).
    pub disk_index: Option<PathBuf>,
    /// The folders to search and keep indexed, instead of the settings' (dev runs; setup is then skipped).
    pub roots: Vec<PathBuf>,
    /// Code search's folders, instead of the settings' (dev runs).
    pub code_roots: Vec<PathBuf>,
    /// The hotkey, instead of the settings'.
    pub hotkey: Option<String>,
    /// The settings file, instead of the one in the app's config folder (a fresh first launch in tests).
    pub settings: Option<PathBuf>,
    /// The folders setup offers, instead of the usual ones (Documents, Pictures…): dev runs never offer real folders.
    pub offered: Option<Vec<PathBuf>>,
    /// The folders with code that Settings offers, instead of the ones found in the home folder (dev runs offer none
    /// without it).
    pub offered_code: Option<Vec<PathBuf>>,
    /// Debug runs: setup clicks through by itself (all offered folders, the default hotkey).
    pub debug_setup: bool,
    /// Debug runs: the panel types this query in when it loads and reports what it showed (`debug_report`), hidden
    /// unless `debug_show`: a panel on screen takes the keyboard.
    pub debug_query: Option<String>,
    /// Debug runs: quit once the report is in.
    pub debug_quit: bool,
    /// Debug runs: write the JSON report to this file as well as stdout (Windows GUI release builds detach stdout).
    pub debug_report_file: Option<PathBuf>,
    /// Debug runs: show the panel at launch and keep it up when it loses focus.
    pub debug_show: bool,
    /// Debug runs: the window opens (hidden unless `debug_show`) with this query typed in ("" for its home) and reports
    /// what it showed.
    pub debug_window: Option<String>,
    /// Debug runs with `debug_window`: the window then opens Settings as its button does, and Settings reports instead.
    pub debug_settings: bool,
    /// Debug runs with `debug_window`: after its report the window copies its selected result, as Ctrl+C does.
    pub debug_copy: bool,
    /// A desktop shortcut's command (hotkey.rs): show or hide the panel of the Findex already running, or start Findex
    /// with the panel up.
    pub toggle: bool,
    /// Started at login (the autostart entry says so): Findex waits in the tray. Opened by hand, it shows its window.
    pub at_login: bool,
    /// Debug runs: check for updates at once (in a dev run too), once.
    pub debug_update_check: bool,
    /// Debug runs with `debug_update_check`: install the update found without asking.
    pub debug_update_install: bool,
}

impl Options {
    pub fn from_args() -> Result<Options, String> {
        let mut options = Options {
            helper: default_helper(),
            index: None,
            models: None,
            disk_index: None,
            roots: Vec::new(),
            code_roots: Vec::new(),
            hotkey: None,
            settings: None,
            offered: None,
            offered_code: None,
            debug_setup: false,
            debug_query: None,
            debug_quit: false,
            debug_report_file: None,
            debug_show: false,
            debug_window: None,
            debug_settings: false,
            debug_copy: false,
            toggle: false,
            at_login: false,
            debug_update_check: false,
            debug_update_install: false,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().ok_or_else(|| format!("{arg} needs a value"));
            match arg.as_str() {
                "--helper" => options.helper = value()?.into(),
                "--index" => options.index = Some(value()?.into()),
                "--models" => options.models = Some(value()?.into()),
                "--disk-index" => options.disk_index = Some(value()?.into()),
                // Separated as PATH is: ":" here, ";" on Windows.
                "--roots" => options.roots = std::env::split_paths(&value()?).collect(),
                "--code-roots" => options.code_roots = std::env::split_paths(&value()?).collect(),
                "--hotkey" => options.hotkey = Some(value()?),
                "--settings" => options.settings = Some(value()?.into()),
                "--offer" => options.offered = Some(std::env::split_paths(&value()?).collect()),
                "--offer-code" => options.offered_code = Some(std::env::split_paths(&value()?).collect()),
                "--debug-setup" => options.debug_setup = true,
                "--debug-query" => options.debug_query = Some(value()?),
                "--debug-quit" => options.debug_quit = true,
                "--debug-report-file" => options.debug_report_file = Some(value()?.into()),
                "--debug-show" => options.debug_show = true,
                "--debug-window" => options.debug_window = Some(value()?),
                "--debug-settings" => options.debug_settings = true,
                "--debug-copy" => options.debug_copy = true,
                "--toggle" => options.toggle = true,
                "--at-login" => options.at_login = true,
                "--debug-update-check" => options.debug_update_check = true,
                "--debug-update-install" => options.debug_update_install = true,
                _ => return Err(format!("unknown argument {arg}")),
            }
        }
        Ok(options)
    }
}

fn default_data_root() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|home| PathBuf::from(home).join("Library/Application Support/Findex"));
    }
    #[cfg(windows)]
    {
        return std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(|local| PathBuf::from(local).join("Findex"));
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let data = std::env::var_os("XDG_DATA_HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")));
        data.map(|data| data.join("findex"))
    }
}

impl Options {
    /// The index folder the helpers use: the one given, else the helper's default (which the watcher must pass over).
    pub fn index_folder(&self) -> Option<PathBuf> {
        if self.index.is_some() {
            return self.index.clone();
        }
        #[cfg(target_os = "macos")]
        {
            return default_data_root().map(|root| root.join("index.noindex"));
        }
        #[cfg(not(target_os = "macos"))]
        {
            return default_data_root().map(|root| root.join("index"));
        }
    }

    pub fn models_folder(&self) -> Option<PathBuf> {
        if self.models.is_some() {
            return self.models.clone();
        }
        default_data_root().map(|root| root.join("Models"))
    }
}

/// The helper in `Contents/Helpers` (macOS), `helper` beside this program (Windows),
/// `../lib/core/helper` (Linux), or local Swift `.build/` dev binaries.
fn default_helper() -> PathBuf {
    let name = if cfg!(windows) { "findex-engine.exe" } else { "findex-engine" };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(folder) = exe.parent() {
            candidates.push(folder.join("../Helpers").join(name));
            candidates.push(folder.join("helper").join(name));
            candidates.push(folder.join("../lib/Findex/helper").join(name));
            candidates.push(folder.join("../lib/core/helper").join(name));
            candidates.push(folder.join(name));
        }
    }
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest_dir.join("../../.build/release").join(name));
    candidates.push(manifest_dir.join("../../.build/debug").join(name));
    candidates
        .into_iter()
        .find(|helper| helper.is_file())
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
                .unwrap_or_else(|| PathBuf::from(name))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_and_default_paths_resolve_without_panic() {
        let opts = Options {
            helper: PathBuf::from("findex-engine"),
            index: None,
            models: None,
            disk_index: None,
            roots: vec![],
            code_roots: vec![],
            hotkey: None,
            settings: None,
            offered: None,
            offered_code: None,
            debug_setup: false,
            debug_query: None,
            debug_quit: false,
            debug_report_file: None,
            debug_show: false,
            debug_window: None,
            debug_settings: false,
            debug_copy: false,
            toggle: false,
            at_login: false,
            debug_update_check: false,
            debug_update_install: false,
        };
        #[cfg(target_os = "macos")]
        {
            assert!(opts.index_folder().unwrap().ends_with("Library/Application Support/Findex/index.noindex"));
            assert!(opts.models_folder().unwrap().ends_with("Library/Application Support/Findex/Models"));
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = opts.index_folder();
            let _ = opts.models_folder();
        }
    }
}
