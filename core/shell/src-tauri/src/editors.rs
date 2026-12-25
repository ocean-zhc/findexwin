//! The editors a code result opens in, at its line (the Mac app's CodeEditors.swift): each found by its command-line
//! program, on PATH or where its installer puts it, and told the line the way it takes it. Visual Studio Code's own
//! `vscode://file/…` links would need no program, but they ask for a confirmation each time.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// How an editor is told the line.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Form {
    /// `-g path:line`: Visual Studio Code and the editors built on it.
    Goto,
    /// `path:line`: Zed, Sublime Text.
    Suffix,
    /// `-nLINE path`: Notepad++.
    DashN,
    /// `+LINE path`: gedit.
    Plus,
    /// `--line LINE path`: JetBrains' IDEs.
    LineFlag,
}

pub struct Editor {
    pub id: &'static str,
    pub name: &'static str,
    /// Its program's names, looked for on PATH (and in Flatpak's and Snap's folders on Linux).
    programs: &'static [&'static str],
    /// Where its installers put the program on Windows when it may not be on PATH.
    windows: &'static [&'static str],
    /// Standard macOS `/Applications` CLI paths inside `.app` bundles.
    macos_apps: &'static [&'static str],
    form: Form,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWithApp {
    pub name: String,
    pub path: String,
    pub bundle_id: Option<String>,
    pub is_default: bool,
}

pub const EDITORS: &[Editor] = &[
    Editor { id: "vscode", name: "Visual Studio Code", programs: &["code", "com.visualstudio.code"],
             windows: &["Programs/Microsoft VS Code/bin/code.cmd", "Microsoft VS Code/bin/code.cmd"],
             macos_apps: &["/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code"], form: Form::Goto },
    Editor { id: "cursor", name: "Cursor", programs: &["cursor"],
             windows: &["Programs/cursor/resources/app/bin/cursor.cmd"],
             macos_apps: &["/Applications/Cursor.app/Contents/Resources/app/bin/cursor"], form: Form::Goto },
    Editor { id: "windsurf", name: "Windsurf", programs: &["windsurf"],
             windows: &["Programs/Windsurf/bin/windsurf.cmd"],
             macos_apps: &["/Applications/Windsurf.app/Contents/Resources/app/bin/windsurf"], form: Form::Goto },
    Editor { id: "vscodium", name: "VSCodium", programs: &["codium", "com.vscodium.codium"],
             windows: &["Programs/VSCodium/bin/codium.cmd", "VSCodium/bin/codium.cmd"],
             macos_apps: &["/Applications/VSCodium.app/Contents/Resources/app/bin/codium"], form: Form::Goto },
    Editor { id: "zed", name: "Zed", programs: &["zed", "zeditor", "dev.zed.Zed"],
             windows: &["Programs/Zed/bin/zed.exe"],
             macos_apps: &["/Applications/Zed.app/Contents/MacOS/cli", "/Applications/Zed Preview.app/Contents/MacOS/cli"], form: Form::Suffix },
    Editor { id: "sublime", name: "Sublime Text", programs: &["subl", "com.sublimetext.three"],
             windows: &["Sublime Text/subl.exe", "Sublime Text 3/subl.exe"],
             macos_apps: &["/Applications/Sublime Text.app/Contents/SharedSupport/bin/subl"], form: Form::Suffix },
    Editor { id: "xcode", name: "Xcode", programs: &[], windows: &[],
             macos_apps: &["/Applications/Xcode.app/Contents/Developer/usr/bin/xed"], form: Form::LineFlag },
    Editor { id: "notepad++", name: "Notepad++", programs: &["notepad++"], windows: &["Notepad++/notepad++.exe"], macos_apps: &[],
             form: Form::DashN },
    Editor { id: "gedit", name: "gedit", programs: &["gedit", "org.gnome.gedit"], windows: &[], macos_apps: &[], form: Form::Plus },
    Editor { id: "idea", name: "IntelliJ IDEA", programs: &["idea", "idea64"], windows: &[],
             macos_apps: &["/Applications/IntelliJ IDEA.app/Contents/MacOS/idea"], form: Form::LineFlag },
    Editor { id: "pycharm", name: "PyCharm", programs: &["pycharm", "pycharm64"], windows: &[],
             macos_apps: &["/Applications/PyCharm.app/Contents/MacOS/pycharm"], form: Form::LineFlag },
    Editor { id: "webstorm", name: "WebStorm", programs: &["webstorm", "webstorm64"], windows: &[],
             macos_apps: &["/Applications/WebStorm.app/Contents/MacOS/webstorm"], form: Form::LineFlag },
    Editor { id: "goland", name: "GoLand", programs: &["goland", "goland64"], windows: &[],
             macos_apps: &["/Applications/GoLand.app/Contents/MacOS/goland"], form: Form::LineFlag },
    Editor { id: "clion", name: "CLion", programs: &["clion", "clion64"], windows: &[],
             macos_apps: &["/Applications/CLion.app/Contents/MacOS/clion"], form: Form::LineFlag },
    Editor { id: "rustrover", name: "RustRover", programs: &["rustrover", "rustrover64"], windows: &[],
             macos_apps: &["/Applications/RustRover.app/Contents/MacOS/rustrover"], form: Form::LineFlag },
    Editor { id: "rider", name: "Rider", programs: &["rider", "rider64"], windows: &[],
             macos_apps: &["/Applications/Rider.app/Contents/MacOS/rider"], form: Form::LineFlag },
];

