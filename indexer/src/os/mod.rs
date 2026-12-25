//! Cross-platform OS abstraction layer for `findex-index`.
//!
//! Internally, all index structures, queries, overlay maps, and content segments operate on
//! UTF-8 byte paths separated by `/` under a single virtual root `/`:
//! - On Unix: `/Users/alice/docs/report.pdf`
//! - On Windows: `/C:/Users/alice/docs/report.pdf`, `/D:/Projects/app`
//!
//! Every boundary crossing (filesystem I/O, CLI inputs, JSON responses, watchers, git) converts
//! through the helpers in this module so the core index/query/content engine stays identical
//! across macOS, Windows, and Linux.

pub mod ipc;

#[cfg(unix)]
pub mod unix;
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub mod windows_ntfs;

#[cfg(unix)]
use unix as sys;
#[cfg(windows)]
use windows as sys;

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// Thread priority / QoS hints mapped onto platform scheduling APIs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Qos {
    UserInteractive,
    UserInitiated,
    Utility,
}

/// Converts a Windows-style path (including `\\?\`, `\\?\UNC\`, forward or backslashes, or an
/// already-internal `/C:/...` path) into the canonical internal `/C:/...` UTF-8 representation.
/// Pure function so unit tests verify every edge case on macOS/Linux too.
pub fn win_to_internal(raw: &str) -> Vec<u8> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    // Strip Windows extended-length verbatim prefixes.
    let without_verbatim = if let Some(rest) = trimmed.strip_prefix(r"\\?\UNC\").or_else(|| trimmed.strip_prefix(r"\\?\unc\")) {
        format!(r"\\{rest}")
    } else if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
        rest.to_string()
    } else {
        trimmed.to_string()
    };

    let slashed = without_verbatim.replace('\\', "/");

    // Already in internal `/C:/...` or `/c:/...` form.
    let bytes = slashed.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        let mut out = format!("/{}:", (bytes[1] as char).to_ascii_uppercase());
        let rest = &slashed[3..];
        push_collapsed_rest(&mut out, rest);
        return out.into_bytes();
    }

    // Native drive path `C:/...` or `C:`.
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let mut out = format!("/{}:", (bytes[0] as char).to_ascii_uppercase());
        let rest = &slashed[2..];
        push_collapsed_rest(&mut out, rest);
        return out.into_bytes();
    }

    // UNC path `//server/share/...` -> `//server/share/...`.
    if let Some(rest) = slashed.strip_prefix("//") {
        let mut out = String::from("//");
        push_collapsed_rest(&mut out, rest.trim_start_matches('/'));
        while out.len() > 2 && out.ends_with('/') {
            out.pop();
        }
        return out.into_bytes();
    }

    if slashed == "/" {
        return b"/".to_vec();
    }

    let mut out = String::new();
    let mut prev_slash = false;
    for ch in slashed.chars() {
        if ch == '/' {
            if !prev_slash {
                out.push('/');
            }
            prev_slash = true;
        } else {
            out.push(ch);
            prev_slash = false;
        }
    }
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    out.into_bytes()
}

fn push_collapsed_rest(out: &mut String, rest: &str) {
    let mut prev_slash = false;
    for ch in rest.chars() {
        if ch == '/' {
            if !prev_slash {
                out.push('/');
            }
            prev_slash = true;
        } else {
            out.push(ch);
            prev_slash = false;
        }
    }
    // Keep `/C:/` or `/C:` normalized without trailing slash.
    while out.len() > 3 && out.ends_with('/') {
        out.pop();
    }
    if out.len() == 4 && out.ends_with('/') {
        out.pop();
    }
}

/// Converts an internal `/C:/Users/Alice/file.txt` path into native Windows display syntax
/// `C:\Users\Alice\file.txt`. Pure function for cross-platform unit testing.
pub fn internal_to_win(internal: &str) -> String {
    let s = internal.trim();
    if s.is_empty() || s == "/" {
        return s.to_string();
    }
    let bytes = s.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        let drive = (bytes[1] as char).to_ascii_uppercase();
        let rest = s[3..].trim_start_matches('/');
        if rest.is_empty() {
            return format!("{drive}:\\");
        }
        return format!("{drive}:\\{}", rest.replace('/', "\\"));
    }
    if let Some(unc) = s.strip_prefix("//") {
        return format!("\\\\{}", unc.replace('/', "\\"));
    }
    s.replace('/', "\\")
}

