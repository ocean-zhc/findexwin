//! Full-feature 3-day trial, HMAC-protected local license persistence, and Dodo Payments
//! activation / validation / deactivation (`https://test.dodopayments.com` by default, switchable
//! to `live` via `FINDEX_DODO_ENV=live`, or to a website proxy via `FINDEX_LICENSE_API_URL`).

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;

pub const TRIAL_DAYS: u64 = 3;
const TRIAL_SECS: u64 = TRIAL_DAYS * 86_400;
pub const OFFLINE_GRACE_DAYS: u64 = 30;
const OFFLINE_GRACE_SECS: u64 = OFFLINE_GRACE_DAYS * 86_400;
pub const DEFAULT_SEAT_LIMIT: u32 = 1;
#[cfg(target_os = "windows")]
pub const PURCHASE_URL: &str = "https://findexmac.com/win#pricing";
#[cfg(not(target_os = "windows"))]
pub const PURCHASE_URL: &str = "https://findexmac.com/#pricing";

fn resolve_purchase_url() -> String {
    std::env::var("FINDEX_PURCHASE_URL")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("FINDEX_PURCHASE_URL").map(str::to_string))
        .unwrap_or_else(|| PURCHASE_URL.to_string())
}

const DEFAULT_DODO_ENV: &str = "test";
const TEST_SINGLE_PRODUCT_ID: &str = "pdt_0Nu6j2owhrlcO8MotfptA";
const TEST_DUAL_PRODUCT_ID: &str = "pdt_0Nu6j2qizlBhiHt1fDU85";
const LIVE_SINGLE_PRODUCT_ID: &str = "pdt_0NuCQgJ4ErKcB8SkvBVYC";
const LIVE_DUAL_PRODUCT_ID: &str = "pdt_0NuCR8UUl1cM6nPctcNwQ";

#[derive(Clone, Debug, PartialEq, Eq)]
enum LicenseEndpoint {
    DodoDirect { env: String, base_url: String },
    Proxy { env: String, base_url: String },
}

impl LicenseEndpoint {
    fn from_env() -> Self {
        let env_name = resolve_dodo_env();
        let proxy_url = std::env::var("FINDEX_LICENSE_API_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| option_env!("FINDEX_LICENSE_API_URL").map(str::to_string))
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty());

        if let Some(base_url) = proxy_url {
            return LicenseEndpoint::Proxy {
                env: env_name,
                base_url,
            };
        }

        let base_url = if env_name == "live" {
            "https://live.dodopayments.com".to_string()
        } else {
            "https://test.dodopayments.com".to_string()
        };
        LicenseEndpoint::DodoDirect {
            env: env_name,
            base_url,
        }
    }

    fn env_name(&self) -> &str {
        match self {
            LicenseEndpoint::DodoDirect { env, .. } | LicenseEndpoint::Proxy { env, .. } => env,
        }
    }

    fn is_proxy(&self) -> bool {
        matches!(self, LicenseEndpoint::Proxy { .. })
    }

    fn activate_url(&self) -> String {
        match self {
            LicenseEndpoint::DodoDirect { base_url, .. } => {
                format!("{base_url}/licenses/activate")
            }
            LicenseEndpoint::Proxy { base_url, .. } => format!("{base_url}/activate"),
        }
    }

    fn validate_url(&self) -> String {
        match self {
            LicenseEndpoint::DodoDirect { base_url, .. } => {
                format!("{base_url}/licenses/validate")
            }
            LicenseEndpoint::Proxy { base_url, .. } => format!("{base_url}/validate"),
        }
    }

    fn deactivate_url(&self) -> String {
        match self {
            LicenseEndpoint::DodoDirect { base_url, .. } => {
                format!("{base_url}/licenses/deactivate")
            }
            LicenseEndpoint::Proxy { base_url, .. } => format!("{base_url}/deactivate"),
        }
    }
}

fn resolve_dodo_env() -> String {
    let raw = std::env::var("FINDEX_DODO_ENV")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("FINDEX_DODO_ENV").map(str::to_string))
        .unwrap_or_else(|| DEFAULT_DODO_ENV.to_string());
    if raw.trim().eq_ignore_ascii_case("live") || raw.trim().eq_ignore_ascii_case("live_mode") {
        "live".to_string()
    } else {
        "test".to_string()
    }
}

fn configured_business_id() -> Option<String> {
    std::env::var("FINDEX_DODO_BUSINESS_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("FINDEX_DODO_BUSINESS_ID").map(str::to_string))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn configured_product_ids() -> Option<Vec<String>> {
    let raw = std::env::var("FINDEX_DODO_PRODUCT_IDS")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("FINDEX_DODO_PRODUCT_IDS").map(str::to_string))?;
    let ids: Vec<String> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect();
    (!ids.is_empty()).then_some(ids)
}

pub fn is_allowed_merchant_with(
    env_name: &str,
    allowed_business_id: Option<&str>,
    allowed_products: Option<&[String]>,
    business_id: &str,
    product_id: &str,
) -> bool {
    if let Some(expected_biz) = allowed_business_id.filter(|s| !s.is_empty()) {
        if business_id != expected_biz {
            return false;
        }
    }
    if let Some(list) = allowed_products.filter(|l| !l.is_empty()) {
        return list.iter().any(|p| p == product_id);
    }
    if env_name == "test" {
        return product_id == TEST_SINGLE_PRODUCT_ID || product_id == TEST_DUAL_PRODUCT_ID;
    }
    if env_name == "live" {
        return product_id == LIVE_SINGLE_PRODUCT_ID || product_id == LIVE_DUAL_PRODUCT_ID;
    }
    false
}

fn is_allowed_merchant(env_name: &str, business_id: &str, product_id: &str) -> bool {
    let biz = configured_business_id();
    let products = configured_product_ids();
    is_allowed_merchant_with(
        env_name,
        biz.as_deref(),
        products.as_deref(),
        business_id,
        product_id,
    )
}