impl Editor {
    /// Its program, when it's installed: in `folders` (`program_folders()`), macOS `/Applications`, or Windows installers.
    fn program(&self, folders: &[PathBuf]) -> Option<PathBuf> {
        self.program_in(folders, true)
    }

    fn program_in(&self, folders: &[PathBuf], check_system_apps: bool) -> Option<PathBuf> {
        if let Some(found) = self.programs.iter().find_map(|name| find(name, folders)) {
            return Some(found);
        }
        if !check_system_apps {
            return None;
        }
        if cfg!(target_os = "macos") {
            let home_apps = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"));
            for candidate in self.macos_apps {
                let p = PathBuf::from(candidate);
                if runnable(&p) {
                    return Some(p);
                }
                if let (Some(ha), Some(rest)) = (&home_apps, candidate.strip_prefix("/Applications/")) {
                    let user_p = ha.join(rest);
                    if runnable(&user_p) {
                        return Some(user_p);
                    }
                }
            }
        }
        if cfg!(windows) {
            let bases: Vec<PathBuf> = ["LOCALAPPDATA", "ProgramFiles", "ProgramFiles(x86)"]
                .iter()
                .filter_map(|variable| std::env::var_os(variable).map(PathBuf::from))
                .collect();
            return self.windows.iter().flat_map(|below| bases.iter().map(move |base| base.join(below))).find(|path| path.is_file());
        }
        None
    }

    /// What its program is given to open `path` at `line` (from 1).
    fn arguments(&self, path: &str, line: u32) -> Vec<String> {
        match self.form {
            Form::Goto => vec!["-g".into(), format!("{path}:{line}")],
            Form::Suffix => vec![format!("{path}:{line}")],
            Form::DashN => vec![format!("-n{line}"), path.into()],
            Form::Plus => vec![format!("+{line}"), path.into()],
            Form::LineFlag => vec!["--line".into(), line.to_string(), path.into()],
        }
    }

    /// Opens `path` at `line` with `program` (this editor's), without waiting for it.
    pub fn open(&self, program: &Path, path: &str, line: u32) -> std::io::Result<()> {
        crate::launch::start(program, &self.arguments(path, line))
    }
}

/// The editors installed, in the list's order.
pub fn installed() -> Vec<(&'static Editor, PathBuf)> {
    EDITORS.iter().filter_map(|editor| editor.program(&program_folders()).map(|program| (editor, program))).collect()
}

#[cfg(test)]
fn installed_in(folders: &[PathBuf]) -> Vec<(&'static Editor, PathBuf)> {
    EDITORS.iter().filter_map(|editor| editor.program_in(folders, false).map(|program| (editor, program))).collect()
}

