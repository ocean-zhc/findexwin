//! What the person chose: the folders Findex searches, what it skips in them, the hotkey, and whether setup is done. A
//! JSON file in the app's config folder (%APPDATA%\com.findex.app on Windows, ~/.config/com.findex.app on
//! Linux). Launch arguments (`--roots`, `--hotkey`) stand in for it in dev runs.

use crate::hours::Hours;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The folders searched and kept indexed.
    pub folders: Vec<String>,
    /// Folders inside them that aren't (`FolderSelection` in the engine).
    pub skipped: Vec<String>,
    /// File extensions left out ("heic", "txt").
    pub skip_types: Vec<String>,
    /// The panel's hotkey (Tauri's accelerator form); empty: the default.
    pub hotkey: String,
    /// Onboarding is done: the shell starts in the tray.
    pub set_up: bool,
    /// The panel sits centered where the desktop places windows itself (Wayland), in a window that fills the screen.
    pub center_panel: bool,
    /// Index only between these times of day (hours.rs); the times are kept while it's off.
    pub index_hours_on: bool,
    pub index_hours: Hours,
    /// Code search: its folders (an index of its own, code.sqlite), the folders skipped inside them, and the editor its
    /// results open in (editors.rs: an editor's id, "" for the first one found, "default" for the file's default app).
    pub code_folders: Vec<String>,
    pub code_skipped: Vec<String>,
    pub code_editor: String,
    /// Code search was turned off and its index is still to be deleted (Windows won't delete a file a helper has open).
    pub delete_code_index: bool,
    /// Where the window was left, for the next time it opens.
    pub window: Option<WindowPlace>,
    /// Where the floating search panel was dragged to (physical coordinates).
    #[serde(default)]
    pub panel: Option<PanelPlace>,
    /// A click on the tray icon (Windows): "panel" shows the search panel, anything else opens the window.
    pub tray_click: String,
    /// The daily check for updates was turned off (Settings → General; it's on by default).
    pub update_checks_off: bool,
    /// The model runs on the processor even where the graphics card measured faster (Settings → General): for a card
    /// whose results come back wrong or empty. The helpers get `FINDEX_DEVICE=cpu`.
    pub processor_only: bool,
    /// When Findex last checked for updates (seconds since 1970).
    pub update_checked: u64,
    /// UI language ("en" on first launch, or "zh-Hans").
    #[serde(default = "default_language")]
    pub language: String,
    /// UI theme ("system", "light", or "dark").
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Visual glass/frost style ("liquid-glass-clear", "liquid-glass", "frosted-clear", or "frosted").
    #[serde(default = "default_appearance")]
    pub appearance: String,
    /// Up to 10 recently opened/searched queries.
    #[serde(default)]
    pub recent_searches: Vec<String>,
    /// Model download source ("auto", "hf-mirror", "huggingface", or "custom").
    #[serde(default = "default_model_source")]
    pub model_source: String,
    /// Custom mirror base URL or directory URL used when `model_source == "custom"`.
    #[serde(default)]
    pub model_mirror_url: String,
}

fn default_language() -> String {
    "en".to_string()
}

fn default_theme() -> String {
    "system".to_string()
}

fn default_appearance() -> String {
    "liquid-glass".to_string()
}

fn default_model_source() -> String {
    "auto".to_string()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            folders: Vec::new(),
            skipped: Vec::new(),
            skip_types: Vec::new(),
            hotkey: String::new(),
            set_up: false,
            center_panel: false,
            index_hours_on: false,
            index_hours: Hours::default(),
            code_folders: Vec::new(),
            code_skipped: Vec::new(),
            code_editor: String::new(),
            delete_code_index: false,
            window: None,
            panel: None,
            tray_click: String::new(),
            update_checks_off: false,
            processor_only: false,
            update_checked: 0,
            language: default_language(),
            theme: default_theme(),
            appearance: default_appearance(),
            recent_searches: Vec::new(),
            model_source: default_model_source(),
            model_mirror_url: String::new(),
        }
    }
}

/// Where the floating search panel was dragged to (physical coordinates).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanelPlace {
    pub x: i32,
    pub y: i32,
}

/// The window's size inside its frame (logical pixels), where it was (physical; Wayland doesn't tell), and whether it
/// filled the screen.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowPlace {
    pub width: f64,
    pub height: f64,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub maximized: bool,
}

impl Settings {
    /// The file's settings, or the defaults when there's none. If the file exists but fails to parse,
    /// backs it up to `.json.corrupt` before returning defaults.
    pub fn load(path: &Path) -> Settings {
        let Ok(data) = std::fs::read(path) else {
            return Settings::default();
        };
        match serde_json::from_slice::<Settings>(&data) {
            Ok(mut loaded) => {
                if loaded.language != "en" && loaded.language != "zh-Hans" {
                    loaded.language = default_language();
                }
                if !matches!(loaded.theme.as_str(), "system" | "light" | "dark") {
                    loaded.theme = default_theme();
                }
                if !matches!(
                    loaded.appearance.as_str(),
                    "liquid-glass-clear" | "liquid-glass" | "frosted-clear" | "frosted"
                ) {
                    loaded.appearance = default_appearance();
                }
                if !matches!(
                    loaded.model_source.as_str(),
                    "auto" | "hf-mirror" | "huggingface" | "custom"
                ) {
                    loaded.model_source = default_model_source();
                }
                loaded.model_mirror_url = loaded.model_mirror_url.trim().to_string();
                loaded
            }
            Err(_) => {
                let backup = path.with_extension("json.corrupt");
                let _ = std::fs::copy(path, backup);
                Settings::default()
            }
        }
    }

    /// Written whole to a temporary file first, so a crash never leaves half of it.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let temporary = path.with_extension("json.new");
        std::fs::write(&temporary, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(temporary, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrupt_settings_are_backed_up_and_default_language_is_en() {
        let dir = std::env::temp_dir().join(format!("findex-settings-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("settings.json");

        let missing = Settings::load(&path);
        assert_eq!(missing.language, "en");
        assert_eq!(missing.theme, "system");
        assert_eq!(missing.appearance, "liquid-glass");
        assert_eq!(missing.model_source, "auto");
        assert_eq!(missing.model_mirror_url, "");
        assert_eq!(missing.panel, None);
        assert!(!path.with_extension("json.corrupt").exists());

        std::fs::write(&path, br#"{"theme":"bogus","appearance":"bogus","modelSource":"bogus"}"#).unwrap();
        let sanitized = Settings::load(&path);
        assert_eq!(sanitized.theme, "system");
        assert_eq!(sanitized.appearance, "liquid-glass");
        assert_eq!(sanitized.model_source, "auto");
        assert_eq!(sanitized.panel, None);

        std::fs::write(&path, br#"{"panel":{"x":320,"y":180}}"#).unwrap();
        let with_panel = Settings::load(&path);
        assert_eq!(with_panel.panel, Some(PanelPlace { x: 320, y: 180 }));

        std::fs::write(&path, b"{not valid json").unwrap();
        let recovered = Settings::load(&path);
        assert_eq!(recovered.language, "en");
        assert!(path.with_extension("json.corrupt").exists());

        let _ = std::fs::remove_dir_all(dir);
    }
}
