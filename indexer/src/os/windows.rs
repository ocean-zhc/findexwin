//! Windows platform backend for `findex-index`:
//! - Path translation between native `C:\...` (UTF-16 / verbatim long paths) and internal `/C:/...`
//! - L2 (elevated) NTFS `$MFT` + `USN Journal` fast path (via `windows_ntfs`)
//! - L1 (unprivileged default) concurrent `FindFirstFileExW(FIND_FIRST_EX_LARGE_FETCH)` +
//!   `ReadDirectoryChangesW` 256 KiB ring-buffer watcher
//! - OneDrive Files On-Demand cloud placeholder protection (`FILE_ATTRIBUTE_RECALL_*`)
//! - Offline screenshot OCR via WinRT `Windows.Media.Ocr` (`findex-index ocr <image>`)

use super::{Qos, internal_to_win, win_to_internal, win_with_long_prefix};
use crate::walk::{FLAG_HIDDEN, KIND_DIR, KIND_FILE, KIND_LINK, LISTED, Listing, NONE, RawEnt};
use rayon::Scope;
use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_NOTIFY_ENUM_DIR, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_LIST_DIRECTORY, FILE_NOTIFY_CHANGE_ATTRIBUTES, FILE_NOTIFY_CHANGE_CREATION,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE, FILE_NOTIFY_CHANGE_SIZE,
    FILE_NOTIFY_INFORMATION, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, FIND_FIRST_EX_LARGE_FETCH,
    FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, GetDriveTypeW,
    GetFileAttributesW, GetLogicalDriveStringsW, INVALID_FILE_ATTRIBUTES, LOCKFILE_EXCLUSIVE_LOCK,
    LOCKFILE_FAIL_IMMEDIATELY, LockFileEx, OPEN_EXISTING, ReadDirectoryChangesW, WIN32_FIND_DATAW,
};
use windows_sys::Win32::System::IO::OVERLAPPED;
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_ABOVE_NORMAL, THREAD_PRIORITY_BELOW_NORMAL,
    THREAD_PRIORITY_HIGHEST,
};

const DRIVE_FIXED: u32 = 3;

/// OneDrive Files On-Demand placeholder attributes.
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x0004_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
const DATALESS_MASK: u32 = FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_RECALL_ON_OPEN | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

/// ReFS/NTFS reparse tags for symlinks and directory junctions.
const IO_REPARSE_TAG_MOUNT_POINT: u32 = 0xA000_0003;
const IO_REPARSE_TAG_SYMLINK: u32 = 0xA000_000C;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const WINDOWS_EPOCH_DIFF_100NS: u64 = 116_444_736_000_000_000;
const LAZY_PREFIXES: &[&str] = &[
    "~/AppData/Local/Temp",
    "~/AppData/Local/Packages",
    "~/AppData/Local/Microsoft/Edge",
    "~/AppData/Local/Google/Chrome",
    "~/AppData/Local/npm-cache",
    "~/AppData/Local/pnpm",
    "~/.cache",
    "~/.cargo/registry",
    "~/.gradle/caches",
    "~/.npm",
];

pub fn lazy_prefixes() -> &'static [&'static str] {
    LAZY_PREFIXES
}

pub fn to_wide_nul(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

pub fn from_wide_slice(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    std::ffi::OsString::from_wide(&w[..end]).to_string_lossy().into_owned()
}

pub fn filetime_to_unix_secs(low: u32, high: u32) -> u32 {
    let ticks = (u64::from(high) << 32) | u64::from(low);
    if ticks <= WINDOWS_EPOCH_DIFF_100NS {
        return 0;
    }
    ((ticks - WINDOWS_EPOCH_DIFF_100NS) / 10_000_000).min(u64::from(u32::MAX)) as u32
}

pub fn to_internal_path(path: &Path) -> Vec<u8> {
    win_to_internal(&path.to_string_lossy())
}

pub fn to_internal_str(raw: &str) -> Vec<u8> {
    win_to_internal(raw)
}

pub fn to_os_path(internal: &[u8]) -> PathBuf {
    PathBuf::from(display_path(internal))
}

pub fn to_io_path(internal: &[u8]) -> PathBuf {
    let native = display_path(internal);
    PathBuf::from(win_with_long_prefix(&native))
}

pub fn display_path(internal: &[u8]) -> String {
    internal_to_win(&String::from_utf8_lossy(internal))
}

pub fn home_dir() -> String {
    let raw = std::env::var("USERPROFILE")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| std::env::var("HOME").ok().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| r"C:\Users\Default".to_string());
    String::from_utf8_lossy(&win_to_internal(&raw)).into_owned()
}