/// The editor code opens in: the one chosen (`choice`: an id) if it's installed, else the first installed; none for
/// "default" (the file's default app) or when none is.
pub fn chosen(choice: &str) -> Option<(&'static Editor, PathBuf)> {
    if choice == "default" {
        return None;
    }
    let normalized = canonical_editor_id(choice);
    let mut found = installed();
    let at = found.iter().position(|(editor, _)| editor.id == normalized).unwrap_or(0);
    (!found.is_empty()).then(|| found.swap_remove(at))
}

fn canonical_editor_id(choice: &str) -> &str {
    match choice {
        "com.microsoft.VSCode" | "com.microsoft.VSCodeInsiders" => "vscode",
        "com.todesktop.230313mzl4w4u92" => "cursor",
        "com.exafunction.windsurf" => "windsurf",
        "com.vscodium" => "vscodium",
        "dev.zed.Zed" | "dev.zed.Zed-Preview" => "zed",
        "com.sublimetext.4" | "com.sublimetext.3" => "sublime",
        "com.apple.dt.Xcode" => "xcode",
        "com.jetbrains.intellij" | "com.jetbrains.intellij.ce" => "idea",
        "com.jetbrains.pycharm" | "com.jetbrains.pycharm.ce" => "pycharm",
        "com.jetbrains.WebStorm" => "webstorm",
        "com.jetbrains.goland" => "goland",
        "com.jetbrains.CLion" => "clion",
        "com.jetbrains.rustrover" => "rustrover",
        other => other,
    }
}

#[cfg(test)]
fn chosen_in(choice: &str, folders: &[PathBuf]) -> Option<(&'static Editor, PathBuf)> {
    if choice == "default" {
        return None;
    }
    let normalized = canonical_editor_id(choice);
    let mut found = installed_in(folders);
    let at = found.iter().position(|(editor, _)| editor.id == normalized).unwrap_or(0);
    (!found.is_empty()).then(|| found.swap_remove(at))
}

#[cfg(any(target_os = "macos", test))]
const EDITOR_BUNDLE_IDS: &[&str] = &[
    "com.apple.TextEdit",
    "dev.zed.Zed",
    "dev.zed.Zed-Preview",
    "com.todesktop.230313mzl4w4u92",
    "com.microsoft.VSCode",
    "com.microsoft.VSCodeInsiders",
    "com.exafunction.windsurf",
    "com.vscodium",
    "com.sublimetext.4",
    "com.sublimetext.3",
    "com.jetbrains.intellij",
    "com.jetbrains.intellij.ce",
    "com.jetbrains.pycharm",
    "com.jetbrains.pycharm.ce",
    "com.jetbrains.WebStorm",
    "com.jetbrains.CLion",
    "com.jetbrains.goland",
    "com.jetbrains.rustrover",
    "com.jetbrains.PhpStorm",
    "com.jetbrains.rubymine",
    "com.google.android.studio",
    "com.apple.dt.Xcode",
    "com.barebones.bbedit",
    "com.macromates.TextMate",
];

#[derive(Clone, Debug)]
struct AppMeta {
    canonical_path: String,
    bundle_id: Option<String>,
    name: String,
    version: Option<String>,
}

const TEXT_OR_CONFIG_EXTS: &[&str] = &[
    "txt", "md", "markdown", "rst", "adoc", "tex", "typ", "rs", "ts", "tsx", "js", "jsx", "mjs", "cjs", "json",
    "jsonc", "yaml", "yml", "toml", "xml", "plist", "html", "htm", "css", "scss", "sass", "less", "svg", "py", "pyi",
    "swift", "go", "c", "cc", "cpp", "cxx", "h", "hh", "hpp", "m", "mm", "java", "kt", "kts", "scala", "rb", "php",
    "sh", "bash", "zsh", "fish", "ps1", "bat", "cmd", "sql", "graphql", "gql", "proto", "ini", "conf", "cfg", "env",
    "properties", "log", "csv", "tsv", "lock", "vue", "svelte", "astro", "gradle", "cmake", "nix", "lua", "zig",
    "dart", "ex", "exs", "erl", "hs", "ml", "mli", "r", "jl", "clj", "cljs", "el", "vim", "diff", "patch",
];

