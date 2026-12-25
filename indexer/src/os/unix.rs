//! Unix / macOS platform backend for `findex-index`.

use super::Qos;
use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};

#[cfg(target_os = "macos")]
const LAZY_PREFIXES: &[&str] = &[
    "~/.cache",
    "~/Library/Caches",
    "~/Library/Logs",
    "~/.Trash",
    "~/.npm",
    "~/.cargo/registry",
    "~/.gradle/caches",
    "~/Library/Developer/Xcode/DerivedData",
    "~/Library/Developer/CoreSimulator",
    "/private/var",
    "/private/tmp",
    "/Library/Caches",
];

#[cfg(not(target_os = "macos"))]
const LAZY_PREFIXES: &[&str] = &[
    "~/.cache",
    "~/.local/share/Trash",
    "~/.npm",
    "~/.cargo/registry",
    "~/.gradle/caches",
    "/var/cache",
    "/tmp",
];

pub fn lazy_prefixes() -> &'static [&'static str] {
    LAZY_PREFIXES
}

pub fn to_internal_path(path: &Path) -> Vec<u8> {
    path.as_os_str().as_bytes().to_vec()
}

pub fn to_internal_str(raw: &str) -> Vec<u8> {
    raw.as_bytes().to_vec()
}

pub fn to_os_path(internal: &[u8]) -> PathBuf {
    PathBuf::from(OsStr::from_bytes(internal))
}

pub fn to_io_path(internal: &[u8]) -> PathBuf {
    to_os_path(internal)
}

pub fn display_path(internal: &[u8]) -> String {
    String::from_utf8_lossy(internal).into_owned()
}

pub fn home_dir() -> String {
    std::env::var("HOME").unwrap_or_else(|_| "/".into())
}

pub fn default_data_dir(home: &str) -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        Path::new(home).join("Library/Application Support/Findex/DiskIndex")
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| Path::new(home).join(".local/share"))
            .join("findex/disk-index")
    }
}

pub fn try_lock(file: &File) -> bool {
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn getiopolicy_np(iotype: i32, scope: i32) -> i32;
    fn setiopolicy_np(iotype: i32, scope: i32, policy: i32) -> i32;
    fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
}

pub fn no_materialize() {
    #[cfg(target_os = "macos")]
    unsafe {
        // IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES, IOPOL_SCOPE_THREAD, OFF
        setiopolicy_np(3, 1, 1);
    }
}

pub fn no_materialize_process() {
    #[cfg(target_os = "macos")]
    unsafe {
        // IOPOL_TYPE_VFS_MATERIALIZE_DATALESS_FILES, IOPOL_SCOPE_PROCESS, OFF
        setiopolicy_np(3, 0, 1);
    }
}

pub fn without_materializing<T>(f: impl FnOnce() -> T) -> T {
    #[cfg(target_os = "macos")]
    {
        let prior = unsafe { getiopolicy_np(3, 1) };
        no_materialize();
        let r = f();
        if prior >= 0 {
            unsafe { setiopolicy_np(3, 1, prior) };
        }
        r
    }
    #[cfg(not(target_os = "macos"))]
    {
        f()
    }
}

pub fn set_thread_qos(qos: Qos) {
    #[cfg(target_os = "macos")]
    unsafe {
        let class = match qos {
            Qos::UserInteractive => libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE,
            Qos::UserInitiated => libc::qos_class_t::QOS_CLASS_USER_INITIATED,
            Qos::Utility => libc::qos_class_t::QOS_CLASS_UTILITY,
        };
        libc::pthread_set_qos_class_self_np(class, 0);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = qos;
    }
}

pub fn release_memory() {
    #[cfg(target_os = "macos")]
    unsafe {
        malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
    }
}