fn configured_dual_product_id() -> Option<String> {
    std::env::var("FINDEX_DODO_DUAL_PRODUCT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| option_env!("FINDEX_DODO_DUAL_PRODUCT_ID").map(str::to_string))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn seat_limit_for_product_with(product_id: &str, live_dual_product_id: Option<&str>) -> u32 {
    if product_id == TEST_DUAL_PRODUCT_ID
        || product_id == LIVE_DUAL_PRODUCT_ID
        || live_dual_product_id.is_some_and(|id| !id.is_empty() && id == product_id)
    {
        2
    } else {
        DEFAULT_SEAT_LIMIT
    }
}

pub fn seat_limit_for_product(product_id: &str) -> u32 {
    let live_dual = configured_dual_product_id();
    seat_limit_for_product_with(product_id, live_dual.as_deref())
}

pub fn mask_license_key(key: &str) -> String {
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••".to_string();
    }
    let prefix: String = chars[..4].iter().collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}-••••-{suffix}")
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ActivatedDeviceDto {
    pub instance_id: String,
    pub name: String,
    pub activated_at: String,
    pub is_current: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LicenseStatusDto {
    /// `"active"` | `"trial"` | `"expired"`
    pub state: String,
    pub unlocked: bool,
    pub environment: String,
    pub key: Option<String>,
    pub key_masked: Option<String>,
    pub product_name: Option<String>,
    pub customer_email: Option<String>,
    pub trial_days_total: u64,
    pub trial_ends_at: u64,
    pub trial_remaining_secs: u64,
    pub trial_days_remaining: u64,
    pub offline_grace: bool,
    pub activations_used: u32,
    pub activations_limit: u32,
    pub devices: Vec<ActivatedDeviceDto>,
    pub current_device_name: String,
    pub last_validated_at: Option<u64>,
    pub last_error: Option<String>,
    pub purchase_url: String,
    pub can_manage_remote_devices: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct StoredDevice {
    instance_id: String,
    name: String,
    activated_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredActivation {
    key: String,
    instance_id: String,
    #[serde(default)]
    license_key_id: String,
    device_name: String,
    activated_at: String,
    last_validated_at: u64,
    #[serde(default)]
    business_id: String,
    #[serde(default)]
    product_id: String,
    #[serde(default)]
    product_name: String,
    #[serde(default)]
    customer_email: Option<String>,
    #[serde(default = "default_seat_limit")]
    activations_limit: u32,
    #[serde(default)]
    environment: String,
    #[serde(default)]
    remote_devices: Vec<StoredDevice>,
}

fn default_seat_limit() -> u32 {
    DEFAULT_SEAT_LIMIT
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LicenseStorePayload {
    trial_started_at: u64,
    last_seen_at: u64,
    active: Option<StoredActivation>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LicenseFile {
    payload: LicenseStorePayload,
    mac: String,
}

struct LicenseRuntime {
    payload: LicenseStorePayload,
    offline_grace: bool,
    last_error: Option<String>,
}

pub struct LicenseManager {
    path: PathBuf,
    endpoint: LicenseEndpoint,
    machine_hash: String,
    device_name: String,
    http: reqwest::Client,
    unlocked: Arc<AtomicBool>,
    runtime: Mutex<LicenseRuntime>,
}

#[derive(Deserialize)]
struct DodoActivateResponse {
    id: String,
    #[serde(default)]
    business_id: String,
    #[serde(default)]
    created_at: String,
    #[serde(default)]
    license_key_id: String,
    #[serde(default)]
    name: String,
    product: Option<DodoProductInfo>,
    customer: Option<DodoCustomerInfo>,
    #[serde(default, alias = "activationsLimit")]
    activations_limit: Option<u32>,
    #[serde(default)]
    devices: Option<Vec<StoredDevice>>,
}

#[derive(Deserialize)]
struct DodoProductInfo {
    #[serde(default)]
    product_id: String,
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct DodoCustomerInfo {
    #[serde(default)]
    email: Option<String>,
}

#[derive(Deserialize)]
struct DodoValidateResponse {
    valid: bool,
    #[serde(default, alias = "activationsLimit")]
    activations_limit: Option<u32>,
    #[serde(default)]
    devices: Option<Vec<StoredDevice>>,
}

impl LicenseManager {
    pub fn new(path: PathBuf) -> Arc<Self> {
        let endpoint = LicenseEndpoint::from_env();
        let (machine_hash, device_name) = resolve_machine_identity();
        let now = now_unix_secs();
        let (payload, mut last_error) = load_store(&path, &machine_hash, now);
        let debug_expired = debug_trial_expired();
        let computed = compute_status(
            &payload,
            &endpoint,
            &device_name,
            now,
            false,
            last_error.clone(),
            debug_expired,
        );
        if computed.state == "expired" && last_error.is_none() && payload.active.is_some() {
            last_error = Some("OFFLINE_GRACE_EXPIRED".to_string());
        }
        let unlocked = Arc::new(AtomicBool::new(computed.unlocked));
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Arc::new(Self {
            path,
            endpoint,
            machine_hash,
            device_name,
            http,
            unlocked,
            runtime: Mutex::new(LicenseRuntime {
                payload,
                offline_grace: false,
                last_error,
            }),
        })
    }

    pub fn unlocked_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.unlocked)
    }

    pub fn is_unlocked(&self) -> bool {
        let now = now_unix_secs();
        let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        if now > rt.payload.last_seen_at {
            rt.payload.last_seen_at = now;
        }
        let status = compute_status(
            &rt.payload,
            &self.endpoint,
            &self.device_name,
            now,
            rt.offline_grace,
            rt.last_error.clone(),
            debug_trial_expired(),
        );
        self.unlocked.store(status.unlocked, Ordering::SeqCst);
        status.unlocked
    }

    pub fn status(&self) -> LicenseStatusDto {
        let now = now_unix_secs();
        let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        if now > rt.payload.last_seen_at {
            rt.payload.last_seen_at = now;
        }
        let status = compute_status(
            &rt.payload,
            &self.endpoint,
            &self.device_name,
            now,
            rt.offline_grace,
            rt.last_error.clone(),
            debug_trial_expired(),
        );
        self.unlocked.store(status.unlocked, Ordering::SeqCst);
        status
    }

    pub async fn activate(&self, raw_key: String) -> Result<LicenseStatusDto, String> {
        let key = raw_key.trim().to_string();
        if key.is_empty() {
            return Err("INVALID_LICENSE_KEY".to_string());
        }

        let url = self.endpoint.activate_url();
        let body = serde_json::json!({
            "license_key": key,
            "name": self.device_name,
        });

        let response = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|err| format!("NETWORK_ERROR: {err}"))?;

        let status_code = response.status();
        if status_code.as_u16() == 422 {
            return Err("ACTIVATION_LIMIT_REACHED".to_string());
        }
        if matches!(status_code.as_u16(), 400 | 401 | 403 | 404) {
            return Err("INVALID_LICENSE_KEY".to_string());
        }
        if !status_code.is_success() {
            let text = response.text().await.unwrap_or_default();
            return Err(format!("SERVER_ERROR: HTTP {} {}", status_code.as_u16(), text.trim()));
        }

        let parsed: DodoActivateResponse = response
            .json()
            .await
            .map_err(|err| format!("SERVER_ERROR: {err}"))?;

        let product_id = parsed
            .product
            .as_ref()
            .map(|p| p.product_id.clone())
            .unwrap_or_default();
        let product_name = parsed
            .product
            .as_ref()
            .and_then(|p| p.name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "Findex Pro".to_string());

        if !is_allowed_merchant(self.endpoint.env_name(), &parsed.business_id, &product_id) {
            // Release the seat immediately so unrelated products aren't left consuming an activation.
            let _ = self
                .http
                .post(self.endpoint.deactivate_url())
                .header("Content-Type", "application/json")
                .json(&serde_json::json!({
                    "license_key": key,
                    "license_key_instance_id": parsed.id,
                }))
                .send()
                .await;
            return Err("WRONG_PRODUCT".to_string());
        }

        let now = now_unix_secs();
        let activated_at = if parsed.created_at.trim().is_empty() {
            format_unix_iso8601(now)
        } else {
            parsed.created_at
        };
        let device_name = if parsed.name.trim().is_empty() {
            self.device_name.clone()
        } else {
            parsed.name
        };
        let activations_limit = parsed
            .activations_limit
            .unwrap_or_else(|| seat_limit_for_product(&product_id))
            .max(1);

        let activation = StoredActivation {
            key,
            instance_id: parsed.id,
            license_key_id: parsed.license_key_id,
            device_name,
            activated_at,
            last_validated_at: now,
            business_id: parsed.business_id,
            product_id,
            product_name,
            customer_email: parsed.customer.and_then(|c| c.email),
            activations_limit,
            environment: self.endpoint.env_name().to_string(),
            remote_devices: parsed.devices.unwrap_or_default(),
        };

        let status = {
            let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
            rt.payload.last_seen_at = rt.payload.last_seen_at.max(now);
            rt.payload.active = Some(activation);
            rt.offline_grace = false;
            rt.last_error = None;
            let _ = save_store(&self.path, &self.machine_hash, &rt.payload);
            let status = compute_status(
                &rt.payload,
                &self.endpoint,
                &self.device_name,
                now,
                false,
                None,
                debug_trial_expired(),
            );
            self.unlocked.store(status.unlocked, Ordering::SeqCst);
            status
        };

        Ok(status)
    }

    pub async fn validate(&self) -> LicenseStatusDto {
        let (key, instance_id) = {
            let rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
            let Some(active) = &rt.payload.active else {
                return compute_status(
                    &rt.payload,
                    &self.endpoint,
                    &self.device_name,
                    now_unix_secs(),
                    rt.offline_grace,
                    rt.last_error.clone(),
                    debug_trial_expired(),
                );
            };
            (active.key.clone(), active.instance_id.clone())
        };

        let url = self.endpoint.validate_url();
        let res = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({
                "license_key": key,
                "license_key_instance_id": instance_id,
            }))
            .send()
            .await;

        let now = now_unix_secs();
        match res {
            Ok(resp) => {
                let code = resp.status().as_u16();
                if resp.status().is_success() {
                    if let Ok(parsed) = resp.json::<DodoValidateResponse>().await {
                        let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
                        rt.payload.last_seen_at = rt.payload.last_seen_at.max(now);
                        if parsed.valid {
                            if let Some(active) = rt.payload.active.as_mut() {
                                active.last_validated_at = now;
                                if let Some(limit) = parsed.activations_limit {
                                    active.activations_limit = limit.max(1);
                                }
                                if let Some(devices) = parsed.devices {
                                    active.remote_devices = devices;
                                }
                            }
                            rt.offline_grace = false;
                            rt.last_error = None;
                        } else {
                            // Explicit `valid: false` (refunded / revoked / deactivated remotely): fail closed.
                            rt.payload.active = None;
                            rt.offline_grace = false;
                            rt.last_error = Some("LICENSE_REVOKED".to_string());
                        }
                        let _ = save_store(&self.path, &self.machine_hash, &rt.payload);
                        let status = compute_status(
                            &rt.payload,
                            &self.endpoint,
                            &self.device_name,
                            now,
                            rt.offline_grace,
                            rt.last_error.clone(),
                            debug_trial_expired(),
                        );
                        self.unlocked.store(status.unlocked, Ordering::SeqCst);
                        return status;
                    }
                } else if matches!(code, 403 | 404 | 422) {
                    let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
                    rt.payload.last_seen_at = rt.payload.last_seen_at.max(now);
                    rt.payload.active = None;
                    rt.offline_grace = false;
                    rt.last_error = Some("LICENSE_REVOKED".to_string());
                    let _ = save_store(&self.path, &self.machine_hash, &rt.payload);
                    let status = compute_status(
                        &rt.payload,
                        &self.endpoint,
                        &self.device_name,
                        now,
                        false,
                        rt.last_error.clone(),
                        debug_trial_expired(),
                    );
                    self.unlocked.store(status.unlocked, Ordering::SeqCst);
                    return status;
                }
                // Transient 5xx / parse failure: keep current grace state instead of locking out a paying user.
                let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
                rt.offline_grace = true;
                let status = compute_status(
                    &rt.payload,
                    &self.endpoint,
                    &self.device_name,
                    now,
                    true,
                    rt.last_error.clone(),
                    debug_trial_expired(),
                );
                self.unlocked.store(status.unlocked, Ordering::SeqCst);
                status
            }
            Err(_) => {
                let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
                rt.payload.last_seen_at = rt.payload.last_seen_at.max(now);
                rt.offline_grace = true;
                let status = compute_status(
                    &rt.payload,
                    &self.endpoint,
                    &self.device_name,
                    now,
                    true,
                    rt.last_error.clone(),
                    debug_trial_expired(),
                );
                self.unlocked.store(status.unlocked, Ordering::SeqCst);
                status
            }
        }
    }

    pub async fn deactivate(&self, instance_id: Option<String>) -> Result<LicenseStatusDto, String> {
        let (key, current_instance_id, target_instance_id) = {
            let rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
            let Some(active) = &rt.payload.active else {
                return Ok(compute_status(
                    &rt.payload,
                    &self.endpoint,
                    &self.device_name,
                    now_unix_secs(),
                    false,
                    None,
                    debug_trial_expired(),
                ));
            };
            let target = instance_id
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| active.instance_id.clone());
            (active.key.clone(), active.instance_id.clone(), target)
        };

        let url = self.endpoint.deactivate_url();
        let response = self
            .http
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({
                "license_key": key,
                "license_key_instance_id": target_instance_id,
            }))
            .send()
            .await
            .map_err(|err| format!("NETWORK_ERROR: {err}"))?;

        let code = response.status().as_u16();
        if !(response.status().is_success() || code == 404 || code == 422) {
            let text = response.text().await.unwrap_or_default();
            return Err(format!("SERVER_ERROR: HTTP {} {}", code, text.trim()));
        }

        let now = now_unix_secs();
        let mut rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
        rt.payload.last_seen_at = rt.payload.last_seen_at.max(now);
        if target_instance_id == current_instance_id {
            rt.payload.active = None;
            rt.offline_grace = false;
            rt.last_error = None;
        } else if let Some(active) = rt.payload.active.as_mut() {
            active
                .remote_devices
                .retain(|d| d.instance_id != target_instance_id);
        }
        let _ = save_store(&self.path, &self.machine_hash, &rt.payload);
        let status = compute_status(
            &rt.payload,
            &self.endpoint,
            &self.device_name,
            now,
            rt.offline_grace,
            rt.last_error.clone(),
            debug_trial_expired(),
        );
        self.unlocked.store(status.unlocked, Ordering::SeqCst);
        Ok(status)
    }

    pub async fn deactivate_all(&self) -> Result<LicenseStatusDto, String> {
        let (remote_ids, current_id) = {
            let rt = self.runtime.lock().unwrap_or_else(|e| e.into_inner());
            let Some(active) = &rt.payload.active else {
                return Ok(self.status());
            };
            let remotes: Vec<String> = active
                .remote_devices
                .iter()
                .filter(|d| d.instance_id != active.instance_id)
                .map(|d| d.instance_id.clone())
                .collect();
            (remotes, active.instance_id.clone())
        };

        for id in remote_ids {
            self.deactivate(Some(id)).await?;
        }
        self.deactivate(Some(current_id)).await
    }
}

