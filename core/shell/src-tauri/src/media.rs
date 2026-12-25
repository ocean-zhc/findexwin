//! Capability-gated `findex-media://` custom URI responder and bounded text preview reader.
//! Instead of widening Tauri's `assetProtocol` across `$HOME`, active search results mint opaque
//! tokens inside a 512-entry LRU registry so only currently visible/selected files are readable.

use image::ImageFormat;
use serde::Serialize;
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_TOKENS: usize = 512;
const MAX_TEXT_BYTES: usize = 131_072;
const MAX_TEXT_LINES: usize = 500;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextPreview {
    pub text: String,
    pub truncated: bool,
    pub line_count: usize,
}

#[derive(Default)]
struct RegistryInner {
    by_token: HashMap<String, PathBuf>,
    by_path: HashMap<PathBuf, String>,
    order: VecDeque<String>,
}

pub struct MediaRegistry {
    inner: Mutex<RegistryInner>,
    counter: AtomicU64,
    salt: u64,
}

impl Default for MediaRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl MediaRegistry {
    pub fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9_7f4a_7c15);
        Self {
            inner: Mutex::new(RegistryInner::default()),
            counter: AtomicU64::new(1),
            salt: nanos ^ u64::from(std::process::id()).wrapping_mul(0xbf58_476d_1ce4_e5b9),
        }
    }

    pub fn mint(&self, path: &Path) -> String {
        let key = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = inner.by_path.get(&key).cloned() {
            inner.order.retain(|t| t != &existing);
            inner.order.push_back(existing.clone());
            return existing;
        }
        let seq = self.counter.fetch_add(1, Ordering::Relaxed);
        let token = format!("{:016x}{:016x}", mix64(self.salt ^ seq), mix64(seq.wrapping_mul(0x94d0_49bb_1331_11eb)));
        while inner.order.len() >= MAX_TOKENS {
            if let Some(old_token) = inner.order.pop_front() {
                if let Some(old_path) = inner.by_token.remove(&old_token) {
                    inner.by_path.remove(&old_path);
                }
            }
        }
        inner.order.push_back(token.clone());
        inner.by_path.insert(key.clone(), token.clone());
        inner.by_token.insert(token.clone(), key);
        token
    }

    pub fn resolve(&self, token: &str) -> Option<PathBuf> {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let resolved = inner.by_token.get(token).cloned()?;
        inner.order.retain(|t| t != token);
        inner.order.push_back(token.to_string());
        Some(resolved)
    }
}

fn mix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

pub fn read_text_preview(registry: &MediaRegistry, token: &str) -> Result<TextPreview, String> {
    let path = registry.resolve(token).ok_or_else(|| "Media token is no longer active.".to_string())?;
    read_text_preview_path(&path)
}

pub fn read_text_preview_path(path: &Path) -> Result<TextPreview, String> {
    let mut file = File::open(path).map_err(|e| format!("Could not open file: {e}"))?;
    let mut buf = vec![0u8; MAX_TEXT_BYTES + 1];
    let mut read_len = 0usize;
    while read_len < buf.len() {
        let n = file.read(&mut buf[read_len..]).map_err(|e| format!("Could not read file: {e}"))?;
        if n == 0 {
            break;
        }
        read_len += n;
    }
    let byte_truncated = read_len > MAX_TEXT_BYTES;
    let slice = &buf[..read_len.min(MAX_TEXT_BYTES)];
    let raw = String::from_utf8_lossy(slice);
    let mut lines = Vec::new();
    let mut line_truncated = false;
    for (idx, line) in raw.lines().enumerate() {
        if idx >= MAX_TEXT_LINES {
            line_truncated = true;
            break;
        }
        lines.push(line);
    }
    Ok(TextPreview {
        text: lines.join("\n"),
        truncated: byte_truncated || line_truncated,
        line_count: lines.len(),
    })
}

pub fn handle_protocol_request(
    registry: &MediaRegistry,
    request: tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<Vec<u8>> {
    let uri = request.uri();
    let path_str = uri.path();
    let parts: Vec<&str> = path_str.trim_start_matches('/').split('/').collect();
    if parts.len() < 2 {
        return text_response(404, "not found");
    }
    let route = parts[0];
    let token = parts[1];
    let Some(file_path) = registry.resolve(token) else {
        return text_response(403, "forbidden");
    };
    if !file_path.is_file() {
        return text_response(404, "not found");
    }

    match route {
        "thumb" => {
            let size = parse_query_u32(uri.query(), "size").unwrap_or(240).clamp(32, 512);
            serve_thumbnail(&file_path, size)
        }
        "file" => serve_file(&file_path, request.headers().get("range").and_then(|v| v.to_str().ok())),
        _ => text_response(404, "not found"),
    }
}

fn parse_query_u32(query: Option<&str>, key: &str) -> Option<u32> {
    query?.split('&').find_map(|pair| {
        let (k, v) = pair.split_once('=')?;
        (k == key).then(|| v.parse::<u32>().ok()).flatten()
    })
}

fn serve_thumbnail(path: &Path, size: u32) -> tauri::http::Response<Vec<u8>> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase();

    if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp") {
        if let Ok(img) = image::open(path) {
            let thumb = img.thumbnail(size, size);
            let mut out = std::io::Cursor::new(Vec::new());
            if thumb.write_to(&mut out, ImageFormat::Jpeg).is_ok() {
                return binary_response(200, "image/jpeg", out.into_inner());
            }
        }
    }

    #[cfg(target_os = "macos")]
    if matches!(ext.as_str(), "heic" | "heif" | "tiff" | "tif" | "pdf") {
        if let Some(bytes) = render_macos_sips_jpeg(path, size) {
            return binary_response(200, "image/jpeg", bytes);
        }
    }

    text_response(404, "no thumbnail")
}

