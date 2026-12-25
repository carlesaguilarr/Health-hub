//! Platform bridge:
//! - On Android: talks to `com.example.androidapp.MainActivity` via JNI (Health Connect, BLE scan,
//!   system clipboard, and safe-area window insets).
//! - On Desktop: provides realistic demo data and simulated S400 BLE packets for testing.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};

use chrono::{Duration, Local, NaiveDate};
use serde::Deserialize;

use crate::model::{
    DayMetrics, MeasurementSource, ScaleMeasurement, SleepSession, SleepStage, StageKind,
};
use crate::store::{HealthImport, Store};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/carlesaguilarr/Health-hub/releases/latest";
pub const GITHUB_RELEASES_URL: &str = "https://github.com/carlesaguilarr/Health-hub/releases";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    pub tag_name: String,
    pub version: String,
    pub name: String,
    pub body: String,
    pub html_url: String,
    pub apk_download_url: Option<String>,
    pub published_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    UpToDate {
        current: String,
        latest: String,
        html_url: String,
    },
    UpdateAvailable {
        current: String,
        release: ReleaseInfo,
    },
    NoReleasesYet {
        current: String,
        releases_url: String,
    },
}

pub fn parse_semver(s: &str) -> Option<(u32, u32, u32)> {
    let clean = s.trim().trim_start_matches(['v', 'V']);
    let core = clean.split(['-', '+']).next()?.trim();
    if core.is_empty() {
        return None;
    }
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u32>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u32>().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer_version(latest: &str, current: &str) -> bool {
    match (parse_semver(latest), parse_semver(current)) {
        (Some(l), Some(c)) => l > c,
        _ => {
            let l = latest.trim().trim_start_matches(['v', 'V']);
            let c = current.trim().trim_start_matches(['v', 'V']);
            !l.is_empty() && l != c
        }
    }
}

pub fn parse_github_release_json(
    raw: &str,
    current_version: &str,
) -> Result<UpdateCheckOutcome, String> {
    #[derive(Deserialize)]
    struct GhAsset {
        #[serde(default)]
        name: String,
        #[serde(default)]
        browser_download_url: String,
    }
    #[derive(Deserialize)]
    struct GhRelease {
        #[serde(default)]
        __status: Option<u16>,
        #[serde(default)]
        __error: Option<String>,
        #[serde(default)]
        tag_name: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        body: String,
        #[serde(default)]
        html_url: String,
        #[serde(default)]
        published_at: String,
        #[serde(default)]
        assets: Vec<GhAsset>,
    }

    let parsed: GhRelease =
        serde_json::from_str(raw).map_err(|e| format!("Invalid GitHub response: {e}"))?;

    if let Some(err) = parsed.__error {
        return Err(err);
    }
    if parsed.__status == Some(404) {
        return Ok(UpdateCheckOutcome::NoReleasesYet {
            current: current_version.to_string(),
            releases_url: GITHUB_RELEASES_URL.to_string(),
        });
    }
    if parsed.tag_name.trim().is_empty() {
        return Err("GitHub release metadata missing tag_name".to_string());
    }

    let version = parsed
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();
    let html_url = if parsed.html_url.trim().is_empty() {
        GITHUB_RELEASES_URL.to_string()
    } else {
        parsed.html_url
    };
    let apk_download_url = parsed
        .assets
        .into_iter()
        .find(|a| {
            a.name.to_ascii_lowercase().ends_with(".apk")
                && a.browser_download_url.starts_with("https://")
        })
        .map(|a| a.browser_download_url);

    if is_newer_version(&version, current_version) {
        Ok(UpdateCheckOutcome::UpdateAvailable {
            current: current_version.to_string(),
            release: ReleaseInfo {
                tag_name: parsed.tag_name,
                version,
                name: parsed.name,
                body: parsed.body,
                html_url,
                apk_download_url,
                published_at: parsed.published_at,
            },
        })
    } else {
        Ok(UpdateCheckOutcome::UpToDate {
            current: current_version.to_string(),
            latest: version,
            html_url,
        })
    }
}

#[derive(Debug, Clone)]
pub struct BleRawAdvertisement {
    pub mac: String,
    pub rssi: i32,
    pub data_hex: String,
    pub time_ms: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardTarget {
    Bindkey,
    ScaleMac,
}

#[derive(Debug)]
pub enum PlatformEvent {
    Status(String),
    HealthData(Result<HealthImport, String>),
    BleAdvertisements(Vec<BleRawAdvertisement>),
    PermissionsStatus {
        health_granted: bool,
        ble_granted: bool,
        hc_available: bool,
    },
    SafeInsets {
        top: f32,
        bottom: f32,
    },
    ClipboardPasted {
        target: ClipboardTarget,
        text: String,
    },
    UpdateChecked(Result<UpdateCheckOutcome, String>),
}

pub struct PlatformBridge {
    tx: Sender<PlatformEvent>,
    rx: Receiver<PlatformEvent>,
    pub scanning: bool,
}

impl Default for PlatformBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl PlatformBridge {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            scanning: false,
        }
    }

    pub fn poll(&self) -> Vec<PlatformEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    pub fn storage_path() -> PathBuf {
        #[cfg(target_os = "android")]
        {
            if let Some(dir) = android_impl::files_dir() {
                return dir.join("health_hub_store.json");
            }
            PathBuf::from("/data/data/com.example.androidapp/files/health_hub_store.json")
        }
        #[cfg(not(target_os = "android"))]
        {
            let base = std::env::var_os("LOCALAPPDATA")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("."));
            base.join("HealthHub").join("health_hub_store.json")
        }
    }

    pub fn query_safe_insets(&self) {
        #[cfg(target_os = "android")]
        {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                if let Ok(ev) = android_impl::query_safe_insets() {
                    let _ = tx.send(ev);
                }
            });
        }
    }

    pub fn paste_from_system(&self, target: ClipboardTarget) {
        #[cfg(target_os = "android")]
        {
            let tx = self.tx.clone();
            std::thread::spawn(move || match android_impl::call_string("getClipboardText") {
                Ok(text) => {
                    let _ = tx.send(PlatformEvent::ClipboardPasted { target, text });
                }
                Err(e) => {
                    let _ = tx.send(PlatformEvent::Status(format!("Clipboard error: {e}")));
                }
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = target;
            let _ = self.tx.send(PlatformEvent::Status(
                "On desktop, press Ctrl+V inside the text box (or click Paste on Android)."
                    .to_string(),
            ));
        }
    }

    pub fn copy_to_system(&self, text: String) {
        #[cfg(target_os = "android")]
        {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                match android_impl::call_with_string("setClipboardText", &text) {
                    Ok(()) => {
                        let _ = tx.send(PlatformEvent::Status(
                            "Copied to Android clipboard.".to_string(),
                        ));
                    }
                    Err(e) => {
                        let _ = tx.send(PlatformEvent::Status(format!("Copy failed: {e}")));
                    }
                }
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = text;
        }
    }

    pub fn export_json(&self, filename: String, json: String) {
        let tx = self.tx.clone();
        #[cfg(target_os = "android")]
        {
            std::thread::spawn(move || match android_impl::export_json(&filename, &json) {
                Ok(msg) if msg == "OK" => {
                    let _ = tx.send(PlatformEvent::Status(format!("Ready to share {filename}")));
                }
                Ok(msg) => {
                    let _ = tx.send(PlatformEvent::Status(format!("Export failed: {msg}")));
                }
                Err(e) => {
                    let _ = tx.send(PlatformEvent::Status(format!("Export failed: {e}")));
                }
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            std::thread::spawn(move || {
                let storage = Self::storage_path();
                let dir = storage.parent().unwrap_or_else(|| std::path::Path::new("."));
                let out_path = dir.join(&filename);
                let res = std::fs::create_dir_all(dir)
                    .and_then(|()| std::fs::write(&out_path, json));
                match res {
                    Ok(()) => {
                        let _ = tx.send(PlatformEvent::Status(format!(
                            "Exported JSON to {}",
                            out_path.display()
                        )));
                    }
                    Err(e) => {
                        let _ = tx.send(PlatformEvent::Status(format!("Export failed: {e}")));
                    }
                }
            });
        }
    }

    pub fn refresh_widgets(&self) {
        #[cfg(target_os = "android")]
        {
            std::thread::spawn(|| {
                let _ = android_impl::call_void("refreshWidgets");
            });
        }
    }

    pub fn request_permissions(&self) {
        #[cfg(target_os = "android")]
        {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                match android_impl::call_void("requestPermissions") {
                    Ok(()) => {
                        let _ = tx.send(PlatformEvent::Status(
                            "Opened permissions screen…".to_string(),
                        ));
                    }
                    Err(e) => {
                        let _ = tx.send(PlatformEvent::Status(format!(
                            "Permission request error: {e}"
                        )));
                    }
                }
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = self.tx.send(PlatformEvent::PermissionsStatus {
                health_granted: true,
                ble_granted: true,
                hc_available: true,
            });
            let _ = self.tx.send(PlatformEvent::Status(
                "Desktop mode: permissions simulated as granted.".to_string(),
            ));
        }
    }

    pub fn check_permissions(&self) {
        #[cfg(target_os = "android")]
        {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                if let Ok(val) = android_impl::check_permissions_json() {
                    let _ = tx.send(val);
                }
                if let Ok(insets) = android_impl::query_safe_insets() {
                    let _ = tx.send(insets);
                }
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = self.tx.send(PlatformEvent::PermissionsStatus {
                health_granted: true,
                ble_granted: true,
                hc_available: true,
            });
        }
    }

    pub fn sync_health_connect(&self, days_back: i64) {
        let tx = self.tx.clone();
        #[cfg(target_os = "android")]
        {
            std::thread::spawn(move || {
                let _ = tx.send(PlatformEvent::Status(format!(
                    "Reading last {days_back} days from Health Connect…"
                )));
                let now_ms = Local::now().timestamp_millis();
                let start_ms = now_ms - days_back * 86_400_000;
                let res = android_impl::read_health_json(start_ms, now_ms).and_then(|json| {
                    serde_json::from_str::<HealthImport>(&json)
                        .map_err(|e| format!("JSON parse error: {e}"))
                });
                let _ = tx.send(PlatformEvent::HealthData(res));
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = days_back;
            let _ = tx.send(PlatformEvent::Status(
                "Desktop mode: use 'Load Demo Data' to populate sample Fitbit Air + S400 data."
                    .to_string(),
            ));
        }
    }

    pub fn set_ble_scanning(&mut self, enable: bool) {
        self.set_ble_scanning_inner(enable, true);
    }

    /// Stops BLE scanning without emitting a status message that would overwrite a weigh-in banner.
    pub fn stop_ble_scanning_quiet(&mut self) {
        if self.scanning {
            self.set_ble_scanning_inner(false, false);
        }
    }

    fn set_ble_scanning_inner(&mut self, enable: bool, emit_status: bool) {
        self.scanning = enable;
        #[cfg(target_os = "android")]
        {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                let method = if enable {
                    "startScaleScan"
                } else {
                    "stopScaleScan"
                };
                match android_impl::call_void(method) {
                    Ok(()) => {
                        if emit_status {
                            let msg = if enable {
                                "Scanning for Xiaomi S400 — step on the scale barefoot."
                            } else {
                                "BLE scan stopped."
                            };
                            let _ = tx.send(PlatformEvent::Status(msg.to_string()));
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(PlatformEvent::Status(format!("BLE scan error: {e}")));
                    }
                }
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            if emit_status {
                let msg = if enable {
                    "Desktop mode: BLE scan active. Tap 'Simulate S400' to test."
                } else {
                    "BLE scan stopped."
                };
                let _ = self.tx.send(PlatformEvent::Status(msg.to_string()));
            }
        }
    }

    pub fn poll_ble_packets(&self) {
        if self.scanning {
            #[cfg(target_os = "android")]
            {
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    if let Ok(ads) = android_impl::poll_ble_events() {
                        if !ads.is_empty() {
                            let _ = tx.send(PlatformEvent::BleAdvertisements(ads));
                        }
                    }
                });
            }
        }
    }

    /// Feeds real S400 test vectors through the BLE pipeline so the user can test
    /// MiBeacon AES-CCM decryption + dual-packet assembly on desktop or phone.
    pub fn simulate_s400_broadcast(&self) -> (&'static str, &'static str) {
        const MAC: &str = "8C:D0:B2:F6:BE:EF";
        const KEY: &str = "0728974d657a4b60964c1b1677f35f7c";
        const PKT1_HEX: &str = "4859d53b0abc078ff2348c844138e930220000009e538599";
        const PKT2_HEX: &str = "4859d53b0bd6ef0b25db72785e7e2f46d6000000d8642df6";

        let now = Local::now().timestamp_millis();
        let _ = self.tx.send(PlatformEvent::BleAdvertisements(vec![
            BleRawAdvertisement {
                mac: MAC.to_string(),
                rssi: -58,
                data_hex: PKT1_HEX.to_string(),
                time_ms: now,
            },
            BleRawAdvertisement {
                mac: MAC.to_string(),
                rssi: -59,
                data_hex: PKT2_HEX.to_string(),
                time_ms: now + 400,
            },
        ]));
        (MAC, KEY)
    }

    pub fn check_for_updates(&self) {
        let tx = self.tx.clone();
        #[cfg(target_os = "android")]
        {
            std::thread::spawn(move || {
                let res = android_impl::call_string("fetchLatestReleaseJson")
                    .and_then(|json| parse_github_release_json(&json, APP_VERSION));
                let _ = tx.send(PlatformEvent::UpdateChecked(res));
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            std::thread::spawn(move || {
                let res = desktop_fetch_latest_release();
                let _ = tx.send(PlatformEvent::UpdateChecked(res));
            });
        }
    }

    pub fn open_url(&self, url: String) {
        if !url.starts_with("https://") {
            let _ = self.tx.send(PlatformEvent::Status(
                "Blocked non-HTTPS URL.".to_string(),
            ));
            return;
        }
        #[cfg(target_os = "android")]
        {
            let tx = self.tx.clone();
            std::thread::spawn(move || {
                if let Err(e) = android_impl::call_with_string("openUrl", &url) {
                    let _ = tx.send(PlatformEvent::Status(format!("Could not open URL: {e}")));
                }
            });
        }
        #[cfg(not(target_os = "android"))]
        {
            std::thread::spawn(move || {
                #[cfg(target_os = "windows")]
                let _ = std::process::Command::new("cmd")
                    .args(["/C", "start", "", &url])
                    .spawn();
                #[cfg(target_os = "macos")]
                let _ = std::process::Command::new("open").arg(&url).spawn();
                #[cfg(all(unix, not(target_os = "macos")))]
                let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
            });
        }
    }
}

#[cfg(not(target_os = "android"))]
fn desktop_fetch_latest_release() -> Result<UpdateCheckOutcome, String> {
    let out = std::process::Command::new("curl")
        .args([
            "-sSL",
            "--max-time",
            "8",
            "-w",
            "\n%{http_code}",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: HealthHub-Desktop",
            GITHUB_LATEST_RELEASE_API,
        ])
        .output()
        .map_err(|e| format!("Failed to invoke curl: {e}"))?;

    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Network request failed: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut lines = stdout.rsplitn(2, '\n');
    let code_str = lines.next().unwrap_or("").trim();
    let body = lines.next().unwrap_or("");
    let code = code_str.parse::<u16>().unwrap_or(0);

    if code == 404 {
        return Ok(UpdateCheckOutcome::NoReleasesYet {
            current: APP_VERSION.to_string(),
            releases_url: GITHUB_RELEASES_URL.to_string(),
        });
    }
    if !(200..300).contains(&code) {
        return Err(format!("GitHub HTTP {code}"));
    }
    parse_github_release_json(body, APP_VERSION)
}

/// Commit a finished `S400Measurement` into `store_path` and return a JSON status payload
/// consumed by Android's `ScaleScanService` widget controller.
fn commit_widget_measurement(
    store_path: &std::path::Path,
    mac: Option<&str>,
    m: crate::mibeacon::S400Measurement,
) -> String {
    let mut store = Store::load(store_path);
    if let Some(slot) = store.settings.scale_profile_id {
        if slot != 0 && m.profile_id != slot {
            return serde_json::json!({
                "state": "ignored",
                "reason": format!("profile #{} filtered to #{slot}", m.profile_id),
            })
            .to_string();
        }
    }
    if store.settings.scale_mac.is_none() {
        if let Some(mac_str) = mac.filter(|s| !s.trim().is_empty()) {
            store.settings.scale_mac = Some(mac_str.to_string());
        }
    }

    let meas = ScaleMeasurement {
        time_ms: m.time_ms,
        weight_kg: m.weight_kg,
        impedance_low: m.impedance_low,
        impedance_high: m.impedance_high,
        heart_rate: m.heart_rate,
        profile_id: Some(m.profile_id),
        reported_body_fat: None,
        source: MeasurementSource::ScaleBle,
    };
    let profile = store.profile();
    let age = profile.age_on(Local::now().date_naive());
    let comp = crate::bodycomp::compute(&meas, &profile, age);
    store.add_measurement(meas);
    if let Err(e) = store.save() {
        return serde_json::json!({
            "state": "error",
            "message": format!("Save failed: {e}"),
        })
        .to_string();
    }

    serde_json::json!({
        "state": "saved",
        "weight_kg": m.weight_kg,
        "body_fat_pct": comp.body_fat_pct,
        "muscle_mass_kg": comp.muscle_mass_kg,
        "visceral_fat": comp.visceral_fat,
        "bmi": comp.bmi,
        "heart_rate": m.heart_rate,
    })
    .to_string()
}

/// Process a single raw `0xFE95` BLE advertisement for the Home Screen Scale Widget.
pub fn process_widget_packet_with_assembler(
    asm: &mut crate::mibeacon::S400Assembler,
    store_path: &std::path::Path,
    mac: &str,
    data_hex: &str,
    now_ms: i64,
) -> String {
    let store = Store::load(store_path);
    if let Some(filter_mac) = &store.settings.scale_mac {
        if !filter_mac.trim().is_empty() && !filter_mac.eq_ignore_ascii_case(mac) {
            return r#"{"state":"ignored"}"#.to_string();
        }
    }

    let Some(mac_bytes) = crate::mibeacon::parse_mac(mac) else {
        return r#"{"state":"ignored"}"#.to_string();
    };
    let Some(raw_bytes) = crate::mibeacon::parse_hex(data_hex) else {
        return r#"{"state":"ignored"}"#.to_string();
    };
    let has_mac_filter = store
        .settings
        .scale_mac
        .as_ref()
        .is_some_and(|s| !s.trim().is_empty());
    if !has_mac_filter && !crate::mibeacon::is_s400_frame(&raw_bytes) {
        return r#"{"state":"ignored"}"#.to_string();
    }

    let key = crate::mibeacon::parse_bindkey(&store.settings.bindkey);
    if key.is_none() {
        return serde_json::json!({
            "state": "error",
            "message": "Set 32-char bindkey in Settings",
        })
        .to_string();
    }

    if let Some(m) = asm.feed(mac_bytes, &raw_bytes, key.as_ref(), now_ms) {
        commit_widget_measurement(store_path, Some(mac), m)
    } else if let Some(w) = asm.pending_weight() {
        serde_json::json!({
            "state": "pending",
            "weight_kg": w,
            "mac": mac,
        })
        .to_string()
    } else if asm.decrypt_failures > 0 {
        serde_json::json!({
            "state": "error",
            "message": "Decrypt failed — check bindkey",
        })
        .to_string()
    } else {
        r#"{"state":"ignored"}"#.to_string()
    }
}

/// Flush any stale pending measurement (e.g. socks-only weigh-in) from the widget scanner.
pub fn flush_widget_stale_with_assembler(
    asm: &mut crate::mibeacon::S400Assembler,
    store_path: &std::path::Path,
    now_ms: i64,
) -> String {
    if let Some(m) = asm.flush_if_stale(now_ms) {
        commit_widget_measurement(store_path, None, m)
    } else {
        r#"{"state":"idle"}"#.to_string()
    }
}

/// Populate realistic 35-day Fitbit Air + Xiaomi S400 data so the user can immediately
/// explore all charts, metrics, and rule-based recommendations.
pub fn populate_demo_data(store: &mut Store) {
    let today: NaiveDate = Local::now().date_naive();
    if store.profile.is_none() {
        store.profile = Some(crate::model::UserProfile::default());
    }

    for i in (0..35).rev() {
        let d = today - Duration::days(i);
        let phase = (i as f64 * 0.7).sin();
        let weekend = matches!(
            chrono::Datelike::weekday(&d),
            chrono::Weekday::Sat | chrono::Weekday::Sun
        );
        let steps = (8_400.0 + phase * 2_400.0 + if weekend { 1_500.0 } else { 0.0 }) as u64;
        let distance_m = steps as f64 * 0.76;
        let active_kcal = steps as f64 * 0.045 + if i % 3 == 0 { 220.0 } else { 60.0 };
        let exercise_min = if i % 2 == 0 { 35.0 } else { 15.0 };
        let resting_hr = 58.0 - (35 - i) as f64 * 0.06 + (phase * 1.5);
        let hrv = 48.0 + (35 - i) as f64 * 0.15 - (phase * 4.0);

        store.days.insert(
            d,
            DayMetrics {
                date: d,
                steps: Some(steps),
                distance_m: Some(distance_m),
                active_kcal: Some(active_kcal),
                total_kcal: Some(1_720.0 + active_kcal),
                exercise_min: Some(exercise_min),
                avg_hr: Some(71.0 + phase * 3.0),
                min_hr: Some(50.0),
                max_hr: Some(142.0 + if i % 3 == 0 { 18.0 } else { 0.0 }),
                resting_hr: Some(resting_hr),
                hrv_rmssd: Some(hrv),
                spo2_avg: Some(96.8),
                spo2_min: Some(94.0),
                resp_rate: Some(14.6),
            },
        );

        if i > 0 {
            let sleep_min = 445.0 + phase * 35.0;
            let end_ms = d
                .and_hms_opt(7, 0, 0)
                .unwrap()
                .and_utc()
                .timestamp_millis();
            let start_ms = end_ms - (sleep_min as i64) * 60_000;
            let total_ms = end_ms - start_ms;
            let deep_ms = (total_ms as f64 * 0.18) as i64;
            let rem_ms = (total_ms as f64 * 0.22) as i64;
            let awake_ms = (total_ms as f64 * 0.06) as i64;
            let light_ms = total_ms - deep_ms - rem_ms - awake_ms;

            let s1 = start_ms + deep_ms;
            let s2 = s1 + light_ms;
            let s3 = s2 + rem_ms;

            let bedtime_min = 23 * 60 + ((phase * 20.0) as i32);
            if !store.sleep.iter().any(|s| s.date == d) {
                store.sleep.push(SleepSession {
                    start_ms,
                    end_ms,
                    date: d,
                    bedtime_min,
                    stages: vec![
                        SleepStage {
                            start_ms,
                            end_ms: s1,
                            kind: StageKind::Deep,
                        },
                        SleepStage {
                            start_ms: s1,
                            end_ms: s2,
                            kind: StageKind::Light,
                        },
                        SleepStage {
                            start_ms: s2,
                            end_ms: s3,
                            kind: StageKind::Rem,
                        },
                        SleepStage {
                            start_ms: s3,
                            end_ms,
                            kind: StageKind::Awake,
                        },
                    ],
                    source: "Google Fitbit Air (Demo)".to_string(),
                });
            }
        }

        if i % 3 == 0 {
            let t_ms = d
                .and_hms_opt(7, 15, 0)
                .unwrap()
                .and_utc()
                .timestamp_millis();
            let progress = (35 - i) as f32 / 35.0;
            let weight = 78.4 - progress * 1.6 + (phase as f32 * 0.2);
            let imp_low = 525.0 - progress * 12.0;
            let imp_high = 480.0 - progress * 10.0;
            store.add_measurement(ScaleMeasurement {
                time_ms: t_ms,
                weight_kg: (weight * 10.0).round() / 10.0,
                impedance_low: Some(imp_low),
                impedance_high: Some(imp_high),
                heart_rate: Some(64),
                profile_id: Some(1),
                reported_body_fat: None,
                source: MeasurementSource::ScaleBle,
            });
        }
    }
    store.sleep.sort_by_key(|s| s.start_ms);
    store.last_sync_ms = Some(Local::now().timestamp_millis());
}

#[cfg(target_os = "android")]
pub mod android_impl {
    use super::{BleRawAdvertisement, PlatformEvent};
    use jni::objects::{JObject, JString, JValue};
    use jni::JavaVM;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    static VM: OnceLock<JavaVM> = OnceLock::new();
    static ACTIVITY: OnceLock<jni::objects::GlobalRef> = OnceLock::new();
    static FILES_DIR: OnceLock<PathBuf> = OnceLock::new();

    pub fn init_from_android_app(app: &winit::platform::android::activity::AndroidApp) {
        unsafe {
            let vm_ptr = app.vm_as_ptr() as *mut jni::sys::JavaVM;
            if let Ok(vm) = JavaVM::from_raw(vm_ptr) {
                if let Ok(env) = vm.attach_current_thread() {
                    let act_obj = JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject);
                    if let Ok(gref) = env.new_global_ref(&act_obj) {
                        let _ = ACTIVITY.set(gref);
                    }
                }
                let _ = VM.set(vm);
            }
        }
        if let Some(p) = app.internal_data_path() {
            let _ = FILES_DIR.set(p);
        }
    }

    pub fn files_dir() -> Option<PathBuf> {
        FILES_DIR.get().cloned()
    }

    fn with_activity<F, R>(f: F) -> Result<R, String>
    where
        F: FnOnce(&mut jni::JNIEnv, &JObject) -> Result<R, String>,
    {
        let vm = VM.get().ok_or("JavaVM not initialized")?;
        let act = ACTIVITY.get().ok_or("Activity not initialized")?;
        let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
        f(&mut env, act.as_obj())
    }

    pub fn call_void(method: &str) -> Result<(), String> {
        with_activity(|env, act| {
            env.call_method(act, method, "()V", &[]).map_err(|e| {
                let _ = env.exception_clear();
                format!("{method} failed: {e}")
            })?;
            Ok(())
        })
    }

    pub fn call_with_string(method: &str, arg: &str) -> Result<(), String> {
        with_activity(|env, act| {
            let jarg = env.new_string(arg).map_err(|e| e.to_string())?;
            env.call_method(
                act,
                method,
                "(Ljava/lang/String;)V",
                &[JValue::Object(&JObject::from(jarg))],
            )
            .map_err(|e| {
                let _ = env.exception_clear();
                format!("{method} failed: {e}")
            })?;
            Ok(())
        })
    }

    pub fn call_string(method: &str) -> Result<String, String> {
        with_activity(|env, act| {
            let res = env
                .call_method(act, method, "()Ljava/lang/String;", &[])
                .map_err(|e| {
                    let _ = env.exception_clear();
                    format!("{method} failed: {e}")
                })?
                .l()
                .map_err(|e| e.to_string())?;
            let jstr = JString::from(res);
            let rust_str: String = env.get_string(&jstr).map_err(|e| e.to_string())?.into();
            Ok(rust_str)
        })
    }

    pub fn read_health_json(start_ms: i64, end_ms: i64) -> Result<String, String> {
        with_activity(|env, act| {
            let res = env
                .call_method(
                    act,
                    "readHealthJson",
                    "(JJ)Ljava/lang/String;",
                    &[JValue::Long(start_ms), JValue::Long(end_ms)],
                )
                .map_err(|e| {
                    let _ = env.exception_clear();
                    format!("readHealthJson failed: {e}")
                })?
                .l()
                .map_err(|e| e.to_string())?;
            let jstr = JString::from(res);
            let rust_str: String = env.get_string(&jstr).map_err(|e| e.to_string())?.into();
            Ok(rust_str)
        })
    }

    pub fn export_json(file_name: &str, json_content: &str) -> Result<String, String> {
        with_activity(|env, act| {
            let jname = env.new_string(file_name).map_err(|e| e.to_string())?;
            let jjson = env.new_string(json_content).map_err(|e| e.to_string())?;
            let res = env
                .call_method(
                    act,
                    "exportJsonFile",
                    "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                    &[
                        JValue::Object(&JObject::from(jname)),
                        JValue::Object(&JObject::from(jjson)),
                    ],
                )
                .map_err(|e| {
                    let _ = env.exception_clear();
                    format!("exportJsonFile failed: {e}")
                })?
                .l()
                .map_err(|e| e.to_string())?;
            let jstr = JString::from(res);
            let rust_str: String = env.get_string(&jstr).map_err(|e| e.to_string())?.into();
            Ok(rust_str)
        })
    }

    pub fn check_permissions_json() -> Result<PlatformEvent, String> {
        #[derive(serde::Deserialize)]
        struct PermResp {
            #[serde(default)]
            health_granted: bool,
            #[serde(default)]
            ble_granted: bool,
            #[serde(default)]
            hc_available: bool,
        }
        let s = call_string("getPermissionsStatusJson")?;
        let p: PermResp = serde_json::from_str(&s).map_err(|e| e.to_string())?;
        Ok(PlatformEvent::PermissionsStatus {
            health_granted: p.health_granted,
            ble_granted: p.ble_granted,
            hc_available: p.hc_available,
        })
    }

    pub fn query_safe_insets() -> Result<PlatformEvent, String> {
        #[derive(serde::Deserialize)]
        struct InsetsResp {
            #[serde(default)]
            top_dp: f32,
            #[serde(default)]
            bottom_dp: f32,
        }
        let s = call_string("getSafeInsetsJson")?;
        let r: InsetsResp = serde_json::from_str(&s).map_err(|e| e.to_string())?;
        Ok(PlatformEvent::SafeInsets {
            top: r.top_dp.max(44.0),
            bottom: r.bottom_dp.max(24.0),
        })
    }

    pub fn poll_ble_events() -> Result<Vec<BleRawAdvertisement>, String> {
        #[derive(serde::Deserialize)]
        struct RawAd {
            mac: String,
            rssi: i32,
            data_hex: String,
            time_ms: i64,
        }
        let s = call_string("pollBleEventsJson")?;
        if s.trim().is_empty() || s.trim() == "[]" {
            return Ok(vec![]);
        }
        let raw: Vec<RawAd> = serde_json::from_str(&s).map_err(|e| e.to_string())?;
        Ok(raw
            .into_iter()
            .map(|r| BleRawAdvertisement {
                mac: r.mac,
                rssi: r.rssi,
                data_hex: r.data_hex,
                time_ms: r.time_ms,
            })
            .collect())
    }

    static WIDGET_ASSEMBLER: OnceLock<std::sync::Mutex<crate::mibeacon::S400Assembler>> =
        OnceLock::new();

    fn widget_assembler() -> &'static std::sync::Mutex<crate::mibeacon::S400Assembler> {
        WIDGET_ASSEMBLER.get_or_init(|| {
            std::sync::Mutex::new(crate::mibeacon::S400Assembler::default())
        })
    }

    #[no_mangle]
    pub extern "system" fn Java_com_example_androidapp_ScaleScanService_nativeResetWidgetAssembler<
        'local,
    >(
        _env: jni::JNIEnv<'local>,
        _obj: JObject<'local>,
    ) {
        let mut guard = widget_assembler()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = crate::mibeacon::S400Assembler::default();
    }

    #[no_mangle]
    pub extern "system" fn Java_com_example_androidapp_ScaleScanService_nativeProcessWidgetBlePacket<
        'local,
    >(
        mut env: jni::JNIEnv<'local>,
        _obj: JObject<'local>,
        files_dir: JString<'local>,
        mac: JString<'local>,
        data_hex: JString<'local>,
        time_ms: jni::sys::jlong,
    ) -> jni::sys::jstring {
        let out = (|| -> Result<String, String> {
            let dir: String = env.get_string(&files_dir).map_err(|e| e.to_string())?.into();
            let mac_str: String = env.get_string(&mac).map_err(|e| e.to_string())?.into();
            let hex_str: String = env.get_string(&data_hex).map_err(|e| e.to_string())?.into();
            let store_path = PathBuf::from(dir).join("health_hub_store.json");
            let mut guard = widget_assembler()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            Ok(super::process_widget_packet_with_assembler(
                &mut guard,
                &store_path,
                &mac_str,
                &hex_str,
                time_ms,
            ))
        })()
        .unwrap_or_else(|e| {
            serde_json::json!({ "state": "error", "message": e }).to_string()
        });

        env.new_string(out)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut())
    }

    #[no_mangle]
    pub extern "system" fn Java_com_example_androidapp_ScaleScanService_nativeFlushWidgetAssembler<
        'local,
    >(
        mut env: jni::JNIEnv<'local>,
        _obj: JObject<'local>,
        files_dir: JString<'local>,
        now_ms: jni::sys::jlong,
    ) -> jni::sys::jstring {
        let out = (|| -> Result<String, String> {
            let dir: String = env.get_string(&files_dir).map_err(|e| e.to_string())?.into();
            let store_path = PathBuf::from(dir).join("health_hub_store.json");
            let mut guard = widget_assembler()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            Ok(super::flush_widget_stale_with_assembler(
                &mut guard,
                &store_path,
                now_ms,
            ))
        })()
        .unwrap_or_else(|e| {
            serde_json::json!({ "state": "error", "message": e }).to_string()
        });

        env.new_string(out)
            .map(|s| s.into_raw())
            .unwrap_or(std::ptr::null_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_semver_and_compare() {
        assert_eq!(parse_semver("v0.3.0"), Some((0, 3, 0)));
        assert_eq!(parse_semver("0.4.1-beta.2"), Some((0, 4, 1)));
        assert_eq!(parse_semver("V1.2"), Some((1, 2, 0)));
        assert_eq!(parse_semver("invalid"), None);

        assert!(is_newer_version("0.3.1", "0.3.0"));
        assert!(is_newer_version("v1.0.0", "0.9.9"));
        assert!(!is_newer_version("0.3.0", "0.3.0"));
        assert!(!is_newer_version("0.2.9", "0.3.0"));
    }

    #[test]
    fn parse_github_release_update_available() {
        let json = r#"{
            "tag_name": "v0.4.0",
            "name": "Health Hub v0.4.0",
            "body": "Wabi-Sabi polish",
            "html_url": "https://github.com/carlesaguilarr/Health-hub/releases/tag/v0.4.0",
            "published_at": "2026-12-20T10:00:00Z",
            "assets": [
                {
                    "name": "checksums.txt",
                    "browser_download_url": "https://github.com/carlesaguilarr/Health-hub/releases/download/v0.4.0/checksums.txt"
                },
                {
                    "name": "HealthHub-v0.4.0.apk",
                    "browser_download_url": "https://github.com/carlesaguilarr/Health-hub/releases/download/v0.4.0/HealthHub-v0.4.0.apk"
                }
            ]
        }"#;
        let out = parse_github_release_json(json, "0.3.0").unwrap();
        match out {
            UpdateCheckOutcome::UpdateAvailable { current, release } => {
                assert_eq!(current, "0.3.0");
                assert_eq!(release.version, "0.4.0");
                assert_eq!(
                    release.apk_download_url.as_deref(),
                    Some("https://github.com/carlesaguilarr/Health-hub/releases/download/v0.4.0/HealthHub-v0.4.0.apk")
                );
            }
            other => panic!("Expected UpdateAvailable, got {other:?}"),
        }
    }

    #[test]
    fn parse_github_release_up_to_date_and_errors() {
        let same = r#"{"tag_name":"v0.3.0","html_url":"https://github.com/carlesaguilarr/Health-hub/releases/tag/v0.3.0","assets":[]}"#;
        assert!(matches!(
            parse_github_release_json(same, "0.3.0").unwrap(),
            UpdateCheckOutcome::UpToDate { .. }
        ));

        let no_rel = r#"{"__status":404}"#;
        assert!(matches!(
            parse_github_release_json(no_rel, "0.3.0").unwrap(),
            UpdateCheckOutcome::NoReleasesYet { .. }
        ));

        let err_json = r#"{"__error":"timeout"}"#;
        assert_eq!(
            parse_github_release_json(err_json, "0.3.0").unwrap_err(),
            "timeout"
        );

        assert!(parse_github_release_json("{not json", "0.3.0").is_err());
    }

    #[test]
    fn widget_ble_pipeline_assembles_and_saves() {
        let dir = std::env::temp_dir().join(format!("hh_widget_ble_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store_path = dir.join("health_hub_store.json");

        // 1. Missing bindkey returns explicit error state on S400 frame
        let mut asm = crate::mibeacon::S400Assembler::default();
        let err_res = process_widget_packet_with_assembler(
            &mut asm,
            &store_path,
            "8C:D0:B2:F6:BE:EF",
            "4859d53b0abc078ff2348c844138e930220000009e538599",
            1_700_000_000_000,
        );
        let v_err: serde_json::Value = serde_json::from_str(&err_res).unwrap();
        assert_eq!(v_err["state"], "error");

        // 2. Configure bindkey, feed packet 1 (pending weight) then packet 2 (saved)
        let mut st = Store::load(&store_path);
        st.settings.bindkey = "0728974d657a4b60964c1b1677f35f7c".to_string();
        st.save().unwrap();

        let res1 = process_widget_packet_with_assembler(
            &mut asm,
            &store_path,
            "8C:D0:B2:F6:BE:EF",
            "4859d53b0abc078ff2348c844138e930220000009e538599",
            1_700_000_000_000,
        );
        let v1: serde_json::Value = serde_json::from_str(&res1).unwrap();
        assert_eq!(v1["state"], "pending");
        assert!((v1["weight_kg"].as_f64().unwrap() - 69.9).abs() < 0.1);

        let res2 = process_widget_packet_with_assembler(
            &mut asm,
            &store_path,
            "8C:D0:B2:F6:BE:EF",
            "4859d53b0bd6ef0b25db72785e7e2f46d6000000d8642df6",
            1_700_000_000_500,
        );
        let v2: serde_json::Value = serde_json::from_str(&res2).unwrap();
        assert_eq!(v2["state"], "saved");
        assert!((v2["weight_kg"].as_f64().unwrap() - 69.9).abs() < 0.1);
        assert!(v2["body_fat_pct"].as_f64().is_some());

        let reloaded = Store::load(&store_path);
        assert_eq!(reloaded.scale.len(), 1);
        assert_eq!(
            reloaded.settings.scale_mac.as_deref(),
            Some("8C:D0:B2:F6:BE:EF")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