fn compute_status(
    payload: &LicenseStorePayload,
    endpoint: &LicenseEndpoint,
    current_device_name: &str,
    now: u64,
    offline_grace: bool,
    last_error: Option<String>,
    force_trial_expired: bool,
) -> LicenseStatusDto {
    let effective_now = now.max(payload.last_seen_at);
    let trial_ends_at = payload.trial_started_at.saturating_add(TRIAL_SECS);
    let trial_remaining_secs = if force_trial_expired {
        0
    } else {
        trial_ends_at.saturating_sub(effective_now)
    };
    let trial_days_remaining = if trial_remaining_secs == 0 {
        0
    } else {
        trial_remaining_secs.div_ceil(86_400)
    };

    if let Some(active) = &payload.active {
        let grace_elapsed = effective_now.saturating_sub(active.last_validated_at);
        let within_grace = grace_elapsed < OFFLINE_GRACE_SECS;
        if !offline_grace || within_grace {
            let mut devices = Vec::new();
            let mut saw_current = false;
            for d in &active.remote_devices {
                let is_current = d.instance_id == active.instance_id;
                if is_current {
                    saw_current = true;
                }
                devices.push(ActivatedDeviceDto {
                    instance_id: d.instance_id.clone(),
                    name: d.name.clone(),
                    activated_at: d.activated_at.clone(),
                    is_current,
                });
            }
            if !saw_current {
                devices.insert(
                    0,
                    ActivatedDeviceDto {
                        instance_id: active.instance_id.clone(),
                        name: active.device_name.clone(),
                        activated_at: active.activated_at.clone(),
                        is_current: true,
                    },
                );
            }
            let used = devices.len().max(1) as u32;
            let limit = active.activations_limit.max(used);

            return LicenseStatusDto {
                state: "active".to_string(),
                unlocked: true,
                environment: if active.environment.is_empty() {
                    endpoint.env_name().to_string()
                } else {
                    active.environment.clone()
                },
                key: Some(active.key.clone()),
                key_masked: Some(mask_license_key(&active.key)),
                product_name: Some(active.product_name.clone()),
                customer_email: active.customer_email.clone(),
                trial_days_total: TRIAL_DAYS,
                trial_ends_at,
                trial_remaining_secs,
                trial_days_remaining,
                offline_grace,
                activations_used: used,
                activations_limit: limit,
                devices,
                current_device_name: current_device_name.to_string(),
                last_validated_at: Some(active.last_validated_at),
                last_error,
                purchase_url: resolve_purchase_url(),
                can_manage_remote_devices: endpoint.is_proxy() && !active.remote_devices.is_empty(),
            };
        }
    }

    if trial_remaining_secs > 0 {
        return LicenseStatusDto {
            state: "trial".to_string(),
            unlocked: true,
            environment: endpoint.env_name().to_string(),
            key: None,
            key_masked: None,
            product_name: None,
            customer_email: None,
            trial_days_total: TRIAL_DAYS,
            trial_ends_at,
            trial_remaining_secs,
            trial_days_remaining,
            offline_grace: false,
            activations_used: 0,
            activations_limit: DEFAULT_SEAT_LIMIT,
            devices: Vec::new(),
            current_device_name: current_device_name.to_string(),
            last_validated_at: None,
            last_error,
            purchase_url: resolve_purchase_url(),
            can_manage_remote_devices: endpoint.is_proxy(),
        };
    }

    let err = if payload.active.is_some() && last_error.is_none() {
        Some("OFFLINE_GRACE_EXPIRED".to_string())
    } else {
        last_error
    };

    LicenseStatusDto {
        state: "expired".to_string(),
        unlocked: false,
        environment: endpoint.env_name().to_string(),
        key: None,
        key_masked: None,
        product_name: None,
        customer_email: None,
        trial_days_total: TRIAL_DAYS,
        trial_ends_at,
        trial_remaining_secs: 0,
        trial_days_remaining: 0,
        offline_grace,
        activations_used: 0,
        activations_limit: DEFAULT_SEAT_LIMIT,
        devices: Vec::new(),
        current_device_name: current_device_name.to_string(),
        last_validated_at: payload.active.as_ref().map(|a| a.last_validated_at),
        last_error: err,
        purchase_url: resolve_purchase_url(),
        can_manage_remote_devices: endpoint.is_proxy(),
    }
}