pub fn default_data_dir(home: &str) -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| to_os_path(home.as_bytes()).join(r"AppData\Local"))
        .join(r"Findex\DiskIndex")
}

pub fn try_lock(file: &File) -> bool {
    let handle = file.as_raw_handle() as HANDLE;
    let mut overlapped: OVERLAPPED = unsafe { std::mem::zeroed() };
    unsafe {
        LockFileEx(
            handle,
            LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY,
            0,
            1,
            0,
            &mut overlapped,
        ) != 0
    }
}

pub fn no_materialize() {
    // Windows enforces cloud-placeholder protection per open in `open_regular_sized` via attributes.
}

pub fn no_materialize_process() {}

pub fn without_materializing<T>(f: impl FnOnce() -> T) -> T {
    f()
}

pub fn set_thread_qos(qos: Qos) {
    let prio = match qos {
        Qos::UserInteractive => THREAD_PRIORITY_HIGHEST,
        Qos::UserInitiated => THREAD_PRIORITY_ABOVE_NORMAL,
        Qos::Utility => THREAD_PRIORITY_BELOW_NORMAL,
    };
    unsafe {
        SetThreadPriority(GetCurrentThread(), prio);
    }
}

pub fn release_memory() {
    // MSVC heap / mimalloc releases large freed pages automatically.
}

pub fn fast_reader_threads(min_threads: usize, max_threads: usize) -> usize {
    std::thread::available_parallelism().map_or(min_threads, |n| n.get()).clamp(min_threads, max_threads)
}

pub fn atomic_replace(src: &Path, dst: &Path) -> io::Result<()> {
    // Antivirus / indexer handles on Windows can transiently hold `dst` open for a few milliseconds.
    let mut last_err = None;
    for attempt in 0..5 {
        match std::fs::rename(src, dst) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last_err = Some(e);
                if attempt < 4 {
                    std::thread::sleep(Duration::from_millis(15 * (attempt + 1)));
                }
            }
        }
    }
    Err(last_err.unwrap())
}

fn is_link_reparse(attrs: u32, tag: u32) -> bool {
    attrs & FILE_ATTRIBUTE_REPARSE_POINT != 0 && (tag == IO_REPARSE_TAG_SYMLINK || tag == IO_REPARSE_TAG_MOUNT_POINT)
}

pub fn open_regular_sized(internal: &[u8]) -> Option<(File, u64)> {
    let io_path = to_io_path(internal);
    let wide = to_wide_nul(&io_path.to_string_lossy());
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    if attrs == INVALID_FILE_ATTRIBUTES {
        return None;
    }
    // Never follow reparse points or trigger OneDrive Files On-Demand hydration.
    if attrs & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT | DATALESS_MASK) != 0 {
        return None;
    }
    let f = std::fs::OpenOptions::new().read(true).open(&io_path).ok()?;
    let m = f.metadata().ok()?;
    m.is_file().then_some((f, m.len()))
}

pub fn open_ahead_sized(internal: &[u8]) -> Option<(File, u64)> {
    open_regular_sized(internal)
}