/// Returns true when supplemental text/code editors should be offered alongside Launch Services handlers.
#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub(crate) fn is_text_or_config_like(path: &Path) -> bool {
    if path.is_dir() {
        return false;
    }
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return true;
    };
    let lower = ext.to_ascii_lowercase();
    TEXT_OR_CONFIG_EXTS.contains(&lower.as_str())
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
fn arrange_open_with_apps(
    default_app: Option<AppMeta>,
    candidates: Vec<AppMeta>,
    supplemental: Vec<AppMeta>,
    excluded_bundle_id: Option<&str>,
    excluded_path: Option<&str>,
) -> Vec<OpenWithApp> {
    use std::collections::{HashMap, HashSet};

    struct Entry {
        meta: AppMeta,
        is_default: bool,
    }

    let mut seen_paths = HashSet::new();
    let mut seen_bundles = HashSet::new();
    let mut default_entry: Option<Entry> = None;
    let mut others: Vec<Entry> = Vec::new();

    let mut accept = |meta: AppMeta, is_default: bool| {
        if excluded_path.is_some_and(|ex| meta.canonical_path == ex) {
            return;
        }
        if let Some(ex_id) = excluded_bundle_id.filter(|id| !id.is_empty()) {
            if meta.bundle_id.as_deref() == Some(ex_id) {
                return;
            }
        }
        if !seen_paths.insert(meta.canonical_path.clone()) {
            return;
        }
        if let Some(bundle_id) = meta.bundle_id.as_deref().filter(|id| !id.is_empty()) {
            let key = format!("{}|{}", bundle_id, meta.version.as_deref().unwrap_or(""));
            if !seen_bundles.insert(key) {
                return;
            }
        }
        let entry = Entry { meta, is_default };
        if is_default && default_entry.is_none() {
            default_entry = Some(entry);
        } else {
            others.push(entry);
        }
    };

    if let Some(def) = default_app {
        accept(def, true);
    }
    for app in candidates {
        accept(app, false);
    }
    for app in supplemental {
        accept(app, false);
    }

    others.sort_by(|a, b| {
        (
            a.meta.name.to_lowercase(),
            &a.meta.name,
            a.meta.version.as_deref().unwrap_or("").to_lowercase(),
            &a.meta.canonical_path,
        )
            .cmp(&(
                b.meta.name.to_lowercase(),
                &b.meta.name,
                b.meta.version.as_deref().unwrap_or("").to_lowercase(),
                &b.meta.canonical_path,
            ))
    });

    let all: Vec<Entry> = default_entry.into_iter().chain(others).collect();
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for entry in &all {
        *name_counts.entry(entry.meta.name.clone()).or_insert(0) += 1;
    }

    all.into_iter()
        .map(|entry| {
            let disambiguated = name_counts.get(entry.meta.name.as_str()).copied().unwrap_or(0) > 1;
            let name = match (disambiguated, entry.meta.version.as_deref()) {
                (true, Some(ver)) if !ver.is_empty() => format!("{} ({ver})", entry.meta.name),
                _ => entry.meta.name,
            };
            OpenWithApp {
                name,
                path: entry.meta.canonical_path,
                bundle_id: entry.meta.bundle_id,
                is_default: entry.is_default,
            }
        })
        .collect()
}

#[cfg(target_os = "macos")]
fn resolve_canonical_url(url: &objc2_foundation::NSURL) -> Option<objc2::rc::Retained<objc2_foundation::NSURL>> {
    url.URLByResolvingSymlinksInPath()
        .and_then(|resolved| resolved.URLByStandardizingPath().or(Some(resolved)))
        .or_else(|| url.URLByStandardizingPath())
}

