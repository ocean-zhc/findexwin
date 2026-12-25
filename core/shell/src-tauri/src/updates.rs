//! Update check policy for Findex shell builds.
//! Automatic self-updates are disabled by default; users can optionally check `findexmac.com/api/config`
//! for newer releases matching their OS and CPU architecture.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::cmp::Ordering;
use std::time::Duration;
use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogKind};

pub const WEBSITE_ORIGIN: &str = "https://findexmac.com";
pub const WEBSITE_CONFIG_URL: &str = "https://findexmac.com/api/config";
#[cfg(all(target_os = "windows", target_arch = "aarch64"))]
pub const WEBSITE_DOWNLOAD_URL: &str = "https://findexmac.com/download/win-arm64";
#[cfg(all(target_os = "windows", not(target_arch = "aarch64")))]
pub const WEBSITE_DOWNLOAD_URL: &str = "https://findexmac.com/download/win-x64";
#[cfg(not(target_os = "windows"))]
pub const WEBSITE_DOWNLOAD_URL: &str = "https://findexmac.com/download/mac";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WebsiteUpdateStatus {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub download_url: String,
    pub download_filename: Option<String>,
    pub checked: bool,
    pub error: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WebsiteDownloadChannelPayload {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    download_url: Option<String>,
    #[serde(default)]
    filename: Option<String>,
    #[serde(default)]
    download_filename: Option<String>,
    #[serde(default)]
    available: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WebsiteDownloadsMapPayload {
    #[serde(default)]
    mac_arm64: Option<WebsiteDownloadChannelPayload>,
    #[serde(default)]
    win_x64: Option<WebsiteDownloadChannelPayload>,
    #[serde(default)]
    win_arm64: Option<WebsiteDownloadChannelPayload>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct WebsiteWindowsPayload {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    x64: Option<WebsiteDownloadChannelPayload>,
    #[serde(default)]
    arm64: Option<WebsiteDownloadChannelPayload>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebsiteConfigPayload {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    download_url: Option<String>,
    #[serde(default)]
    download_filename: Option<String>,
    #[serde(default)]
    downloads: Option<WebsiteDownloadsMapPayload>,
    #[serde(default)]
    windows: Option<WebsiteWindowsPayload>,
}

fn non_empty_trimmed(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn extract_platform_update(
    payload: &WebsiteConfigPayload,
    is_windows: bool,
    is_arm64: bool,
) -> (Option<String>, String, Option<String>, bool) {
    let channel = if is_windows {
        if is_arm64 {
            payload
                .downloads
                .as_ref()
                .and_then(|d| d.win_arm64.as_ref())
                .or_else(|| payload.windows.as_ref().and_then(|w| w.arm64.as_ref()))
        } else {
            payload
                .downloads
                .as_ref()
                .and_then(|d| d.win_x64.as_ref())
                .or_else(|| payload.windows.as_ref().and_then(|w| w.x64.as_ref()))
        }
    } else {
        payload.downloads.as_ref().and_then(|d| d.mac_arm64.as_ref())
    };

    let latest_version = channel
        .and_then(|c| non_empty_trimmed(c.version.as_deref()))
        .or_else(|| {
            if is_windows {
                payload
                    .windows
                    .as_ref()
                    .and_then(|w| non_empty_trimmed(w.version.as_deref()))
            } else {
                None
            }
        })
        .or_else(|| non_empty_trimmed(payload.version.as_deref()));

    let fallback_url = if is_windows {
        if is_arm64 {
            "https://findexmac.com/download/win-arm64"
        } else {
            "https://findexmac.com/download/win-x64"
        }
    } else {
        "https://findexmac.com/download/mac"
    };

    let raw_url = channel
        .and_then(|c| c.url.as_deref().or(c.download_url.as_deref()))
        .or_else(|| if is_windows { None } else { payload.download_url.as_deref() });
    let download_url = resolve_download_url_with_fallback(raw_url, fallback_url);

    let download_filename = channel
        .and_then(|c| non_empty_trimmed(c.filename.as_deref().or(c.download_filename.as_deref())))
        .or_else(|| {
            if is_windows {
                None
            } else {
                non_empty_trimmed(payload.download_filename.as_deref())
            }
        });

    let available = channel.and_then(|c| c.available).unwrap_or(!is_windows);
    (latest_version, download_url, download_filename, available)
}

#[derive(Default)]
pub struct Updates;

impl Updates {
    pub fn snapshot(&self) -> Value {
        Value::Null
    }

    pub fn menu_text(&self) -> Option<(String, bool)> {
        None
    }
}

pub fn installs_itself() -> bool {
    false
}

pub fn start(_app: &AppHandle) {}

pub async fn check(app: &AppHandle, asked: bool) {
    if asked {
        app.dialog()
            .message("Automatic self-updates are disabled in this Findex build. Check the website or GitHub Releases for new versions.")
            .title("Findex Updates")
            .kind(MessageDialogKind::Info)
            .show(|_| {});
    }
}

pub fn offer(_app: &AppHandle) {}

fn split_version(raw: &str) -> (Vec<u64>, Option<Vec<&str>>) {
    let trimmed = raw.trim();
    let no_v = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let no_build = no_v.split('+').next().unwrap_or(no_v);
    let (core, pre) = match no_build.split_once('-') {
        Some((c, p)) => (c, (!p.is_empty()).then_some(p)),
        None => (no_build, None),
    };
    let nums = core
        .split('.')
        .map(|part| part.trim().parse::<u64>().unwrap_or(0))
        .collect::<Vec<_>>();
    let pre_parts = pre.map(|p| p.split('.').collect::<Vec<_>>());
    (nums, pre_parts)
}

pub fn compare_versions(current: &str, latest: &str) -> Ordering {
    let (a_nums, a_pre) = split_version(current);
    let (b_nums, b_pre) = split_version(latest);
    let max_len = a_nums.len().max(b_nums.len());
    for i in 0..max_len {
        let a = *a_nums.get(i).unwrap_or(&0);
        let b = *b_nums.get(i).unwrap_or(&0);
        match a.cmp(&b) {
            Ordering::Equal => continue,
            ord => return ord,
        }
    }
    match (a_pre, b_pre) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(ap), Some(bp)) => {
            let max_pre = ap.len().max(bp.len());
            for i in 0..max_pre {
                match (ap.get(i), bp.get(i)) {
                    (None, Some(_)) => return Ordering::Less,
                    (Some(_), None) => return Ordering::Greater,
                    (Some(x), Some(y)) => {
                        let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
                            (Ok(xn), Ok(yn)) => xn.cmp(&yn),
                            (Ok(_), Err(_)) => Ordering::Less,
                            (Err(_), Ok(_)) => Ordering::Greater,
                            (Err(_), Err(_)) => x.cmp(y),
                        };
                        if ord != Ordering::Equal {
                            return ord;
                        }
                    }
                    (None, None) => break,
                }
            }
            Ordering::Equal
        }
    }
}

fn resolve_download_url_with_fallback(raw: Option<&str>, fallback: &str) -> String {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return fallback.to_string();
    };
    if trimmed.starts_with('/') && !trimmed.starts_with("//") {
        return format!("{WEBSITE_ORIGIN}{trimmed}");
    }
    if trimmed.starts_with(&format!("{WEBSITE_ORIGIN}/")) {
        return trimmed.to_string();
    }
    fallback.to_string()
}

pub fn resolve_download_url(raw: Option<&str>) -> String {
    resolve_download_url_with_fallback(raw, WEBSITE_DOWNLOAD_URL)
}

pub async fn check_website_update(current_version: &str) -> WebsiteUpdateStatus {
    let config_url = std::env::var("FINDEX_UPDATE_CONFIG_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| WEBSITE_CONFIG_URL.to_string());

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(8))
        .build()
    {
        Ok(c) => c,
        Err(err) => {
            return WebsiteUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: None,
                update_available: false,
                download_url: WEBSITE_DOWNLOAD_URL.to_string(),
                download_filename: None,
                checked: true,
                error: Some(err.to_string()),
            };
        }
    };

    let response = match client.get(&config_url).send().await {
        Ok(r) => r,
        Err(err) => {
            return WebsiteUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: None,
                update_available: false,
                download_url: WEBSITE_DOWNLOAD_URL.to_string(),
                download_filename: None,
                checked: true,
                error: Some(err.to_string()),
            };
        }
    };

    let response = match response.error_for_status() {
        Ok(r) => r,
        Err(err) => {
            return WebsiteUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: None,
                update_available: false,
                download_url: WEBSITE_DOWNLOAD_URL.to_string(),
                download_filename: None,
                checked: true,
                error: Some(err.to_string()),
            };
        }
    };

    let payload: WebsiteConfigPayload = match response.json().await {
        Ok(p) => p,
        Err(err) => {
            return WebsiteUpdateStatus {
                current_version: current_version.to_string(),
                latest_version: None,
                update_available: false,
                download_url: WEBSITE_DOWNLOAD_URL.to_string(),
                download_filename: None,
                checked: true,
                error: Some(err.to_string()),
            };
        }
    };

    let (latest_version, download_url, download_filename, available) = extract_platform_update(
        &payload,
        cfg!(target_os = "windows"),
        cfg!(target_arch = "aarch64"),
    );
    let update_available = available
        && latest_version
            .as_deref()
            .is_some_and(|latest| compare_versions(current_version, latest) == Ordering::Less);

    WebsiteUpdateStatus {
        current_version: current_version.to_string(),
        latest_version,
        update_available,
        download_url,
        download_filename,
        checked: true,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_updates_are_disabled_by_default() {
        let updates = Updates::default();
        assert_eq!(updates.snapshot(), Value::Null);
        assert_eq!(updates.menu_text(), None);
        assert!(!installs_itself());
    }

    #[test]
    fn compare_versions_handles_semver_and_prerelease() {
        assert_eq!(compare_versions("0.7.0", "0.7.1"), Ordering::Less);
        assert_eq!(compare_versions("0.9.9", "0.10.0"), Ordering::Less);
        assert_eq!(compare_versions("0.7.0-beta.3", "0.7.0"), Ordering::Less);
        assert_eq!(compare_versions("0.7.0", "v0.7.0"), Ordering::Equal);
        assert_eq!(compare_versions("0.7.1", "0.7.0"), Ordering::Greater);
        assert_eq!(compare_versions("0.7.0-beta.2", "0.7.0-beta.10"), Ordering::Less);
    }

    #[test]
    fn resolve_download_url_restricts_to_findex_origin() {
        assert_eq!(
            resolve_download_url(Some("/download/mac")),
            "https://findexmac.com/download/mac"
        );
        assert_eq!(
            resolve_download_url(Some("https://findexmac.com/downloads/Findex-0.7.1-arm64.dmg")),
            "https://findexmac.com/downloads/Findex-0.7.1-arm64.dmg"
        );
        assert_eq!(
            resolve_download_url(Some("https://evil.example/Findex.dmg")),
            WEBSITE_DOWNLOAD_URL
        );
        assert_eq!(
            resolve_download_url(Some("//evil.example/Findex.dmg")),
            WEBSITE_DOWNLOAD_URL
        );
        assert_eq!(
            resolve_download_url(Some("https://findexmac.com/download")),
            "https://findexmac.com/download"
        );
        assert_eq!(resolve_download_url(None), WEBSITE_DOWNLOAD_URL);
    }

    #[test]
    fn extract_platform_update_selects_windows_x64_and_arm64_channels() {
        let payload: WebsiteConfigPayload = serde_json::from_str(
            r#"{
              "version": "0.7.0",
              "downloadUrl": "/download/mac",
              "downloadFilename": "Findex-0.7.0-arm64.dmg",
              "downloads": {
                "macArm64": { "version": "0.7.0", "url": "/download/mac-arm64", "filename": "Findex-0.7.0-arm64.dmg", "available": true },
                "winX64": { "version": "0.7.1", "url": "/download/win-x64", "filename": "Findex_0.7.1_x64-setup.exe", "available": true },
                "winArm64": { "version": "0.7.1", "url": "/download/win-arm64", "filename": "Findex_0.7.1_arm64-setup.exe", "available": false }
              }
            }"#,
        )
        .expect("valid json");

        let (v_x64, url_x64, file_x64, avail_x64) = extract_platform_update(&payload, true, false);
        assert_eq!(v_x64.as_deref(), Some("0.7.1"));
        assert_eq!(url_x64, "https://findexmac.com/download/win-x64");
        assert_eq!(file_x64.as_deref(), Some("Findex_0.7.1_x64-setup.exe"));
        assert!(avail_x64);

        let (v_arm, url_arm, file_arm, avail_arm) = extract_platform_update(&payload, true, true);
        assert_eq!(v_arm.as_deref(), Some("0.7.1"));
        assert_eq!(url_arm, "https://findexmac.com/download/win-arm64");
        assert_eq!(file_arm.as_deref(), Some("Findex_0.7.1_arm64-setup.exe"));
        assert!(!avail_arm);

        let (v_mac, url_mac, file_mac, avail_mac) = extract_platform_update(&payload, false, true);
        assert_eq!(v_mac.as_deref(), Some("0.7.0"));
        assert_eq!(url_mac, "https://findexmac.com/download/mac-arm64");
        assert_eq!(file_mac.as_deref(), Some("Findex-0.7.0-arm64.dmg"));
        assert!(avail_mac);
    }
}