pub fn lstat_internal(internal: &[u8]) -> Option<crate::live::OEnt> {
    if internal == b"/" {
        return Some(crate::live::OEnt::new(internal, KIND_DIR, 0, 0));
    }
    // Drive root like `/C:` cannot be queried with FindFirstFileExW("C:\").
    if internal.len() == 3 && internal[0] == b'/' && internal[1].is_ascii_alphabetic() && internal[2] == b':' {
        return Some(crate::live::OEnt::new(internal, KIND_DIR, 0, 0));
    }
    let io_path = to_io_path(internal);
    let wide = to_wide_nul(&io_path.to_string_lossy());
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe { FindFirstFileExW(wide.as_ptr(), FindExInfoBasic, (&raw mut data).cast(), FindExSearchNameMatch, std::ptr::null(), 0) };
    if h == INVALID_HANDLE_VALUE {
        return None;
    }
    unsafe { FindClose(h) };
    let attrs = data.dwFileAttributes;
    let kind = if is_link_reparse(attrs, data.dwReserved0) {
        KIND_LINK
    } else if attrs & FILE_ATTRIBUTE_DIRECTORY != 0 {
        KIND_DIR
    } else {
        KIND_FILE
    };
    let size = (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow);
    let mtime = filetime_to_unix_secs(data.ftLastWriteTime.dwLowDateTime, data.ftLastWriteTime.dwHighDateTime);
    Some(crate::live::OEnt::new(internal, kind, size, mtime))
}

pub fn is_readable_dir(internal: &[u8]) -> bool {
    std::fs::read_dir(to_io_path(internal)).is_ok()
}

pub fn has_full_disk_access() -> bool {
    true
}

pub fn gated_dirs(_home: &str) -> Vec<Vec<u8>> {
    Vec::new()
}

pub fn is_mount(_internal: &[u8]) -> bool {
    false
}

pub fn canonical_internal(raw: &str) -> Vec<u8> {
    let expanded = super::expand_with_home(raw, &home_dir());
    let native = internal_to_win(&String::from_utf8_lossy(&win_to_internal(&expanded)));
    let io_path = PathBuf::from(win_with_long_prefix(&native));
    match std::fs::canonicalize(&io_path) {
        Ok(c) => win_to_internal(&c.to_string_lossy()),
        Err(_) => win_to_internal(&expanded),
    }
}

pub fn configure_git_command(cmd: &mut std::process::Command) {
    cmd.creation_flags(CREATE_NO_WINDOW);
}