fn hmac_key_bytes(machine_hash: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"findex-license-hmac-v1:");
    hasher.update(machine_hash.as_bytes());
    hasher.finalize().into()
}

fn compute_mac(machine_hash: &str, payload: &LicenseStorePayload) -> String {
    let bytes = serde_json::to_vec(payload).unwrap_or_default();
    let key = hmac_key_bytes(machine_hash);
    let mut mac = HmacSha256::new_from_slice(&key).expect("HMAC accepts 32-byte key");
    mac.update(&bytes);
    BASE64.encode(mac.finalize().into_bytes())
}

fn verify_mac(machine_hash: &str, payload: &LicenseStorePayload, provided_b64: &str) -> bool {
    let Ok(provided) = BASE64.decode(provided_b64.trim()) else {
        return false;
    };
    let bytes = serde_json::to_vec(payload).unwrap_or_default();
    let key = hmac_key_bytes(machine_hash);
    let mut mac = HmacSha256::new_from_slice(&key).expect("HMAC accepts 32-byte key");
    mac.update(&bytes);
    mac.verify_slice(&provided).is_ok()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TrialAnchor {
    trial_started_at: u64,
    last_seen_at: u64,
    mac: String,
}

fn compute_trial_anchor_mac(machine_hash: &str, trial_started_at: u64, last_seen_at: u64) -> String {
    let key = hmac_key_bytes(machine_hash);
    let mut mac = HmacSha256::new_from_slice(&key).expect("HMAC accepts 32-byte key");
    mac.update(b"findex-trial-anchor-v1:");
    mac.update(&trial_started_at.to_le_bytes());
    mac.update(&last_seen_at.to_le_bytes());
    BASE64.encode(mac.finalize().into_bytes())
}

fn verify_trial_anchor(machine_hash: &str, anchor: &TrialAnchor) -> bool {
    if anchor.trial_started_at == 0 {
        return false;
    }
    let Ok(provided) = BASE64.decode(anchor.mac.trim()) else {
        return false;
    };
    let key = hmac_key_bytes(machine_hash);
    let mut mac = HmacSha256::new_from_slice(&key).expect("HMAC accepts 32-byte key");
    mac.update(b"findex-trial-anchor-v1:");
    mac.update(&anchor.trial_started_at.to_le_bytes());
    mac.update(&anchor.last_seen_at.to_le_bytes());
    mac.verify_slice(&provided).is_ok()
}

#[cfg(windows)]
fn read_trial_anchor(machine_hash: &str) -> Option<(u64, u64)> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, REG_SZ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    let subkey: Vec<u16> = OsStr::new(r"Software\Findex")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let value_name: Vec<u16> = OsStr::new("TrialAnchor")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut hkey: HKEY = std::ptr::null_mut();
    let rc = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) };
    if rc != 0 {
        return None;
    }
    let mut kind = 0u32;
    let mut buf = [0u16; 512];
    let mut bytes = (buf.len() * 2) as u32;
    let rc = unsafe {
        RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut kind,
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    unsafe { RegCloseKey(hkey) };
    if rc != 0 || kind != REG_SZ {
        return None;
    }
    let len = (bytes as usize / 2).min(buf.len());
    let trimmed_len = buf[..len].iter().position(|&c| c == 0).unwrap_or(len);
    let raw = String::from_utf16_lossy(&buf[..trimmed_len]);
    let parsed: TrialAnchor = serde_json::from_str(raw.trim()).ok()?;
    verify_trial_anchor(machine_hash, &parsed).then_some((parsed.trial_started_at, parsed.last_seen_at))
}