#[cfg(target_os = "macos")]
fn render_macos_sips_jpeg(path: &Path, size: u32) -> Option<Vec<u8>> {
    static TEMP_SEQ: AtomicU64 = AtomicU64::new(1);
    struct TempFileGuard(PathBuf);
    impl Drop for TempFileGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let tmp = std::env::temp_dir().join(format!(
        "findex-thumb-{}-{}.jpg",
        std::process::id(),
        TEMP_SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let _guard = TempFileGuard(tmp.clone());
    let mut child = std::process::Command::new("/usr/bin/sips")
        .args(["-Z", &size.to_string(), "-s", "format", "jpeg"])
        .arg(path)
        .arg("--out")
        .arg(&tmp)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let started = std::time::Instant::now();
    let timeout = std::time::Duration::from_secs(5);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if started.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    };
    if !status.success() {
        return None;
    }
    std::fs::read(&tmp).ok().filter(|bytes| !bytes.is_empty())
}

fn serve_file(path: &Path, range_header: Option<&str>) -> tauri::http::Response<Vec<u8>> {
    let Ok(mut file) = File::open(path) else {
        return text_response(404, "not found");
    };
    let Ok(meta) = file.metadata() else {
        return text_response(404, "not found");
    };
    let total = meta.len();
    let mime = mime_for_path(path);

    if let Some((start, end)) = range_header.and_then(|h| parse_range(h, total)) {
        let len = end.saturating_sub(start) + 1;
        let capped_len = len.min(8 * 1024 * 1024) as usize;
        let actual_end = start + capped_len as u64 - 1;
        let mut buf = vec![0u8; capped_len];
        if file.seek(SeekFrom::Start(start)).is_err() {
            return text_response(500, "seek failed");
        }
        let mut read_total = 0usize;
        while read_total < capped_len {
            match file.read(&mut buf[read_total..]) {
                Ok(0) => break,
                Ok(n) => read_total += n,
                Err(_) => return text_response(500, "read failed"),
            }
        }
        buf.truncate(read_total);
        let actual_end = if read_total > 0 {
            start + read_total as u64 - 1
        } else {
            actual_end
        };
        return tauri::http::Response::builder()
            .status(206)
            .header("Content-Type", mime)
            .header("Access-Control-Allow-Origin", "*")
            .header("Accept-Ranges", "bytes")
            .header("Content-Range", format!("bytes {start}-{actual_end}/{total}"))
            .header("Content-Length", buf.len().to_string())
            .body(buf)
            .unwrap_or_else(|_| text_response(500, "response error"));
    }

    // Cap full non-range reads to 32 MiB to prevent accidental multi-GB OOMs inside WebView.
    let mut buf = Vec::with_capacity((total as usize).min(1024 * 1024));
    if (&mut file).take(32 * 1024 * 1024).read_to_end(&mut buf).is_err() {
        return text_response(500, "read failed");
    }
    tauri::http::Response::builder()
        .status(200)
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", "*")
        .header("Accept-Ranges", "bytes")
        .header("Content-Length", buf.len().to_string())
        .body(buf)
        .unwrap_or_else(|_| text_response(500, "response error"))
}

fn parse_range(header: &str, total: u64) -> Option<(u64, u64)> {
    if total == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    let first = spec.split(',').next()?.trim();
    let (start_str, end_str) = first.split_once('-')?;
    if start_str.is_empty() {
        let suffix = end_str.parse::<u64>().ok()?.min(total);
        if suffix == 0 {
            return None;
        }
        return Some((total - suffix, total - 1));
    }
    let start = start_str.parse::<u64>().ok()?;
    if start >= total {
        return None;
    }
    let end = if end_str.is_empty() {
        total - 1
    } else {
        end_str.parse::<u64>().ok()?.min(total - 1)
    };
    (start <= end).then_some((start, end))
}

pub fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "pdf" => "application/pdf",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "m4a" => "audio/mp4",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "opus" => "audio/opus",
        "txt" | "md" | "rs" | "ts" | "tsx" | "js" | "json" | "swift" | "py" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

fn text_response(status: u16, msg: &str) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(status)
        .header("Content-Type", "text/plain; charset=utf-8")
        .header("Access-Control-Allow-Origin", "*")
        .body(msg.as_bytes().to_vec())
        .unwrap()
}

fn binary_response(status: u16, mime: &str, bytes: Vec<u8>) -> tauri::http::Response<Vec<u8>> {
    tauri::http::Response::builder()
        .status(status)
        .header("Content-Type", mime)
        .header("Access-Control-Allow-Origin", "*")
        .header("Cache-Control", "private, max-age=300")
        .body(bytes)
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mint_is_stable_and_evicts_past_capacity() {
        let reg = MediaRegistry::new();
        let dir = std::env::temp_dir().join(format!("findex-media-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let first_file = dir.join("f0.txt");
        std::fs::write(&first_file, "hello\nworld").unwrap();

        let t0 = reg.mint(&first_file);
        assert_eq!(t0, reg.mint(&first_file));
        assert!(reg.resolve(&t0).is_some());

        for i in 1..=MAX_TOKENS {
            let p = dir.join(format!("f{i}.txt"));
            reg.mint(&p);
        }
        // First token should now be evicted once MAX_TOKENS additional entries arrived.
        assert!(reg.resolve(&t0).is_none());

        let preview = read_text_preview_path(&first_file).unwrap();
        assert_eq!(preview.text, "hello\nworld");
        assert!(!preview.truncated);

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn parses_http_byte_ranges() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_range("bytes=-100", 1000), Some((900, 999)));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("bytes=200-100", 1000), None);
    }
}