#[cfg(target_os = "macos")]
fn app_meta_from_url(
    url: &objc2_foundation::NSURL,
    fm: &objc2_foundation::NSFileManager,
) -> Option<AppMeta> {
    use objc2_foundation::{NSBundle, NSString};

    let canonical_holder = resolve_canonical_url(url);
    let canonical_url = canonical_holder.as_deref().unwrap_or(url);
    let canonical_path = canonical_url.path()?.to_string();
    let ns_path = NSString::from_str(&canonical_path);
    let raw_name = fm.displayNameAtPath(&ns_path).to_string();
    let name = if raw_name.len() > 4 && raw_name.to_ascii_lowercase().ends_with(".app") {
        raw_name[..raw_name.len() - 4].to_string()
    } else if !raw_name.is_empty() {
        raw_name
    } else {
        Path::new(&canonical_path)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| canonical_path.clone())
    };
    let bundle = NSBundle::bundleWithURL(canonical_url);
    let bundle_id = bundle.as_ref().and_then(|b| b.bundleIdentifier()).map(|s| s.to_string());
    let version_key = NSString::from_str("CFBundleShortVersionString");
    let version = bundle
        .as_ref()
        .and_then(|b| b.objectForInfoDictionaryKey(&version_key))
        .and_then(|obj| obj.downcast_ref::<NSString>().map(|s| s.to_string()));
    Some(AppMeta { canonical_path, bundle_id, name, version })
}

/// Discovers candidate applications for "Open With" (Launch Services on macOS,
/// detected code editors on Windows).
pub fn open_with_apps(path: &str) -> Vec<OpenWithApp> {
    #[cfg(windows)]
    {
        let _ = path;
        return installed()
            .into_iter()
            .map(|(editor, program)| OpenWithApp {
                name: editor.name.to_string(),
                path: program.display().to_string(),
                bundle_id: Some(editor.id.to_string()),
                is_default: false,
            })
            .collect();
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = path;
        Vec::new()
    }
    #[cfg(target_os = "macos")]
    {
        use objc2::rc::autoreleasepool;
        use objc2_app_kit::NSWorkspace;
        use objc2_foundation::{NSBundle, NSFileManager, NSString, NSURL};

        autoreleasepool(|_| {
            let workspace = NSWorkspace::sharedWorkspace();
            let fm = NSFileManager::defaultManager();
            let file_url = NSURL::fileURLWithPath(&NSString::from_str(path));
            let default_meta = workspace
                .URLForApplicationToOpenURL(&file_url)
                .and_then(|u| app_meta_from_url(&u, &fm));
            let candidates: Vec<AppMeta> = workspace
                .URLsForApplicationsToOpenURL(&file_url)
                .to_vec()
                .into_iter()
                .filter_map(|u| app_meta_from_url(&u, &fm))
                .collect();

            let p = Path::new(path);
            let supplemental: Vec<AppMeta> = if p.is_dir() {
                EDITOR_BUNDLE_IDS
                    .iter()
                    .copied()
                    .filter(|id| *id != "com.apple.TextEdit")
                    .filter_map(|id| workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(id)))
                    .filter_map(|u| app_meta_from_url(&u, &fm))
                    .collect()
            } else if is_text_or_config_like(p) {
                EDITOR_BUNDLE_IDS
                    .iter()
                    .copied()
                    .filter_map(|id| workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(id)))
                    .filter_map(|u| app_meta_from_url(&u, &fm))
                    .collect()
            } else {
                Vec::new()
            };

            let main_bundle = NSBundle::mainBundle();
            let excluded_bundle_id = main_bundle.bundleIdentifier().map(|s| s.to_string());
            let main_url = main_bundle.bundleURL();
            let excluded_path = resolve_canonical_url(&main_url)
                .unwrap_or(main_url)
                .path()
                .map(|s| s.to_string());

            arrange_open_with_apps(
                default_meta,
                candidates,
                supplemental,
                excluded_bundle_id.as_deref(),
                excluded_path.as_deref(),
            )
        })
    }
}