#[cfg(not(windows))]
fn read_trial_anchor(_machine_hash: &str) -> Option<(u64, u64)> {
    None
}

#[cfg(windows)]
fn write_trial_anchor(machine_hash: &str, trial_started_at: u64, last_seen_at: u64) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW,
        RegSetValueExW,
    };

    if trial_started_at == 0 {
        return;
    }
    let anchor = TrialAnchor {
        trial_started_at,
        last_seen_at,
        mac: compute_trial_anchor_mac(machine_hash, trial_started_at, last_seen_at),
    };
    let Ok(json) = serde_json::to_string(&anchor) else {
        return;
    };
    let subkey: Vec<u16> = OsStr::new(r"Software\Findex")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let value_name: Vec<u16> = OsStr::new("TrialAnchor")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let value_wide: Vec<u16> = OsStr::new(&json)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut hkey: HKEY = std::ptr::null_mut();
    let rc = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            std::ptr::null(),
            &mut hkey,
            std::ptr::null_mut(),
        )
    };
    if rc != 0 {
        return;
    }
    unsafe {
        let _ = RegSetValueExW(
            hkey,
            value_name.as_ptr(),
            0,
            REG_SZ,
            value_wide.as_ptr().cast(),
            (value_wide.len() * 2) as u32,
        );
        RegCloseKey(hkey);
    }
}