pub fn fast_reader_threads(min_threads: usize, max_threads: usize) -> usize {
    #[cfg(target_os = "macos")]
    {
        static N: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        *N.get_or_init(|| {
            let get = |name: &str| {
                let name = std::ffi::CString::new(name).ok()?;
                let (mut v, mut len) = (0i32, std::mem::size_of::<i32>());
                let ok = unsafe { libc::sysctlbyname(name.as_ptr(), (&raw mut v).cast(), &mut len, std::ptr::null_mut(), 0) } == 0;
                (ok && v > 0).then_some(v as usize)
            };
            let fast = match get("hw.nperflevels") {
                Some(n) if n > 1 => (0..n - 1).filter_map(|i| get(&format!("hw.perflevel{i}.physicalcpu"))).sum(),
                _ => get("hw.physicalcpu").unwrap_or(min_threads),
            };
            fast.clamp(min_threads, max_threads)
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::thread::available_parallelism().map_or(min_threads, |n| n.get()).clamp(min_threads, max_threads)
    }
}

pub fn atomic_replace(src: &Path, dst: &Path) -> io::Result<()> {
    std::fs::rename(src, dst)
}

pub fn open_regular_sized(internal: &[u8]) -> Option<(File, u64)> {
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | crate::walk::NOFOLLOW)
        .open(OsStr::from_bytes(internal))
        .ok()?;
    let m = f.metadata().ok()?;
    m.is_file().then_some((f, m.len()))
}

pub fn open_ahead_sized(internal: &[u8]) -> Option<(File, u64)> {
    let (f, len) = open_regular_sized(internal)?;
    #[cfg(target_os = "macos")]
    {
        let ra = libc::radvisory {
            ra_offset: 0,
            ra_count: len.min(crate::content::MAX_REPO_FILE + 1) as libc::c_int,
        };
        unsafe { libc::fcntl(f.as_raw_fd(), libc::F_RDADVISE, &ra) };
    }
    Some((f, len))
}

pub fn lstat_internal(internal: &[u8]) -> Option<crate::live::OEnt> {
    let c = std::ffi::CString::new(internal).ok()?;
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::lstat(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let kind = match st.st_mode & libc::S_IFMT {
        libc::S_IFREG => crate::walk::KIND_FILE,
        libc::S_IFDIR => crate::walk::KIND_DIR,
        libc::S_IFLNK => crate::walk::KIND_LINK,
        _ => crate::walk::KIND_OTHER,
    };
    Some(crate::live::OEnt::new(internal, kind, st.st_size as u64, st.st_mtime.clamp(0, u32::MAX as i64) as u32))
}

pub fn is_readable_dir(internal: &[u8]) -> bool {
    std::fs::read_dir(OsStr::from_bytes(internal)).map_or_else(|e| e.raw_os_error() != Some(libc::EPERM), |_| true)
}

pub fn has_full_disk_access() -> bool {
    #[cfg(target_os = "macos")]
    {
        File::open("/Library/Application Support/com.apple.TCC/TCC.db").is_ok()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

#[cfg(target_os = "macos")]
const GATED_IN_HOME: &[&str] = &[
    "Desktop",
    "Documents",
    "Downloads",
    "Library/Mobile Documents",
    "Library/Containers",
    "Library/Group Containers",
    "Library/CloudStorage",
    "Pictures/Photos Library.photoslibrary",
    "Music/Music",
    "Movies/TV",
];

pub fn gated_dirs(home: &str) -> Vec<Vec<u8>> {
    #[cfg(target_os = "macos")]
    {
        let home = home.trim_end_matches('/');
        GATED_IN_HOME.iter().map(|d| format!("{home}/{d}").into_bytes()).chain([b"/Volumes".to_vec()]).collect()
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = home;
        Vec::new()
    }
}

pub fn is_mount(internal: &[u8]) -> bool {
    #[cfg(target_os = "macos")]
    {
        crate::walk::is_mount_macos(internal)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = internal;
        false
    }
}

pub fn canonical_internal(raw: &str) -> Vec<u8> {
    let p = match raw.strip_prefix('~') {
        Some(rest) => format!("{}{rest}", std::env::var("HOME").unwrap_or_default()),
        None => raw.to_string(),
    };
    std::fs::canonicalize(&p).map_or_else(|_| p.into_bytes(), |c| c.as_os_str().as_bytes().to_vec())
}

pub fn configure_git_command(cmd: &mut std::process::Command) {
    unsafe {
        cmd.pre_exec(|| {
            libc::setpriority(libc::PRIO_PROCESS, 0, 10);
            Ok(())
        });
    }
    cmd.process_group(0);
}

pub fn git_bin() -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    #[cfg(target_os = "macos")]
    {
        // Avoid /usr/bin/git's stub which pops up an installer when Command Line Tools are missing.
        let dirs = std::env::split_paths(&path).filter(|d| d != Path::new("/usr/bin"));
        dirs.chain([
            "/Library/Developer/CommandLineTools/usr/bin".into(),
            "/Applications/Xcode.app/Contents/Developer/usr/bin".into(),
        ])
        .map(|d| d.join("git"))
        .find(|g| g.is_file())
    }
    #[cfg(not(target_os = "macos"))]
    {
        std::env::split_paths(&path).map(|d| d.join("git")).find(|g| g.is_file())
    }
}

pub fn kill_on_term(running: &'static std::sync::atomic::AtomicI32) {
    static RUNNING_REF: std::sync::OnceLock<&'static std::sync::atomic::AtomicI32> = std::sync::OnceLock::new();
    let _ = RUNNING_REF.set(running);
    extern "C" fn on_term(sig: i32) {
        if let Some(cell) = RUNNING_REF.get() {
            let p = cell.load(std::sync::atomic::Ordering::Relaxed);
            if p > 0 {
                unsafe { libc::kill(-p, libc::SIGKILL) };
            }
        }
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
            libc::raise(sig);
        }
    }
    for sig in [libc::SIGTERM, libc::SIGINT] {
        unsafe { libc::signal(sig, on_term as extern "C" fn(i32) as libc::sighandler_t) };
    }
}