/// Converts a Windows native path string into an extended-length `\\?\` path when needed
/// (>240 UTF-16 code units or bytes heuristic) so Win32 APIs never fail on deep trees.
pub fn win_with_long_prefix(native: &str) -> String {
    if native.starts_with(r"\\?\") || native.len() <= 240 {
        return native.to_string();
    }
    if let Some(unc) = native.strip_prefix(r"\\") {
        format!(r"\\?\UNC\{unc}")
    } else if native.as_bytes().len() >= 3
        && native.as_bytes()[0].is_ascii_alphabetic()
        && native.as_bytes()[1] == b':'
        && native.as_bytes()[2] == b'\\'
    {
        format!(r"\\?\{native}")
    } else {
        native.to_string()
    }
}

/// Expands leading `~` using `home` (internal format) and normalizes Windows/Unix separators.
pub fn expand_with_home(raw: &str, home: &str) -> String {
    if raw == "~" {
        return home.to_string();
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        let h = home.trim_end_matches('/');
        return format!("{h}/{rest}");
    }
    raw.to_string()
}

/// Deterministic FNV-1a 64-bit hash used to derive the Windows Named Pipe name from the data dir.
/// Must stay byte-for-byte identical to `core/shell/src-tauri/src/disk_index.rs::pipe_name`.
pub fn pipe_name_for_key(key: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!(r"\\.\pipe\findex-index-{hash:016x}")
}

/// Returns the Named Pipe path for `dir`.
pub fn pipe_name(dir: &Path) -> String {
    let norm = win_to_internal(&dir.to_string_lossy());
    let key = String::from_utf8_lossy(&norm).to_ascii_lowercase();
    pipe_name_for_key(&key)
}

#[inline]
pub fn to_internal_path(path: &Path) -> Vec<u8> {
    sys::to_internal_path(path)
}

#[inline]
pub fn to_internal_str(raw: &str) -> Vec<u8> {
    sys::to_internal_str(raw)
}

#[inline]
pub fn to_os_path(internal: &[u8]) -> PathBuf {
    sys::to_os_path(internal)
}

#[inline]
pub fn to_io_path(internal: &[u8]) -> PathBuf {
    sys::to_io_path(internal)
}

#[inline]
pub fn display_path(internal: &[u8]) -> String {
    sys::display_path(internal)
}

#[inline]
pub fn path_bytes_equal(a: &[u8], b: &[u8]) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

#[inline]
pub fn strip_path_prefix<'a>(path: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    if cfg!(windows) {
        if path.len() >= prefix.len() && path[..prefix.len()].eq_ignore_ascii_case(prefix) {
            Some(&path[prefix.len()..])
        } else {
            None
        }
    } else {
        path.strip_prefix(prefix)
    }
}

#[inline]
pub fn home_dir() -> String {
    sys::home_dir()
}

#[inline]
pub fn default_data_dir(home: &str) -> PathBuf {
    sys::default_data_dir(home)
}

#[inline]
pub fn try_lock(file: &File) -> bool {
    sys::try_lock(file)
}

#[inline]
pub fn no_materialize() {
    sys::no_materialize();
}

#[inline]
pub fn without_materializing<T>(f: impl FnOnce() -> T) -> T {
    sys::without_materializing(f)
}

#[inline]
pub fn set_thread_qos(qos: Qos) {
    sys::set_thread_qos(qos);
}

#[inline]
pub fn release_memory() {
    sys::release_memory();
}

#[inline]
pub fn fast_reader_threads(min_threads: usize, max_threads: usize) -> usize {
    sys::fast_reader_threads(min_threads, max_threads)
}

#[inline]
pub fn atomic_replace(src: &Path, dst: &Path) -> io::Result<()> {
    sys::atomic_replace(src, dst)
}

#[inline]
pub fn open_regular_sized(internal: &[u8]) -> Option<(File, u64)> {
    sys::open_regular_sized(internal)
}

#[inline]
pub fn open_ahead_sized(internal: &[u8]) -> Option<(File, u64)> {
    sys::open_ahead_sized(internal)
}

#[inline]
pub fn lstat_internal(internal: &[u8]) -> Option<crate::live::OEnt> {
    sys::lstat_internal(internal)
}