#[cfg(not(windows))]
fn write_trial_anchor(_machine_hash: &str, _trial_started_at: u64, _last_seen_at: u64) {}

fn load_store(path: &Path, machine_hash: &str, now: u64) -> (LicenseStorePayload, Option<String>) {
    let anchor = if cfg!(test) {
        None
    } else {
        read_trial_anchor(machine_hash)
    };
    let (payload, err) = load_store_with_anchor(path, machine_hash, now, anchor);
    if !cfg!(test) {
        write_trial_anchor(machine_hash, payload.trial_started_at, payload.last_seen_at);
    }
    (payload, err)
}

fn load_store_with_anchor(
    path: &Path,
    machine_hash: &str,
    now: u64,
    anchor: Option<(u64, u64)>,
) -> (LicenseStorePayload, Option<String>) {
    let apply_anchor = |payload: &mut LicenseStorePayload| -> bool {
        let mut changed = false;
        if let Some((a_start, a_seen)) = anchor {
            if a_start > 0 && (payload.trial_started_at == 0 || a_start < payload.trial_started_at) {
                payload.trial_started_at = a_start;
                changed = true;
            }
            if a_seen > payload.last_seen_at {
                payload.last_seen_at = a_seen;
                changed = true;
            }
        }
        if payload.trial_started_at == 0 {
            payload.trial_started_at = now;
            changed = true;
        }
        if now > payload.last_seen_at {
            payload.last_seen_at = now;
            changed = true;
        }
        changed
    };

    let Ok(raw) = std::fs::read_to_string(path) else {
        let mut fresh = LicenseStorePayload {
            trial_started_at: now,
            last_seen_at: now,
            active: None,
        };
        apply_anchor(&mut fresh);
        let _ = save_store(path, machine_hash, &fresh);
        return (fresh, None);
    };

    if let Ok(file) = serde_json::from_str::<LicenseFile>(&raw) {
        if verify_mac(machine_hash, &file.payload, &file.mac) {
            let mut payload = file.payload;
            if apply_anchor(&mut payload) {
                let _ = save_store(path, machine_hash, &payload);
            }
            return (payload, None);
        }
        // Signature mismatch (tampered or copied from another device): fail closed on active seat,
        // keep any earlier `trial_started_at` so tampering cannot reset the 3-day trial.
        let preserved_trial = file.payload.trial_started_at.min(now);
        let preserved_seen = file.payload.last_seen_at.max(now);
        let mut sanitized = LicenseStorePayload {
            trial_started_at: if preserved_trial == 0 { now } else { preserved_trial },
            last_seen_at: preserved_seen,
            active: None,
        };
        apply_anchor(&mut sanitized);
        let _ = save_store(path, machine_hash, &sanitized);
        let err = file.payload.active.is_some().then(|| "LICENSE_TAMPERED".to_string());
        return (sanitized, err);
    }

    let mut fallback = LicenseStorePayload {
        trial_started_at: now,
        last_seen_at: now,
        active: None,
    };
    apply_anchor(&mut fallback);
    let _ = save_store(path, machine_hash, &fallback);
    (fallback, None)
}

fn save_store(path: &Path, machine_hash: &str, payload: &LicenseStorePayload) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let file = LicenseFile {
        payload: payload.clone(),
        mac: compute_mac(machine_hash, payload),
    };
    let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    if !cfg!(test) {
        write_trial_anchor(machine_hash, payload.trial_started_at, payload.last_seen_at);
    }
    Ok(())
}

fn resolve_machine_identity() -> (String, String) {
    let default_host = if cfg!(windows) { "This PC" } else { "This Mac" };
    let raw_uuid = read_platform_uuid().unwrap_or_else(|| {
        let host = read_local_hostname().unwrap_or_else(|| default_host.to_string());
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_else(|_| "user".to_string());
        format!("{host}:{user}")
    });
    let mut hasher = Sha256::new();
    hasher.update(b"findex-license-machine-v1:");
    hasher.update(raw_uuid.trim().as_bytes());
    let digest = hasher.finalize();
    let hex = to_hex(&digest);
    let short_id = &hex[..8];
    let host = read_local_hostname().unwrap_or_else(|| default_host.to_string());
    let device_name = format!("{host} ({short_id})");
    (hex, device_name)
}

fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(target_os = "macos")]
fn read_platform_uuid() -> Option<String> {
    let output = std::process::Command::new("/usr/sbin/ioreg")
        .args(["-rd1", "-c", "IOPlatformExpertDevice"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        if line.contains("\"IOPlatformUUID\"") {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() >= 4 && !parts[3].trim().is_empty() {
                return Some(parts[3].trim().to_string());
            }
        }
    }
    None
}

#[cfg(windows)]
fn read_platform_uuid() -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_SZ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW,
    };

    let subkey: Vec<u16> = OsStr::new(r"SOFTWARE\Microsoft\Cryptography")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let value_name: Vec<u16> = OsStr::new("MachineGuid")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut hkey: HKEY = std::ptr::null_mut();
    let rc = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey.as_ptr(), 0, KEY_READ | KEY_WOW64_64KEY, &mut hkey) };
    if rc != 0 {
        return None;
    }
    let mut kind = 0u32;
    let mut buf = [0u16; 128];
    let mut bytes = (buf.len() * 2) as u32;
    let rc = unsafe { RegQueryValueExW(hkey, value_name.as_ptr(), std::ptr::null_mut(), &mut kind, buf.as_mut_ptr().cast(), &mut bytes) };
    unsafe { RegCloseKey(hkey) };
    if rc != 0 || kind != REG_SZ {
        return None;
    }
    let len = (bytes as usize / 2).min(buf.len());
    let trimmed_len = buf[..len].iter().position(|&c| c == 0).unwrap_or(len);
    let guid = String::from_utf16_lossy(&buf[..trimmed_len]).trim().to_string();
    (!guid.is_empty()).then_some(guid)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn read_platform_uuid() -> Option<String> {
    std::fs::read_to_string("/etc/machine-id")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(target_os = "macos")]
fn read_local_hostname() -> Option<String> {
    let output = std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "LocalHostName"])
        .output()
        .ok();
    if let Some(out) = output.filter(|o| o.status.success()) {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() {
            return Some(s);
        }
    }
    std::env::var("HOSTNAME")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(not(target_os = "macos"))]
