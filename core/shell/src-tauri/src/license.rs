//! Findex for Windows is 100% free and open source (MIT License).
//! Paid licensing, trials, and remote activation endpoints are permanently locked closed.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub const PAID_LICENSING_ENABLED: bool = false;
pub const TRIAL_DAYS: u64 = 0;
pub const OFFLINE_GRACE_DAYS: u64 = 0;
pub const DEFAULT_SEAT_LIMIT: u32 = 0;
pub const OPEN_SOURCE_URL: &str = if cfg!(target_os = "windows") {
    "https://github.com/ocean-zhc/findexwin"
} else {
    "https://github.com/ocean-zhc/findexmac"
};
pub const WEBSITE_URL: &str = if cfg!(target_os = "windows") {
    "https://findexmac.com/win"
} else {
    "https://findexmac.com/"
};
pub const PURCHASE_URL: &str = OPEN_SOURCE_URL;
pub const OPEN_SOURCE_CLOSED_ERROR: &str =
    "OPEN_SOURCE_FREE: Paid licensing is closed; Findex is free and open source under the MIT License.";

pub fn is_allowed_merchant_with(
    _env_name: &str,
    _allowed_business_id: Option<&str>,
    _allowed_products: Option<&[String]>,
    _business_id: &str,
    _product_id: &str,
) -> bool {
    false
}

pub fn seat_limit_for_product_with(_product_id: &str, _live_dual_product_id: Option<&str>) -> u32 {
    0
}

pub fn seat_limit_for_product(_product_id: &str) -> u32 {
    0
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
    /// Always `"active"` in free open-source builds.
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

pub struct LicenseManager {
    device_name: String,
    unlocked: Arc<AtomicBool>,
}

fn resolve_device_name() -> String {
    std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Local Device".to_string())
}

impl LicenseManager {
    pub fn new(_path: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            device_name: resolve_device_name(),
            unlocked: Arc::new(AtomicBool::new(true)),
        })
    }

    pub fn unlocked_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.unlocked)
    }

    pub fn is_unlocked(&self) -> bool {
        true
    }

    pub fn status(&self) -> LicenseStatusDto {
        LicenseStatusDto {
            state: "active".to_string(),
            unlocked: true,
            environment: "open_source".to_string(),
            key: None,
            key_masked: None,
            product_name: Some("Findex Open Source (MIT)".to_string()),
            customer_email: None,
            trial_days_total: 0,
            trial_ends_at: 0,
            trial_remaining_secs: 0,
            trial_days_remaining: 0,
            offline_grace: false,
            activations_used: 0,
            activations_limit: 0,
            devices: Vec::new(),
            current_device_name: self.device_name.clone(),
            last_validated_at: None,
            last_error: None,
            purchase_url: OPEN_SOURCE_URL.to_string(),
            can_manage_remote_devices: false,
        }
    }

    pub async fn activate(&self, _raw_key: String) -> Result<LicenseStatusDto, String> {
        Err(OPEN_SOURCE_CLOSED_ERROR.to_string())
    }

    pub async fn validate(&self) -> LicenseStatusDto {
        self.status()
    }

    pub async fn deactivate(&self, _instance_id: Option<String>) -> Result<LicenseStatusDto, String> {
        Err(OPEN_SOURCE_CLOSED_ERROR.to_string())
    }

    pub async fn deactivate_all(&self) -> Result<LicenseStatusDto, String> {
        Err(OPEN_SOURCE_CLOSED_ERROR.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    fn block_on_ready<F: Future>(fut: F) -> F::Output {
        fn noop_clone(p: *const ()) -> RawWaker {
            RawWaker::new(p, &VTABLE)
        }
        fn noop(_: *const ()) {}
        static VTABLE: RawWakerVTable = RawWakerVTable::new(noop_clone, noop, noop, noop);
        let raw = RawWaker::new(std::ptr::null(), &VTABLE);
        let waker = unsafe { Waker::from_raw(raw) };
        let mut cx = Context::from_waker(&waker);
        let mut pinned = Pin::from(Box::new(fut));
        match pinned.as_mut().poll(&mut cx) {
            Poll::Ready(out) => out,
            Poll::Pending => panic!("open-source license method unexpectedly yielded Pending"),
        }
    }

    #[test]
    fn open_source_mode_is_permanently_unlocked() {
        assert!(!PAID_LICENSING_ENABLED);
        let bogus_path = std::env::temp_dir().join("findex-open-source-must-not-exist.json");
        let _ = std::fs::remove_file(&bogus_path);
        let mgr = LicenseManager::new(bogus_path.clone());
        assert!(mgr.is_unlocked());
        assert!(!bogus_path.exists());

        let status = mgr.status();
        assert_eq!(status.state, "active");
        assert!(status.unlocked);
        assert_eq!(status.environment, "open_source");
        assert_eq!(status.product_name.as_deref(), Some("Findex Open Source (MIT)"));
        assert_eq!(status.trial_days_total, 0);
        assert_eq!(status.trial_remaining_secs, 0);
        assert_eq!(status.activations_used, 0);
        assert_eq!(status.activations_limit, 0);
        assert!(status.devices.is_empty());
        assert_eq!(status.last_error, None);
        assert_eq!(status.purchase_url, OPEN_SOURCE_URL);
        assert!(!is_allowed_merchant_with("live", None, None, "biz", "pdt"));
    }

    #[test]
    fn paid_activation_and_deactivation_are_closed() {
        let mgr = LicenseManager::new(PathBuf::from("unused.json"));
        let act_err = block_on_ready(mgr.activate("ANY-KEY".to_string())).unwrap_err();
        assert!(act_err.starts_with("OPEN_SOURCE_FREE"));

        let deact_err = block_on_ready(mgr.deactivate(Some("inst_1".to_string()))).unwrap_err();
        assert!(deact_err.starts_with("OPEN_SOURCE_FREE"));

        let deact_all_err = block_on_ready(mgr.deactivate_all()).unwrap_err();
        assert!(deact_all_err.starts_with("OPEN_SOURCE_FREE"));

        let validated = block_on_ready(mgr.validate());
        assert_eq!(validated.state, "active");
        assert!(validated.unlocked);
        assert_eq!(validated.environment, "open_source");
    }
}