#[inline]
pub fn is_readable_dir(internal: &[u8]) -> bool {
    sys::is_readable_dir(internal)
}

#[inline]
pub fn has_full_disk_access() -> bool {
    sys::has_full_disk_access()
}

#[inline]
pub fn gated_dirs(home: &str) -> Vec<Vec<u8>> {
    sys::gated_dirs(home)
}

#[inline]
pub fn lazy_prefixes() -> &'static [&'static str] {
    sys::lazy_prefixes()
}

#[inline]
pub fn is_mount(internal: &[u8]) -> bool {
    sys::is_mount(internal)
}

#[inline]
pub fn canonical_internal(raw: &str) -> Vec<u8> {
    sys::canonical_internal(raw)
}

#[inline]
pub fn configure_git_command(cmd: &mut std::process::Command) {
    sys::configure_git_command(cmd);
}

#[inline]
pub fn git_bin() -> Option<PathBuf> {
    sys::git_bin()
}

#[inline]
pub fn kill_on_term(running: &'static std::sync::atomic::AtomicI32) {
    sys::kill_on_term(running);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_windows_paths_bidirectionally() {
        assert_eq!(win_to_internal(r"C:\Users\Alice\doc.txt"), b"/C:/Users/Alice/doc.txt");
        assert_eq!(win_to_internal(r"\\?\C:\foo\bar\"), b"/C:/foo/bar");
        assert_eq!(win_to_internal("c:/a//b/"), b"/C:/a/b");
        assert_eq!(win_to_internal("D:\\"), b"/D:");
        assert_eq!(win_to_internal("/d:/Projects/findex/"), b"/D:/Projects/findex");
        assert_eq!(win_to_internal(r"\\?\UNC\server\share\dir\file.txt"), b"//server/share/dir/file.txt");

        assert_eq!(internal_to_win("/C:/Users/Alice/doc.txt"), r"C:\Users\Alice\doc.txt");
        assert_eq!(internal_to_win("/C:"), r"C:\");
        assert_eq!(internal_to_win("/D:/"), r"D:\");
        assert_eq!(internal_to_win("//server/share/dir/file.txt"), r"\\server\share\dir\file.txt");
        assert_eq!(internal_to_win("/"), "/");
    }

    #[test]
    fn adds_long_path_prefix_only_when_needed() {
        let short = r"C:\Users\Alice\file.txt";
        assert_eq!(win_with_long_prefix(short), short);
        let long = format!(r"C:\{}", "a\\".repeat(130) + "file.txt");
        assert!(win_with_long_prefix(&long).starts_with(r"\\?\C:\"));
        assert_eq!(win_with_long_prefix(r"\\?\C:\already"), r"\\?\C:\already");
        let long_unc = format!(r"\\server\share\{}", "d\\".repeat(130) + "file.txt");
        assert!(win_with_long_prefix(&long_unc).starts_with(r"\\?\UNC\server\share\"));
    }

    #[test]
    fn expands_tilde_with_both_separators() {
        assert_eq!(expand_with_home("~", "/C:/Users/Alice"), "/C:/Users/Alice");
        assert_eq!(expand_with_home(r"~\Documents\a.txt", "/C:/Users/Alice"), r"/C:/Users/Alice/Documents\a.txt");
        assert_eq!(expand_with_home("~/Code", "/Users/alice"), "/Users/alice/Code");
        assert_eq!(expand_with_home("/etc", "/Users/alice"), "/etc");
    }

    #[test]
    fn pipe_name_hash_is_stable_and_case_normalized() {
        const EXPECTED: &str = r"\\.\pipe\findex-index-060933eb9533c1ae";
        assert_eq!(pipe_name(Path::new(r"C:\Users\Alice\AppData\Local\Findex\DiskIndex")), EXPECTED);
        assert_eq!(pipe_name(Path::new(r"\\?\C:\Users\Alice\AppData\Local\Findex\DiskIndex\")), EXPECTED);
        assert_eq!(pipe_name(Path::new("c:/users//alice/appdata/local/findex/diskindex/")), EXPECTED);
        assert_eq!(pipe_name(Path::new("/C:/Users/Alice/AppData/Local/Findex/DiskIndex")), EXPECTED);
    }
}