fn read_local_hostname() -> Option<String> {
    std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn debug_trial_expired() -> bool {
    std::env::var("FINDEX_DEBUG_TRIAL_EXPIRED")
        .ok()
        .is_some_and(|v| matches!(v.trim(), "1" | "true" | "yes"))
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Howard Hinnant's civil-from-days conversion for formatting UTC ISO-8601 strings without chrono.
fn format_unix_iso8601(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3600;
    let min = (sod % 3600) / 60;
    let sec = sod % 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_endpoint() -> LicenseEndpoint {
        LicenseEndpoint::DodoDirect {
            env: "test".to_string(),
            base_url: "https://test.dodopayments.com".to_string(),
        }
    }

    fn sample_activation(last_validated_at: u64) -> StoredActivation {
        StoredActivation {
            key: "ee376c53-cd88-4f8b-9270-fbe501e18dca".to_string(),
            instance_id: "lki_test_1".to_string(),
            license_key_id: "lk_test_1".to_string(),
            device_name: "MacBook-Pro (0123abcd)".to_string(),
            activated_at: "2026-12-16T01:45:00Z".to_string(),
            last_validated_at,
            business_id: "bus_123".to_string(),
            product_id: TEST_SINGLE_PRODUCT_ID.to_string(),
            product_name: "Findex Single Mac".to_string(),
            customer_email: Some("user@example.com".to_string()),
            activations_limit: 1,
            environment: "test".to_string(),
            remote_devices: Vec::new(),
        }
    }

    #[test]
    fn trial_starts_at_3_days_and_expires_cleanly() {
        let ep = test_endpoint();
        let start = 1_765_840_000;
        let payload = LicenseStorePayload {
            trial_started_at: start,
            last_seen_at: start,
            active: None,
        };

        let day0 = compute_status(&payload, &ep, "Mac (aaaa1111)", start, false, None, false);
        assert_eq!(day0.state, "trial");
        assert!(day0.unlocked);
        assert_eq!(day0.trial_days_total, 3);
        assert_eq!(day0.trial_days_remaining, 3);
        assert_eq!(day0.purchase_url, PURCHASE_URL);

        let day2 = compute_status(&payload, &ep, "Mac (aaaa1111)", start + 2 * 86_400 + 60, false, None, false);
        assert_eq!(day2.state, "trial");
        assert!(day2.unlocked);
        assert_eq!(day2.trial_days_remaining, 1);

        let expired = compute_status(&payload, &ep, "Mac (aaaa1111)", start + 3 * 86_400, false, None, false);
        assert_eq!(expired.state, "expired");
        assert!(!expired.unlocked);
        assert_eq!(expired.trial_remaining_secs, 0);

        let forced = compute_status(&payload, &ep, "Mac (aaaa1111)", start, false, None, true);
        assert_eq!(forced.state, "expired");
        assert!(!forced.unlocked);
    }

    #[test]
    fn clock_rollback_cannot_extend_trial_or_grace() {
        let ep = test_endpoint();
        let start = 1_765_840_000;
        let trial_payload = LicenseStorePayload {
            trial_started_at: start,
            last_seen_at: start + 4 * 86_400,
            active: None,
        };
        let s = compute_status(&trial_payload, &ep, "Mac (aaaa1111)", start + 10, false, None, false);
        assert_eq!(s.state, "expired");
        assert!(!s.unlocked);

        let active_payload = LicenseStorePayload {
            trial_started_at: start,
            last_seen_at: start + 31 * 86_400,
            active: Some(sample_activation(start)),
        };
        let offline = compute_status(&active_payload, &ep, "Mac (aaaa1111)", start + 10, true, None, false);
        assert_eq!(offline.state, "expired");
        assert!(!offline.unlocked);
    }

    #[test]
    fn hmac_tamper_and_cross_machine_copy_fail_closed() {
        let dir = std::env::temp_dir().join(format!("findex-license-test-{}", now_unix_secs()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("license.json");
        let machine_a = "aaaa1111bbbb2222cccc3333dddd4444";
        let machine_b = "eeee5555ffff66660000777711118888";
        let now = 1_765_840_000;
        let payload = LicenseStorePayload {
            trial_started_at: now - 10 * 86_400,
            last_seen_at: now,
            active: Some(sample_activation(now)),
        };
        save_store(&path, machine_a, &payload).unwrap();

        let (same_ok, err_ok) = load_store(&path, machine_a, now);
        assert!(same_ok.active.is_some());
        assert!(err_ok.is_none());

        let (other_mac, err_other) = load_store(&path, machine_b, now);
        assert!(other_mac.active.is_none());
        assert_eq!(err_other.as_deref(), Some("LICENSE_TAMPERED"));
        assert_eq!(other_mac.trial_started_at, now - 10 * 86_400);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn offline_grace_allows_30_days_then_fails_closed() {
        let ep = test_endpoint();
        let start = 1_765_840_000;
        let payload = LicenseStorePayload {
            trial_started_at: start - 10 * 86_400,
            last_seen_at: start,
            active: Some(sample_activation(start)),
        };

        let day29 = compute_status(&payload, &ep, "Mac (aaaa1111)", start + 29 * 86_400, true, None, false);
        assert_eq!(day29.state, "active");
        assert!(day29.unlocked);
        assert!(day29.offline_grace);

        let day31 = compute_status(&payload, &ep, "Mac (aaaa1111)", start + 31 * 86_400, true, None, false);
        assert_eq!(day31.state, "expired");
        assert!(!day31.unlocked);
        assert_eq!(day31.last_error.as_deref(), Some("OFFLINE_GRACE_EXPIRED"));
    }

    #[test]
    fn merchant_and_product_whitelist_enforcement() {
        assert!(is_allowed_merchant_with("test", None, None, "bus_x", TEST_SINGLE_PRODUCT_ID));
        assert!(is_allowed_merchant_with("test", None, None, "bus_x", TEST_DUAL_PRODUCT_ID));
        assert!(!is_allowed_merchant_with("test", None, None, "bus_x", "pdt_someone_else"));
        assert!(!is_allowed_merchant_with("test", Some("bus_mine"), None, "bus_other", TEST_SINGLE_PRODUCT_ID));
        let custom = vec!["pdt_live_single".to_string()];
        assert!(is_allowed_merchant_with("live", Some("bus_mine"), Some(&custom), "bus_mine", "pdt_live_single"));
        assert!(!is_allowed_merchant_with("live", Some("bus_mine"), Some(&custom), "bus_mine", TEST_SINGLE_PRODUCT_ID));
        assert!(is_allowed_merchant_with("live", None, None, "bus_x", LIVE_SINGLE_PRODUCT_ID));
        assert!(is_allowed_merchant_with("live", None, None, "bus_x", LIVE_DUAL_PRODUCT_ID));
        assert!(!is_allowed_merchant_with("live", None, None, "bus_x", TEST_SINGLE_PRODUCT_ID));
        assert!(!is_allowed_merchant_with("live", None, None, "bus_x", "pdt_someone_else"));
    }

    #[test]
    fn seat_limit_maps_single_and_dual_products() {
        assert_eq!(seat_limit_for_product(TEST_SINGLE_PRODUCT_ID), 1);
        assert_eq!(seat_limit_for_product(TEST_DUAL_PRODUCT_ID), 2);
        assert_eq!(seat_limit_for_product(LIVE_SINGLE_PRODUCT_ID), 1);
        assert_eq!(seat_limit_for_product(LIVE_DUAL_PRODUCT_ID), 2);
        assert_eq!(seat_limit_for_product("pdt_unknown"), 1);
    }

    #[test]
    fn live_dual_product_id_grants_two_seats() {
        assert_eq!(seat_limit_for_product_with("pdt_live_dual_1", Some("pdt_live_dual_1")), 2);
        assert_eq!(seat_limit_for_product_with("pdt_live_single_1", Some("pdt_live_dual_1")), 1);
        assert_eq!(seat_limit_for_product_with(TEST_DUAL_PRODUCT_ID, Some("pdt_live_dual_1")), 2);
    }

    #[test]
    fn mask_license_key_preserves_prefix_and_suffix() {
        assert_eq!(mask_license_key("ee376c53-cd88-4f8b-9270-fbe501e18dca"), "ee37-••••-8dca");
        assert_eq!(mask_license_key("short"), "••••");
        assert_eq!(mask_license_key(""), "");
    }

    #[test]
    fn trial_anchor_prevents_reset_on_missing_or_corrupt_license_file() {
        let dir = std::env::temp_dir().join(format!("findex-anchor-test-{}", now_unix_secs()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("license.json");
        let machine = "11112222333344445555666677778888";
        let orig_start = 1_765_840_000;
        let later = orig_start + 2 * 86_400;

        // Deleting license.json must restore the earlier trial_started_at from the anchor.
        let (restored, err) = load_store_with_anchor(&path, machine, later, Some((orig_start, later - 100)));
        assert!(err.is_none());
        assert_eq!(restored.trial_started_at, orig_start);
        assert_eq!(restored.last_seen_at, later);

        // Corrupting license.json into invalid JSON must also keep the anchor instead of resetting.
        std::fs::write(&path, b"{not valid json").unwrap();
        let (after_corrupt, _) = load_store_with_anchor(&path, machine, later + 60, Some((orig_start, later)));
        assert_eq!(after_corrupt.trial_started_at, orig_start);
        assert_eq!(after_corrupt.last_seen_at, later + 60);

        // Trial anchor HMAC rejects tampering or another machine's identity.
        let valid_anchor = TrialAnchor {
            trial_started_at: orig_start,
            last_seen_at: later,
            mac: compute_trial_anchor_mac(machine, orig_start, later),
        };
        assert!(verify_trial_anchor(machine, &valid_anchor));
        assert!(!verify_trial_anchor("99998888777766665555444433332222", &valid_anchor));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
