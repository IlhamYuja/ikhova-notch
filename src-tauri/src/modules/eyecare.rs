//! Pengingat istirahat mata (aturan 20-20-20): setelah N menit memakai komputer
//! tanpa jeda, island mengajak melihat jauh selama 20 detik.
//! Jeda ≥ 5 menit tanpa input dihitung sebagai istirahat dan mengulang hitungan.

use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::{activity, store};

pub const EVENT: &str = "eye-break";
const REST_SECS: u64 = 300;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EyeSettings {
    pub enabled: bool,
    /// Menit pemakaian sebelum diingatkan.
    pub minutes: u32,
}

impl Default for EyeSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            minutes: 20,
        }
    }
}

fn load(app: &AppHandle) -> EyeSettings {
    store::read(app, "eyecare")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

#[tauri::command]
pub fn eyecare_get(app: AppHandle) -> EyeSettings {
    load(&app)
}

#[tauri::command]
pub fn eyecare_set(app: AppHandle, enabled: bool, minutes: u32) -> Result<EyeSettings, String> {
    let s = EyeSettings {
        enabled,
        minutes: minutes.clamp(10, 120),
    };
    store::write(
        &app,
        "eyecare",
        &serde_json::to_value(&s).map_err(|e| e.to_string())?,
    )?;
    Ok(s)
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let mut active: u64 = 0;
        loop {
            thread::sleep(Duration::from_secs(10));
            let s = load(&app);
            if activity::idle_secs() >= REST_SECS {
                active = 0;
                continue;
            }
            active += 10;
            if s.enabled && active >= s.minutes as u64 * 60 {
                active = 0;
                let _ = app.emit(EVENT, s.minutes);
            }
        }
    });
}