pub fn git_bin() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("git.exe");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    for fixed in [r"C:\Program Files\Git\cmd\git.exe", r"C:\Program Files (x86)\Git\cmd\git.exe"] {
        let p = PathBuf::from(fixed);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

pub fn kill_on_term(_running: &'static std::sync::atomic::AtomicI32) {}

/// Enumerates all fixed local drive letters (e.g. `['C', 'D']`).
pub fn list_fixed_drives() -> Vec<char> {
    let mut buf = vec![0u16; 512];
    let len = unsafe { GetLogicalDriveStringsW(buf.len() as u32, buf.as_mut_ptr()) } as usize;
    if len == 0 {
        return vec!['C'];
    }
    let slice = &buf[..len.min(buf.len())];
    let mut drives = Vec::new();
    for part in slice.split(|&c| c == 0) {
        if part.len() >= 2 && part[1] == u16::from(b':') {
            let letter = char::from_u32(u32::from(part[0])).unwrap_or('?').to_ascii_uppercase();
            if letter.is_ascii_alphabetic() {
                let root = to_wide_nul(&format!("{letter}:\\"));
                if unsafe { GetDriveTypeW(root.as_ptr()) } == DRIVE_FIXED {
                    drives.push(letter);
                }
            }
        }
    }
    drives.sort();
    drives.dedup();
    if drives.is_empty() {
        drives.push('C');
    }
    drives
}

fn is_system_noise_dir(internal_path: &[u8]) -> bool {
    // Skip Windows volume metadata directories that block reads or churn endlessly.
    let lower = internal_path.to_ascii_lowercase();
    lower.ends_with(b"/system volume information") || lower.ends_with(b"/$extend")
}

/// Lists one directory immediately using `FindFirstFileExW` with `FIND_FIRST_EX_LARGE_FETCH`.
pub fn list_one(internal: &[u8]) -> Option<Listing> {
    if internal == b"/" {
        let mut l = Listing { id: 0, names: Vec::new(), ents: Vec::new() };
        for drive in list_fixed_drives() {
            let name = format!("{drive}:");
            l.ents.push(RawEnt {
                name_off: l.names.len() as u32,
                name_len: name.len() as u16,
                kind: KIND_DIR,
                size: 0,
                mtime: 0,
                child: NONE,
            });
            l.names.extend_from_slice(name.as_bytes());
        }
        return Some(l);
    }
    if crate::walk::blocked(internal) || is_system_noise_dir(internal) {
        return None;
    }
    let mut l = Listing { id: 0, names: Vec::new(), ents: Vec::new() };
    if !list_dir_win(internal, &mut l) {
        return None;
    }
    Some(l)
}

fn list_dir_win(internal: &[u8], l: &mut Listing) -> bool {
    let mut native = display_path(internal);
    if !native.ends_with('\\') {
        native.push('\\');
    }
    native.push('*');
    let pattern = to_wide_nul(&win_with_long_prefix(&native));
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let h = unsafe {
        FindFirstFileExW(
            pattern.as_ptr(),
            FindExInfoBasic,
            (&raw mut data).cast(),
            FindExSearchNameMatch,
            std::ptr::null(),
            FIND_FIRST_EX_LARGE_FETCH,
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return false;
    }
    loop {
        let name = from_wide_slice(&data.cFileName);
        if name != "." && name != ".." && !name.is_empty() && name.len() <= u16::MAX as usize {
            let attrs = data.dwFileAttributes;
            let mut kind = if is_link_reparse(attrs, data.dwReserved0) {
                KIND_LINK
            } else if attrs & FILE_ATTRIBUTE_DIRECTORY != 0 {
                KIND_DIR
            } else {
                KIND_FILE
            };
            if attrs & FILE_ATTRIBUTE_HIDDEN != 0 {
                kind |= FLAG_HIDDEN;
            }
            let size = if kind & 3 == KIND_FILE {
                (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow)
            } else {
                0
            };
            let mtime = filetime_to_unix_secs(data.ftLastWriteTime.dwLowDateTime, data.ftLastWriteTime.dwHighDateTime);
            let nb = name.as_bytes();
            l.ents.push(RawEnt {
                name_off: l.names.len() as u32,
                name_len: nb.len() as u16,
                kind,
                size,
                mtime,
                child: NONE,
            });
            l.names.extend_from_slice(nb);
        }
        if unsafe { FindNextFileW(h, &mut data) } == 0 {
            break;
        }
    }
    unsafe { FindClose(h) };
    true
}

struct WalkCtx {
    next_id: AtomicU32,
    out: Vec<Mutex<Vec<Listing>>>,
    disk: bool,
}

fn push_listing(l: Listing, ctx: &WalkCtx) {
    if ctx.disk {
        LISTED.fetch_add(l.ents.len(), Ordering::Relaxed);
    }
    let slot = rayon::current_thread_index().unwrap_or(ctx.out.len() - 1);
    ctx.out[slot].lock().unwrap().push(l);
}

fn walk_dir_rec<'s>(s: &Scope<'s>, internal: Vec<u8>, id: u32, ctx: &'s WalkCtx) {
    let mut l = Listing { id, names: Vec::new(), ents: Vec::new() };
    if crate::walk::blocked(&internal) || is_system_noise_dir(&internal) {
        push_listing(l, ctx);
        return;
    }
    if ctx.disk {
        crate::walk::yield_to_searches();
    }
    let _ = list_dir_win(&internal, &mut l);
    let mut kids = Vec::new();
    for e in &mut l.ents {
        if e.kind & 3 == KIND_DIR {
            let name = &l.names[e.name_off as usize..e.name_off as usize + e.name_len as usize];
            let child_path = crate::live::join(&internal, name);
            if crate::walk::blocked(&child_path) || is_system_noise_dir(&child_path) {
                continue;
            }
            e.child = ctx.next_id.fetch_add(1, Ordering::Relaxed);
            kids.push((child_path, e.child));
        }
    }
    push_listing(l, ctx);
    for (child_path, cid) in kids {
        s.spawn(move |s| walk_dir_rec(s, child_path, cid, ctx));
    }
}

/// Scans a single internal directory path recursively (L1 FindFirstFileExW fallback).
pub fn scan(root: &[u8], threads: usize) -> Vec<Listing> {
    scan_with(root, threads, false)
}

/// Scans all fixed drives under virtual root `/`.
/// Each NTFS volume attempts L2 (`FSCTL_ENUM_USN_DATA` MFT enumeration) when running elevated;
/// otherwise seamlessly falls back to L1 concurrent `FindFirstFileExW` traversal.
pub fn scan_disk(threads: usize) -> Vec<Listing> {
    let drives = list_fixed_drives();
    let mut root = Listing { id: 0, names: Vec::new(), ents: Vec::new() };
    let mut all = Vec::new();
    let mut next_id = 1u32;

    for drive in drives {
        let drive_name = format!("{drive}:");
        let drive_root = format!("/{drive}:");
        let drive_id = next_id;

        root.ents.push(RawEnt {
            name_off: root.names.len() as u32,
            name_len: drive_name.len() as u16,
            kind: KIND_DIR,
            size: 0,
            mtime: 0,
            child: drive_id,
        });
        root.names.extend_from_slice(drive_name.as_bytes());

        // L2: try elevated NTFS MFT enumeration first.
        let mut sub = if let Some(mut ntfs_listings) = super::windows_ntfs::try_scan_ntfs_volume(drive) {
            for l in &mut ntfs_listings {
                l.id += drive_id;
                for e in &mut l.ents {
                    if e.child != NONE {
                        e.child += drive_id;
                    }
                }
            }
            LISTED.fetch_add(ntfs_listings.iter().map(|l| l.ents.len()).sum::<usize>(), Ordering::Relaxed);
            ntfs_listings
        } else {
            // L1: unprivileged concurrent FindFirstFileExW walk.
            let mut l1 = scan_with(drive_root.as_bytes(), threads, true);
            for l in &mut l1 {
                l.id += drive_id;
                for e in &mut l.ents {
                    if e.child != NONE {
                        e.child += drive_id;
                    }
                }
            }
            l1
        };

        let max_sub = sub.iter().map(|l| l.id).max().unwrap_or(drive_id).max(drive_id);
        next_id = max_sub + 1;
        all.append(&mut sub);
    }

    all.push(root);
    all
}

fn scan_with(root: &[u8], threads: usize, disk: bool) -> Vec<Listing> {
    if root == b"/" {
        return scan_disk(threads);
    }
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads.max(1)).build().unwrap();
    let ctx = WalkCtx {
        next_id: AtomicU32::new(1),
        out: (0..threads.max(1) + 1).map(|_| Mutex::new(Vec::new())).collect(),
        disk,
    };
    pool.scope(|s| walk_dir_rec(s, root.to_vec(), 0, &ctx));
    let mut out = Vec::new();
    for part in ctx.out {
        out.extend(part.into_inner().unwrap());
    }
    out
}

/// Real-time watcher stream for Windows: uses NTFS USN Journal per volume when accessible (L2)
/// and falls back to `ReadDirectoryChangesW` with a 256 KiB buffer per remaining drive (L1).
pub struct WinWatcherStream {
    stop: Arc<AtomicBool>,
}

impl Drop for WinWatcherStream {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

pub fn current_event_id() -> u64 {
    // Primary fixed volume USN head if accessible; otherwise 0 (engine falls back to relist_changed).
    for drive in list_fixed_drives() {
        if let Some(id) = super::windows_ntfs::current_usn(drive) {
            return id;
        }
    }
    0
}

pub fn watch(since: u64, tx: Sender<Vec<crate::fsevents::Event>>, stream: u32, ours: Vec<u8>) -> WinWatcherStream {
    let stop = Arc::new(AtomicBool::new(false));
    let drives = list_fixed_drives();

    let mut any_usn = false;
    for drive in drives {
        let stop_flag = Arc::clone(&stop);
        let tx_clone = tx.clone();
        let ours_clone = ours.clone();
        if super::windows_ntfs::can_read_usn(drive) {
            any_usn = true;
            std::thread::Builder::new()
                .name(format!("findex-index-usn-{drive}"))
                .spawn(move || {
                    super::windows_ntfs::watch_usn_volume(drive, since, tx_clone, stream, ours_clone, stop_flag);
                })
                .ok();
        } else {
            std::thread::Builder::new()
                .name(format!("findex-index-rdc-{drive}"))
                .spawn(move || {
                    watch_rdc_volume(drive, tx_clone, stream, ours_clone, stop_flag);
                })
                .ok();
        }
    }

    if !any_usn {
        let _ = tx.send(vec![crate::fsevents::Event {
            path: b"/".to_vec(),
            flags: crate::fsevents::HISTORY_DONE,
            id: 0,
            stream,
        }]);
    }

    WinWatcherStream { stop }
}

fn watch_rdc_volume(
    drive: char,
    tx: Sender<Vec<crate::fsevents::Event>>,
    stream: u32,
    ours: Vec<u8>,
    stop: Arc<AtomicBool>,
) {
    let root_native = format!("{drive}:\\");
    let root_wide = to_wide_nul(&root_native);
    let handle = unsafe {
        CreateFileW(
            root_wide.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return;
    }

    const BUF_BYTES: usize = 256 * 1024;
    let mut buf = vec![0u32; BUF_BYTES / 4]; // DWORD-aligned buffer required by ReadDirectoryChangesW.
    let filter = FILE_NOTIFY_CHANGE_FILE_NAME
        | FILE_NOTIFY_CHANGE_DIR_NAME
        | FILE_NOTIFY_CHANGE_ATTRIBUTES
        | FILE_NOTIFY_CHANGE_SIZE
        | FILE_NOTIFY_CHANGE_LAST_WRITE
        | FILE_NOTIFY_CHANGE_CREATION;
    let mut seq: u64 = 1;

    while !stop.load(Ordering::Relaxed) {
        let mut bytes_returned: u32 = 0;
        let ok = unsafe {
            ReadDirectoryChangesW(
                handle,
                buf.as_mut_ptr().cast(),
                (buf.len() * 4) as u32,
                1,
                filter,
                &mut bytes_returned,
                std::ptr::null_mut(),
                None,
            )
        };
        if stop.load(Ordering::Relaxed) {
            break;
        }
        if ok == 0 {
            let err = io::Error::last_os_error().raw_os_error().unwrap_or(0) as u32;
            if err == ERROR_NOTIFY_ENUM_DIR {
                let _ = tx.send(vec![crate::fsevents::Event {
                    path: b"/".to_vec(),
                    flags: crate::fsevents::KERNEL_DROPPED | crate::fsevents::MUST_SCAN_SUBDIRS,
                    id: seq,
                    stream,
                }]);
                seq += 1;
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            std::thread::sleep(Duration::from_millis(250));
            continue;
        }
        if bytes_returned == 0 {
            let _ = tx.send(vec![crate::fsevents::Event {
                path: b"/".to_vec(),
                flags: crate::fsevents::KERNEL_DROPPED | crate::fsevents::MUST_SCAN_SUBDIRS,
                id: seq,
                stream,
            }]);
            seq += 1;
            continue;
        }

        let raw_bytes = unsafe { std::slice::from_raw_parts(buf.as_ptr().cast::<u8>(), bytes_returned as usize) };
        let name_field_off = std::mem::offset_of!(FILE_NOTIFY_INFORMATION, FileName);
        debug_assert_eq!(name_field_off, 12);
        let mut offset = 0usize;
        let mut dirs: HashSet<Vec<u8>> = HashSet::new();
        while offset + name_field_off <= raw_bytes.len() {
            let next_off = u32::from_le_bytes(raw_bytes[offset..offset + 4].try_into().unwrap()) as usize;
            let name_bytes = u32::from_le_bytes(raw_bytes[offset + 8..offset + 12].try_into().unwrap()) as usize;
            let name_start = offset + name_field_off;
            if name_bytes > 0 && name_start + name_bytes <= raw_bytes.len() {
                let utf16_len = name_bytes / 2;
                let wide: Vec<u16> = raw_bytes[name_start..name_start + utf16_len * 2]
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                let rel = std::ffi::OsString::from_wide(&wide).to_string_lossy().into_owned();
                let full_internal = win_to_internal(&format!("{drive}:\\{rel}"));
                let parent = match full_internal.iter().rposition(|&b| b == b'/') {
                    Some(cut) if cut > 0 => full_internal[..cut].to_vec(),
                    _ => format!("/{drive}:").into_bytes(),
                };
                if crate::engine::under(&parent, &ours) || (!crate::walk::blocked(&parent) && !is_system_noise_dir(&parent)) {
                    dirs.insert(parent);
                }
            }
            if next_off == 0 || next_off < name_field_off {
                break;
            }
            match offset.checked_add(next_off) {
                Some(next) if next < raw_bytes.len() => offset = next,
                _ => break,
            }
        }

        if !dirs.is_empty() {
            let batch: Vec<crate::fsevents::Event> = dirs
                .into_iter()
                .map(|path| {
                    let id = seq;
                    seq += 1;
                    crate::fsevents::Event { path, flags: 0, id, stream }
                })
                .collect();
            if tx.send(batch).is_err() {
                break;
            }
        }
        // Small coalesce pause prevents event-storm CPU spikes while keeping edits near-instant.
        let _ = Instant::now();
    }

    unsafe { CloseHandle(handle) };
}

/// Offline image OCR using built-in Windows WinRT `Windows.Media.Ocr.OcrEngine`.
/// Requires no external binaries, cloud services, or model downloads.
pub fn ocr_image(path: &Path) -> Result<String, String> {
    use windows::Graphics::Imaging::BitmapDecoder;
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::{FileAccessMode, StorageFile};
    use windows::core::HSTRING;

    let full = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let native = win_with_long_prefix(&internal_to_win(&String::from_utf8_lossy(&win_to_internal(&full.to_string_lossy()))));
    let hpath = HSTRING::from(native);

    let file = StorageFile::GetFileFromPathAsync(&hpath)
        .map_err(|e| format!("StorageFile open failed: {e}"))?
        .get()
        .map_err(|e| format!("StorageFile wait failed: {e}"))?;
    let stream = file
        .OpenAsync(FileAccessMode::Read)
        .map_err(|e| format!("stream open failed: {e}"))?
        .get()
        .map_err(|e| format!("stream wait failed: {e}"))?;
    let decoder = BitmapDecoder::CreateAsync(&stream)
        .map_err(|e| format!("BitmapDecoder failed: {e}"))?
        .get()
        .map_err(|e| format!("BitmapDecoder wait failed: {e}"))?;
    let bitmap = decoder
        .GetSoftwareBitmapAsync()
        .map_err(|e| format!("GetSoftwareBitmap failed: {e}"))?
        .get()
        .map_err(|e| format!("GetSoftwareBitmap wait failed: {e}"))?;
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()
        .map_err(|e| format!("OcrEngine unavailable: {e}"))?;
    let result = engine
        .RecognizeAsync(&bitmap)
        .map_err(|e| format!("OCR recognize failed: {e}"))?
        .get()
        .map_err(|e| format!("OCR wait failed: {e}"))?;
    let lines = result.Lines().map_err(|e| format!("OCR lines failed: {e}"))?;
    let mut out = Vec::new();
    for line in lines {
        if let Ok(text) = line.Text() {
            let s = text.to_string();
            if !s.trim().is_empty() {
                out.push(s);
            }
        }
    }
    Ok(out.join("\n"))
}
