//! Direct DiskIndex daemon client over Unix socket (`findex-index.sock`) on macOS/Linux and
//! Named Pipe (`\\.\pipe\findex-index-<fnv1a64>`) on Windows, with detached `findex-index serve`
//! auto-launch, strict framing bounds (64 KiB request / 32 MiB line), offset pagination,
//! and UTF-8 byte -> UTF-16 offset conversion.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

pub const MAX_REQUEST_BYTES: usize = 65_536;
#[cfg_attr(not(any(unix, windows)), allow(dead_code))]
pub const MAX_RESPONSE_LINE_BYTES: usize = 32 * 1024 * 1024;
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15);

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct DiskIndexRequest {
    pub op: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pattern: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(rename = "in", skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ext: Option<String>,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub file_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mtime: Option<String>,
    #[serde(rename = "case", skip_serializing_if = "Option::is_none")]
    pub case_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub near: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub git: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignored: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boost: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defs: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_file: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub budget_ms: Option<u64>,
}

impl DiskIndexRequest {
    pub fn new(op: impl Into<String>) -> Self {
        Self { op: op.into(), ..Default::default() }
    }

    pub fn encoded_line(&self, id: &str) -> Result<Vec<u8>, DiskIndexError> {
        if let Some(limit) = self.limit {
            if limit < 1 {
                return Err(DiskIndexError::InvalidRequest("limit must be positive.".into()));
            }
        }
        if let Some(per_file) = self.per_file {
            if per_file < 1 {
                return Err(DiskIndexError::InvalidRequest("per_file must be positive.".into()));
            }
        }
        let mut req = self.clone();
        req.id = Some(id.to_string());
        let mut bytes = serde_json::to_vec(&req)
            .map_err(|e| DiskIndexError::InvalidRequest(format!("failed to serialize request: {e}")))?;
        if bytes.len() > MAX_REQUEST_BYTES {
            return Err(DiskIndexError::InvalidRequest("The search request is too large.".into()));
        }
        bytes.push(b'\n');
        Ok(bytes)
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiskIndexHit {
    pub path: String,
    pub kind: String,
    pub size: u64,
    pub mtime: u32,
    #[allow(dead_code)]
    pub score: i64,
    pub git: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiskIndexMatch {
    pub line: usize,
    pub text: String,
    pub col: usize,
    #[serde(default)]
    pub ranges: Vec<[usize; 2]>,
    #[serde(rename = "def")]
    pub is_definition: Option<bool>,
    pub before: Option<Vec<String>>,
    pub after: Option<Vec<String>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiskIndexFileMatches {
    pub path: String,
    pub git: Option<String>,
    #[serde(default)]
    pub matches: Vec<DiskIndexMatch>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(untagged)]
#[allow(dead_code)]
pub enum DiskIndexRead {
    Files(usize),
    GitReady(bool),
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiskIndexResponse {
    pub ok: bool,
    pub id: Option<String>,
    pub error: Option<String>,
    pub hits: Option<Vec<DiskIndexHit>>,
    pub files: Option<Vec<DiskIndexFileMatches>>,
    pub next: Option<usize>,
    pub took_us: Option<u64>,
    #[allow(dead_code)]
    pub source: Option<String>,
    pub complete: Option<bool>,
    pub indexing: Option<usize>,
    #[allow(dead_code)]
    pub candidates: Option<usize>,
    #[allow(dead_code)]
    pub read: Option<DiskIndexRead>,
    pub entries: Option<usize>,
    pub dirs: Option<usize>,
    pub index_bytes: Option<usize>,
    pub content_docs: Option<usize>,
    pub content_segments: Option<usize>,
    pub content_bytes: Option<usize>,
    pub content_pending: Option<usize>,
    pub full_disk_access: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiskIndexError {
    Unavailable,
    InvalidRequest(String),
    Launch(String),
    Backend(String),
    ConnectionClosed,
    InvalidResponse,
    Timeout,
}

impl std::fmt::Display for DiskIndexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DiskIndexError::Unavailable => write!(
                f,
                "The disk index helper is unavailable. Please reinstall Findex."
            ),
            DiskIndexError::InvalidRequest(msg) | DiskIndexError::Backend(msg) => write!(f, "{msg}"),
            DiskIndexError::Launch(msg) => write!(f, "Could not start the index service: {msg}"),
            DiskIndexError::ConnectionClosed => write!(f, "The index service connection closed. Search again to reconnect."),
            DiskIndexError::InvalidResponse => write!(f, "The index service returned an invalid response. Search again to reconnect."),
            DiskIndexError::Timeout => write!(f, "The index service took too long to respond. Search again to reconnect."),
        }
    }
}

impl std::error::Error for DiskIndexError {}

/// Converts a 0-based UTF-8 byte offset into `text` into a 0-based UTF-16 code-unit offset
/// so JavaScript `String.prototype.slice` highlights CJK and emoji lines accurately without drift.
pub fn utf8_byte_to_utf16(text: &str, byte_offset: usize) -> usize {
    let mut clamped = byte_offset.min(text.len());
    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    text[..clamped].chars().map(char::len_utf16).sum()
}

/// Converts all half-open `[start_byte, end_byte)` UTF-8 ranges in `m` into valid sorted UTF-16 pairs.
pub fn match_ranges_utf16(m: &DiskIndexMatch) -> (usize, Vec<[usize; 2]>) {
    let col_utf16 = utf8_byte_to_utf16(&m.text, m.col);
    let mut out = Vec::with_capacity(m.ranges.len());
    for pair in &m.ranges {
        let a = utf8_byte_to_utf16(&m.text, pair[0]);
        let b = utf8_byte_to_utf16(&m.text, pair[1]);
        if a <= b {
            out.push([a, b]);
        }
    }
    (col_utf16, out)
}

/// Unified disk index directory inside Findex's data root (`~/Library/Application Support/Findex/DiskIndex`
/// on macOS, `$XDG_DATA_HOME/findex/disk-index` or `~/.local/share/findex/disk-index` on Linux), overridable via `FINDEX_INDEX_DIR`.
pub fn index_dir() -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os("FINDEX_INDEX_DIR").filter(|v| !v.is_empty()) {
        return Some(PathBuf::from(custom));
    }
    #[cfg(target_os = "macos")]
    {
        return std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(|h| PathBuf::from(h).join("Library/Application Support/Findex/DiskIndex"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        return std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").filter(|v| !v.is_empty()).map(|h| PathBuf::from(h).join(".local/share")))
            .map(|dir| dir.join("findex/disk-index"));
    }
    #[cfg(windows)]
    {
        return std::env::var_os("LOCALAPPDATA")
            .filter(|v| !v.is_empty())
            .map(|local| PathBuf::from(local).join(r"Findex\DiskIndex"));
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

/// Deterministic FNV-1a 64-bit hash used to derive the Windows Named Pipe name from the data dir.
/// Must stay byte-for-byte identical to `indexer/src/os/mod.rs::win_to_internal` + `pipe_name`.
pub fn pipe_name(dir: &Path) -> String {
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
        while out.len() > 3 && out.ends_with('/') {
            out.pop();
        }
        if out.len() == 4 && out.ends_with('/') {
            out.pop();
        }
    }

    let raw = dir.to_string_lossy();
    let trimmed = raw.trim();
    let normalized = if trimmed.is_empty() {
        String::new()
    } else {
        let without_verbatim = if let Some(rest) = trimmed.strip_prefix(r"\\?\UNC\").or_else(|| trimmed.strip_prefix(r"\\?\unc\")) {
            format!(r"\\{rest}")
        } else if let Some(rest) = trimmed.strip_prefix(r"\\?\") {
            rest.to_string()
        } else {
            trimmed.to_string()
        };
        let slashed = without_verbatim.replace('\\', "/");
        let bytes = slashed.as_bytes();
        if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
            let mut out = format!("/{}:", (bytes[1] as char).to_ascii_uppercase());
            push_collapsed_rest(&mut out, &slashed[3..]);
            out
        } else if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            let mut out = format!("/{}:", (bytes[0] as char).to_ascii_uppercase());
            push_collapsed_rest(&mut out, &slashed[2..]);
            out
        } else if let Some(rest) = slashed.strip_prefix("//") {
            let mut out = String::from("//");
            push_collapsed_rest(&mut out, rest.trim_start_matches('/'));
            while out.len() > 2 && out.ends_with('/') {
                out.pop();
            }
            out
        } else if slashed == "/" {
            String::from("/")
        } else {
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
            out
        }
    };
    let key = normalized.to_ascii_lowercase();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!(r"\\.\pipe\findex-index-{hash:016x}")
}

pub fn socket_path() -> Option<PathBuf> {
    index_dir().map(|d| d.join("findex-index.sock"))
}

/// Checks whether this app process itself can open the system TCC database (readable only with
/// Full Disk Access; fails immediately without triggering any permission prompt).
pub fn app_has_full_disk_access() -> Option<bool> {
    #[cfg(target_os = "macos")]
    {
        Some(std::fs::File::open("/Library/Application Support/com.apple.TCC/TCC.db").is_ok())
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

#[cfg(unix)]
fn try_flock_ex_nb(file: &std::fs::File) -> bool {
    use std::os::fd::AsRawFd;
    unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) == 0 }
}

#[cfg(unix)]
fn read_lock_pid(path: &Path) -> Option<i32> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<i32>().ok())
        .filter(|&p| p > 1 && p != std::process::id() as i32)
}

#[cfg(unix)]
fn stop_daemon_in_dir(dir: &Path, timeout: Duration) -> Result<(), DiskIndexError> {
    let lock_path = dir.join("socket.lock");
    let sock_path = dir.join("findex-index.sock");
    let lock = match std::fs::File::open(&lock_path) {
        Ok(f) => f,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            let _ = std::fs::remove_file(&sock_path);
            return Ok(());
        }
        Err(err) => return Err(DiskIndexError::Launch(err.to_string())),
    };

    let mut killed_pid: Option<i32> = None;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        if try_flock_ex_nb(&lock) {
            drop(lock);
            let _ = std::fs::remove_file(&sock_path);
            return Ok(());
        }
        let current_pid = read_lock_pid(&lock_path);
        if killed_pid.is_none() {
            if let Some(pid) = current_pid {
                let rc = unsafe { libc::kill(pid, libc::SIGTERM) };
                if rc != 0 {
                    let err = std::io::Error::last_os_error();
                    if err.raw_os_error() == Some(libc::ESRCH) {
                        drop(lock);
                        let _ = std::fs::remove_file(&sock_path);
                        return Ok(());
                    }
                }
                killed_pid = Some(pid);
            }
        } else if let (Some(old_pid), Some(new_pid)) = (killed_pid, current_pid) {
            if new_pid != old_pid {
                // A launchd agent respawned a fresh daemon with current permissions; leave its socket intact.
                return Ok(());
            }
        }
        if std::time::Instant::now() >= deadline {
            return Err(DiskIndexError::Launch(
                "Could not stop the previous index service in time.".into(),
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Resolves the `findex-index` helper executable without launching or indexing anything.
pub fn resolve_executable(explicit: Option<&Path>) -> Option<PathBuf> {
    let bin = if cfg!(windows) { "findex-index.exe" } else { "findex-index" };
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(p) = explicit {
        candidates.push(p.to_path_buf());
    }
    if let Ok(env_bin) = std::env::var("FINDEX_INDEX_BIN") {
        if !env_bin.is_empty() {
            candidates.push(PathBuf::from(env_bin));
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            // macOS bundle: Contents/MacOS/Findex -> Contents/Helpers/findex-index
            candidates.push(dir.join("../Helpers").join(bin));
            candidates.push(dir.join(bin));
            candidates.push(dir.join("helper").join(bin));
        }
    }
    // Workspace dev checkouts: core/shell/src-tauri/ -> ../../../indexer/target/release/findex-index[.exe]
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    candidates.push(manifest_dir.join("../../../indexer/target/release").join(bin));
    candidates.push(manifest_dir.join("../../../../indexer/target/release").join(bin));
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("indexer/target/release").join(bin));
        candidates.push(cwd.join("../indexer/target/release").join(bin));
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).filter(|v| !v.is_empty()) {
        candidates.push(PathBuf::from(home).join(".local/bin").join(bin));
    }
    candidates.into_iter().find(|path| is_executable_file(path))
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && (m.permissions().mode() & 0o111 != 0))
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

#[derive(Clone)]
pub struct DiskIndexClient {
    executable_override: Option<PathBuf>,
    #[cfg_attr(not(any(unix, windows)), allow(dead_code))]
    timeout: Duration,
    #[cfg_attr(not(any(unix, windows)), allow(dead_code))]
    launch_lock: Arc<Mutex<()>>,
    #[cfg_attr(not(any(unix, windows)), allow(dead_code))]
    next_id: Arc<std::sync::atomic::AtomicU64>,
}

impl DiskIndexClient {
    pub fn new(executable_override: Option<PathBuf>, timeout: Duration) -> Self {
        Self {
            executable_override,
            timeout,
            launch_lock: Arc::new(Mutex::new(())),
            next_id: Arc::new(std::sync::atomic::AtomicU64::new(1)),
        }
    }

    pub fn resolve_helper(&self) -> Option<PathBuf> {
        resolve_executable(self.executable_override.as_deref())
    }

    /// Stops any running `findex-index serve` daemon for the shared index directory and starts a fresh
    /// instance under `Findex` so updated permissions or binaries take effect immediately.
    pub async fn restart_daemon(&self) -> Result<(), DiskIndexError> {
        #[cfg(unix)]
        {
            let _guard = self.launch_lock.lock().await;
            let dir = index_dir().ok_or(DiskIndexError::Unavailable)?;
            let sock = dir.join("findex-index.sock");
            let dir_clone = dir.clone();
            tokio::task::spawn_blocking(move || stop_daemon_in_dir(&dir_clone, Duration::from_secs(5)))
                .await
                .map_err(|e| DiskIndexError::Launch(e.to_string()))??;
            self.connect_or_spawn_locked(&sock).await?;
            Ok(())
        }
        #[cfg(windows)]
        {
            let _guard = self.launch_lock.lock().await;
            let dir = index_dir().ok_or(DiskIndexError::Unavailable)?;
            let pipe = pipe_name(&dir);
            if let Ok(mut client) = tokio::net::windows::named_pipe::ClientOptions::new().open(&pipe) {
                use tokio::io::AsyncWriteExt;
                let _ = client.write_all(b"{\"op\":\"stop\"}\n").await;
                let _ = client.flush().await;
                drop(client);
                let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
                while tokio::time::Instant::now() < deadline {
                    if tokio::net::windows::named_pipe::ClientOptions::new().open(&pipe).is_err() {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
            self.connect_or_spawn_pipe_locked(&dir, &pipe).await?;
            Ok(())
        }
        #[cfg(not(any(unix, windows)))]
        {
            Err(DiskIndexError::Unavailable)
        }
    }

    /// Sends one request on a dedicated per-request IPC connection.
    /// Dropping the returned future aborts the request immediately without blocking other search lanes
    /// and never shuts down the shared `findex-index` daemon.
    pub async fn request(&self, req: DiskIndexRequest) -> Result<DiskIndexResponse, DiskIndexError> {
        #[cfg(unix)]
        {
            return self.request_unix(req).await;
        }
        #[cfg(windows)]
        {
            return self.request_windows(req).await;
        }
        #[cfg(not(any(unix, windows)))]
        {
            let _ = req;
            Err(DiskIndexError::Unavailable)
        }
    }

    #[cfg(windows)]
    async fn request_windows(&self, req: DiskIndexRequest) -> Result<DiskIndexResponse, DiskIndexError> {
        use tokio::io::{AsyncWriteExt, BufReader};

        let id = self.next_id.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string();
        let line_bytes = req.encoded_line(&id)?;
        let dir = index_dir().ok_or(DiskIndexError::Unavailable)?;
        let pipe = pipe_name(&dir);

        let run_future = async {
            let mut stream = self.connect_or_spawn_pipe(&dir, &pipe).await?;
            stream.write_all(&line_bytes).await.map_err(|_| DiskIndexError::ConnectionClosed)?;
            stream.flush().await.map_err(|_| DiskIndexError::ConnectionClosed)?;

            let mut reader = BufReader::new(stream);
            let mut buf = Vec::with_capacity(4096);
            loop {
                buf.clear();
                let n = read_line_capped(&mut reader, &mut buf, MAX_RESPONSE_LINE_BYTES).await?;
                if n == 0 {
                    return Err(DiskIndexError::ConnectionClosed);
                }
                while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
                    buf.pop();
                }
                if buf.is_empty() {
                    continue;
                }
                let resp: DiskIndexResponse =
                    serde_json::from_slice(&buf).map_err(|_| DiskIndexError::InvalidResponse)?;
                if resp.id.as_deref() != Some(id.as_str()) && resp.id.is_some() {
                    continue;
                }
                if resp.ok {
                    return Ok(resp);
                }
                return Err(DiskIndexError::Backend(
                    resp.error.unwrap_or_else(|| "The index service could not complete the request.".to_string()),
                ));
            }
        };

        tokio::time::timeout(self.timeout, run_future)
            .await
            .map_err(|_| DiskIndexError::Timeout)?
    }

    #[cfg(windows)]
    async fn connect_or_spawn_pipe(
        &self,
        dir: &Path,
        pipe: &str,
    ) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, DiskIndexError> {
        use tokio::net::windows::named_pipe::ClientOptions;

        const ERROR_FILE_NOT_FOUND: i32 = 2;
        const ERROR_PIPE_BUSY: i32 = 231;

        for _ in 0..5 {
            match ClientOptions::new().open(pipe) {
                Ok(client) => return Ok(client),
                Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY) => {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                Err(err) if err.raw_os_error() == Some(ERROR_FILE_NOT_FOUND) => {
                    break;
                }
                Err(err) => return Err(DiskIndexError::Launch(err.to_string())),
            }
        }

        let _guard = self.launch_lock.lock().await;
        self.connect_or_spawn_pipe_locked(dir, pipe).await
    }

    #[cfg(windows)]
    async fn connect_or_spawn_pipe_locked(
        &self,
        dir: &Path,
        pipe: &str,
    ) -> Result<tokio::net::windows::named_pipe::NamedPipeClient, DiskIndexError> {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        use tokio::net::windows::named_pipe::ClientOptions;

        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;

        if let Ok(client) = ClientOptions::new().open(pipe) {
            return Ok(client);
        }

        let exe = self.resolve_helper().ok_or(DiskIndexError::Unavailable)?;
        let _ = std::fs::create_dir_all(dir);
        let mut child = Command::new(&exe)
            .arg("serve")
            .env("FINDEX_INDEX_DIR", dir)
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| DiskIndexError::Launch(e.to_string()))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            match ClientOptions::new().open(pipe) {
                Ok(client) => return Ok(client),
                Err(_) if tokio::time::Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(err) => return Err(DiskIndexError::Launch(err.to_string())),
            }
        }
    }

    #[cfg(unix)]
    async fn request_unix(&self, req: DiskIndexRequest) -> Result<DiskIndexResponse, DiskIndexError> {
        use tokio::io::{AsyncWriteExt, BufReader};

        let id = self.next_id.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string();
        let line_bytes = req.encoded_line(&id)?;
        let sock = socket_path().ok_or(DiskIndexError::Unavailable)?;

        let run_future = async {
            let mut stream = self.connect_or_spawn(&sock).await?;
            stream.write_all(&line_bytes).await.map_err(|_| DiskIndexError::ConnectionClosed)?;
            stream.flush().await.map_err(|_| DiskIndexError::ConnectionClosed)?;

            let mut reader = BufReader::new(stream);
            let mut buf = Vec::with_capacity(4096);
            loop {
                buf.clear();
                let n = read_line_capped(&mut reader, &mut buf, MAX_RESPONSE_LINE_BYTES).await?;
                if n == 0 {
                    return Err(DiskIndexError::ConnectionClosed);
                }
                while buf.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
                    buf.pop();
                }
                if buf.is_empty() {
                    continue;
                }
                let resp: DiskIndexResponse =
                    serde_json::from_slice(&buf).map_err(|_| DiskIndexError::InvalidResponse)?;
                if resp.id.as_deref() != Some(id.as_str()) && resp.id.is_some() {
                    continue;
                }
                if resp.ok {
                    return Ok(resp);
                }
                return Err(DiskIndexError::Backend(
                    resp.error.unwrap_or_else(|| "The index service could not complete the request.".to_string()),
                ));
            }
        };

        tokio::time::timeout(self.timeout, run_future)
            .await
            .map_err(|_| DiskIndexError::Timeout)?
    }

    #[cfg(unix)]
    async fn connect_or_spawn(&self, sock: &Path) -> Result<tokio::net::UnixStream, DiskIndexError> {
        use tokio::net::UnixStream;

        match UnixStream::connect(sock).await {
            Ok(stream) => return Ok(stream),
            Err(err)
                if err.kind() != std::io::ErrorKind::NotFound
                    && err.kind() != std::io::ErrorKind::ConnectionRefused =>
            {
                return Err(DiskIndexError::Launch(err.to_string()));
            }
            Err(_) => {}
        }

        let _guard = self.launch_lock.lock().await;
        self.connect_or_spawn_locked(sock).await
    }

    #[cfg(unix)]
    async fn connect_or_spawn_locked(&self, sock: &Path) -> Result<tokio::net::UnixStream, DiskIndexError> {
        use std::process::{Command, Stdio};
        use tokio::net::UnixStream;

        // Re-check once lock is held: a sibling lane may have spawned `findex-index serve` already.
        if let Ok(stream) = UnixStream::connect(sock).await {
            return Ok(stream);
        }

        let exe = self.resolve_helper().ok_or(DiskIndexError::Unavailable)?;
        let dir = sock.parent().map(Path::to_path_buf).or_else(index_dir).ok_or(DiskIndexError::Unavailable)?;
        let _ = std::fs::create_dir_all(&dir);
        // Pass MallocSpaceEfficient=1 upfront so `findex-index serve` skips its self-reexec while
        // preserving Findex.app as its macOS TCC Responsible Process (do not use setsid).
        let mut child = Command::new(&exe)
            .arg("serve")
            .env("MallocSpaceEfficient", "1")
            .env("FINDEX_INDEX_DIR", &dir)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| DiskIndexError::Launch(e.to_string()))?;
        // Detach daemon reaper so `findex-index serve` never leaves a zombie if it exits early.
        std::thread::spawn(move || {
            let _ = child.wait();
        });

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        loop {
            match UnixStream::connect(sock).await {
                Ok(stream) => return Ok(stream),
                Err(_) if tokio::time::Instant::now() < deadline => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                Err(err) => return Err(DiskIndexError::Launch(err.to_string())),
            }
        }
    }
}

#[cfg(any(unix, windows))]
async fn read_line_capped<R: tokio::io::AsyncBufRead + Unpin>(
    reader: &mut R,
    out: &mut Vec<u8>,
    cap: usize,
) -> Result<usize, DiskIndexError> {
    use tokio::io::AsyncBufReadExt;
    let mut total = 0usize;
    loop {
        let avail = reader.fill_buf().await.map_err(|_| DiskIndexError::ConnectionClosed)?;
        if avail.is_empty() {
            return Ok(total);
        }
        if let Some(pos) = avail.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if total + take > cap {
                return Err(DiskIndexError::InvalidResponse);
            }
            out.extend_from_slice(&avail[..take]);
            reader.consume(take);
            return Ok(total + take);
        }
        let len = avail.len();
        if total + len > cap {
            return Err(DiskIndexError::InvalidResponse);
        }
        out.extend_from_slice(avail);
        reader.consume(len);
        total += len;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_utf8_byte_offsets_to_utf16_for_cjk_and_emoji() {
        // "中文🔍abc": '中' (3 bytes, 1 utf16), '文' (3 bytes, 1 utf16), '🔍' (4 bytes, 2 utf16), 'abc' (3 bytes, 3 utf16)
        let line = "中文🔍abc";
        assert_eq!(utf8_byte_to_utf16(line, 0), 0);
        assert_eq!(utf8_byte_to_utf16(line, 3), 1);
        assert_eq!(utf8_byte_to_utf16(line, 6), 2);
        // Inside surrogate pair byte boundary snaps safely before '🔍'
        assert_eq!(utf8_byte_to_utf16(line, 8), 2);
        assert_eq!(utf8_byte_to_utf16(line, 10), 4);
        assert_eq!(utf8_byte_to_utf16(line, 13), 7);
        // Past end clamps cleanly
        assert_eq!(utf8_byte_to_utf16(line, 999), 7);

        let m = DiskIndexMatch {
            line: 12,
            text: line.to_string(),
            col: 10,
            ranges: vec![[6, 10], [10, 12], [50, 100]],
            is_definition: Some(true),
            before: None,
            after: None,
        };
        let (col, ranges) = match_ranges_utf16(&m);
        assert_eq!(col, 4);
        assert_eq!(ranges, vec![[2, 4], [4, 6], [7, 7]]);
    }

    #[test]
    fn deserializes_polymorphic_read_and_validates_request_size() {
        let r1: DiskIndexResponse = serde_json::from_str(r#"{"ok":true,"id":"1","read":42}"#).unwrap();
        assert!(matches!(r1.read, Some(DiskIndexRead::Files(42))));
        let r2: DiskIndexResponse = serde_json::from_str(r#"{"ok":true,"id":"2","read":true}"#).unwrap();
        assert!(matches!(r2.read, Some(DiskIndexRead::GitReady(true))));

        let mut req = DiskIndexRequest::new("search");
        req.limit = Some(0);
        assert!(matches!(req.encoded_line("1"), Err(DiskIndexError::InvalidRequest(_))));

        let mut big = DiskIndexRequest::new("search");
        big.q = Some("a".repeat(MAX_REQUEST_BYTES + 10));
        assert!(matches!(big.encoded_line("1"), Err(DiskIndexError::InvalidRequest(_))));
    }

    #[cfg(unix)]
    #[test]
    fn stop_daemon_handles_missing_and_unlocked_stale_lock() {
        let dir = std::env::temp_dir().join(format!(
            "findex-stop-stale-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();

        // Missing socket.lock should succeed and clean any stray socket.
        let sock = dir.join("findex-index.sock");
        std::fs::write(&sock, b"").unwrap();
        stop_daemon_in_dir(&dir, Duration::from_secs(1)).unwrap();
        assert!(!sock.exists());

        // Unlocked socket.lock containing a bogus PID must clean the socket without signaling.
        std::fs::write(dir.join("socket.lock"), b"999999\n").unwrap();
        std::fs::write(&sock, b"").unwrap();
        stop_daemon_in_dir(&dir, Duration::from_secs(1)).unwrap();
        assert!(!sock.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn stop_daemon_terminates_locked_process_and_cleans_socket() {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::process::{CommandExt, ExitStatusExt};

        let dir = std::env::temp_dir().join(format!(
            "findex-stop-live-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let lock_path = dir.join("socket.lock");
        let sock_path = dir.join("findex-index.sock");
        std::fs::write(&sock_path, b"").unwrap();

        let lock_cstr = std::ffi::CString::new(lock_path.as_os_str().as_bytes()).unwrap();
        let mut cmd = std::process::Command::new("/bin/sleep");
        cmd.arg("30");
        unsafe {
            cmd.pre_exec(move || {
                let fd = libc::open(lock_cstr.as_ptr(), libc::O_RDONLY | libc::O_CREAT, 0o644);
                if fd < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                if libc::flock(fd, libc::LOCK_EX | libc::LOCK_NB) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let mut child = cmd.spawn().unwrap();
        std::fs::write(&lock_path, format!("{}", child.id())).unwrap();
        assert!(!try_flock_ex_nb(&std::fs::File::open(&lock_path).unwrap()));

        let res = stop_daemon_in_dir(&dir, Duration::from_secs(3));
        assert!(res.is_ok(), "unexpected error: {res:?}");
        assert!(!sock_path.exists());
        let status = child.wait().unwrap();
        assert_eq!(status.signal(), Some(libc::SIGTERM));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn windows_pipe_name_matches_disk_index_daemon_hash() {
        const EXPECTED: &str = r"\\.\pipe\findex-index-060933eb9533c1ae";
        assert_eq!(pipe_name(Path::new(r"C:\Users\Alice\AppData\Local\Findex\DiskIndex")), EXPECTED);
        assert_eq!(pipe_name(Path::new(r"\\?\C:\Users\Alice\AppData\Local\Findex\DiskIndex\")), EXPECTED);
        assert_eq!(pipe_name(Path::new("c:/users//alice/appdata/local/findex/diskindex/")), EXPECTED);
        assert_eq!(pipe_name(Path::new("/C:/Users/Alice/AppData/Local/Findex/DiskIndex")), EXPECTED);
    }
}