pub fn open_with_app(path: &str, app_path: &str) -> Result<(), String> {
    if path.contains('\0') || app_path.contains('\0') {
        return Err("Invalid path containing NUL byte".into());
    }
    #[cfg(target_os = "macos")]
    {
        if !Path::new(app_path).exists() {
            return Err("Selected application does not exist".into());
        }
        crate::launch::start(
            Path::new("/usr/bin/open"),
            &["-a".into(), app_path.to_string(), "--".into(), path.to_string()],
        )
        .map_err(|e| e.to_string())
    }
    #[cfg(windows)]
    {
        if !Path::new(app_path).exists() {
            return Err("Selected application does not exist".into());
        }
        return crate::launch::start(Path::new(app_path), &[path.to_string()]).map_err(|e| e.to_string());
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let _ = (path, app_path);
        Err("Open With app selection is unsupported on this platform".into())
    }
}

/// Where programs are: PATH, and on Linux the folders a desktop session's PATH may lack (~/.local/bin, Snap's,
/// Flatpak's).
pub fn program_folders() -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default();
    if cfg!(target_os = "linux") {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            folders.push(home.join(".local/bin"));
            folders.push(home.join(".local/share/flatpak/exports/bin"));
        }
        folders.push("/snap/bin".into());
        folders.push("/var/lib/flatpak/exports/bin".into());
    }
    folders
}

/// `name` as a program in one of `folders` (with Windows' .exe, .cmd and .bat).
pub fn find(name: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd", "bat"].iter().map(|extension| format!("{name}.{extension}")).collect()
    } else {
        vec![name.to_string()]
    };
    folders.iter().flat_map(|folder| names.iter().map(move |name| folder.join(name))).find(|path| runnable(path))
}

#[cfg(unix)]
fn runnable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn runnable(path: &Path) -> bool {
    path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(id: &str) -> &'static Editor {
        EDITORS.iter().find(|editor| editor.id == id).unwrap()
    }

    #[test]
    fn each_editor_is_told_the_line_its_way() {
        let path = "/home/me/code/my app/main.rs";
        assert_eq!(editor("vscode").arguments(path, 12), ["-g", "/home/me/code/my app/main.rs:12"]);
        assert_eq!(editor("zed").arguments(path, 12), ["/home/me/code/my app/main.rs:12"]);
        assert_eq!(editor("sublime").arguments(path, 1), ["/home/me/code/my app/main.rs:1"]);
        assert_eq!(editor("notepad++").arguments(path, 7), ["-n7", path]);
        assert_eq!(editor("gedit").arguments(path, 7), ["+7", path]);
        assert_eq!(editor("pycharm").arguments(path, 7), ["--line", "7", path]);
    }

    #[test]
    fn ids_are_unique() {
        let mut ids: Vec<&str> = EDITORS.iter().map(|editor| editor.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), EDITORS.len());
    }

    #[cfg(unix)]
    #[test]
    fn found_on_path_and_chosen() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("findex-editors-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["subl", "codium"] {
            let program = folder.join(name);
            std::fs::write(&program, "#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        std::fs::write(folder.join("zed"), "not runnable").unwrap();
        let folders = [folder.clone()];
        assert_eq!(editor("sublime").program_in(&folders, false), Some(folder.join("subl")));
        assert_eq!(editor("zed").program_in(&folders, false), None);
        // The first installed in the list's order, unless another installed one is chosen.
        assert_eq!(chosen_in("", &folders).map(|(editor, _)| editor.id), Some("vscodium"));
        assert_eq!(chosen_in("sublime", &folders).map(|(editor, _)| editor.id), Some("sublime"));
        assert_eq!(chosen_in("zed", &folders).map(|(editor, _)| editor.id), Some("vscodium"));
        assert!(chosen_in("default", &folders).is_none());
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Visual Studio Code's command line on Windows is a .cmd: it runs without a console window, and a path with
    /// spaces reaches it whole.
    #[cfg(windows)]
    #[test]
    fn runs_a_cmd_editor() {
        let folder = std::env::temp_dir().join(format!("findex editors {}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let program = folder.join("code.cmd");
        let said = folder.join("said.txt");
        std::fs::write(&program, format!("@echo off\r\necho %* > \"{}\"\r\n", said.display())).unwrap();
        let file = folder.join("my app").join("main.rs").display().to_string();
        editor("vscode").open(&program, &file, 12).unwrap();
        let mut text = String::new();
        for _ in 0..50 {
            text = std::fs::read_to_string(&said).unwrap_or_default();
            if text.ends_with('\n') {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert_eq!(text.trim(), format!("-g \"{file}:12\""));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn is_text_or_config_like_distinguishes_text_from_media() {
        for text_path in ["src/main.rs", "config.json", "README.md", "Makefile", ".gitignore"] {
            assert!(is_text_or_config_like(Path::new(text_path)), "{text_path} should be text-like");
        }
        for media_path in ["photo.png", "report.pdf", "clip.mp4", "archive.zip"] {
            assert!(!is_text_or_config_like(Path::new(media_path)), "{media_path} should not be text-like");
        }
    }

    #[test]
    fn arrange_open_with_apps_sorts_dedups_disambiguates_and_excludes_self() {
        let meta = |path: &str, id: Option<&str>, name: &str, ver: Option<&str>| AppMeta {
            canonical_path: path.to_string(),
            bundle_id: id.map(str::to_string),
            name: name.to_string(),
            version: ver.map(str::to_string),
        };
        let apps = arrange_open_with_apps(
            Some(meta("/System/Applications/Preview.app", Some("com.apple.Preview"), "Preview", Some("11.0"))),
            vec![
                meta("/Applications/Zed.app", Some("dev.zed.Zed"), "Zed", Some("0.170")),
                meta("/System/Applications/Preview.app", Some("com.apple.Preview"), "Preview", Some("11.0")),
                meta("/Applications/Xcode.app", Some("com.apple.dt.Xcode"), "Xcode", Some("16.2")),
                meta("/Applications/Xcode-15.app", Some("com.apple.dt.Xcode"), "Xcode", Some("15.4")),
                meta("/Applications/Findex.app", Some("com.findex.shell"), "Findex", Some("0.7.0")),
            ],
            vec![meta("/Applications/Alpha.app", Some("com.example.Alpha"), "Alpha", Some("1.0"))],
            Some("com.findex.shell"),
            Some("/Applications/Findex.app"),
        );
        assert_eq!(apps.len(), 5);
        assert_eq!(apps[0].name, "Preview");
        assert!(apps[0].is_default);
        let rest_names: Vec<&str> = apps[1..].iter().map(|a| a.name.as_str()).collect();
        assert_eq!(rest_names, ["Alpha", "Xcode (15.4)", "Xcode (16.2)", "Zed"]);
        assert!(apps[1..].iter().all(|a| !a.is_default));
        assert!(apps.iter().all(|a| a.bundle_id.as_deref() != Some("com.findex.shell")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn open_with_apps_uses_launch_services_per_file_type() {
        let dir = std::env::temp_dir().join(format!("findex-openwith-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let png = dir.join("sample.png");
        let txt = dir.join("sample.txt");
        std::fs::write(&png, b"\x89PNG\r\n\x1a\n").unwrap();
        std::fs::write(&txt, b"hello").unwrap();

        let png_apps = open_with_apps(&png.display().to_string());
        let txt_apps = open_with_apps(&txt.display().to_string());
        std::fs::remove_dir_all(&dir).unwrap();

        assert!(!png_apps.is_empty(), "Launch Services should return at least one PNG handler");
        assert!(png_apps[0].is_default, "Default app should be marked first");
        assert!(
            png_apps.iter().any(|a| a.bundle_id.as_deref() == Some("com.apple.Preview")),
            "Preview should appear for a PNG image: {png_apps:?}"
        );
        assert!(
            !png_apps.iter().any(|a| a.bundle_id.as_deref() == Some("com.apple.TextEdit")),
            "TextEdit should not appear for a PNG image: {png_apps:?}"
        );
        assert!(!txt_apps.is_empty(), "Launch Services + supplemental should return TXT handlers");
        assert!(txt_apps[0].is_default, "Default TXT app should be marked first");
        assert!(
            txt_apps.iter().any(|a| a.bundle_id.as_deref() == Some("com.apple.TextEdit")),
            "TextEdit should appear for a TXT file: {txt_apps:?}"
        );
    }
}
