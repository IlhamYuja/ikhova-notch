//! Pilihan layar island: monitor utama, monitor tertentu, atau mengikuti kursor
//! (island pindah ke layar tempat mouse berada, sehingga terasa ada di semua layar).
//! Disimpan di store `display` sebagai "primary", "follow", atau nama monitor.

use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use super::window::{set_target, ISLAND};
use crate::modules::store;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayInfo {
    pub name: String,
    pub label: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplaySettings {
    /// "primary", "follow", atau nama monitor.
    pub mode: String,
    pub displays: Vec<DisplayInfo>,
}

fn mode(app: &AppHandle) -> String {
    store::read(app, "display")
        .and_then(|v| v["mode"].as_str().map(str::to_string))
        .unwrap_or_else(|| "primary".into())
}

fn displays(app: &AppHandle) -> Vec<DisplayInfo> {
    let Some(win) = app.get_webview_window(ISLAND) else {
        return Vec::new();
    };
    let primary = win
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    win.available_monitors()
        .unwrap_or_default()
        .into_iter()
        .enumerate()
        .map(|(i, m)| {
            let name = m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("Layar {}", i + 1));
            let is_primary = primary.as_deref() == Some(name.as_str());
            DisplayInfo {
                label: if is_primary {
                    format!("Layar {} (utama)", i + 1)
                } else {
                    format!("Layar {}", i + 1)
                },
                width: m.size().width,
                height: m.size().height,
                primary: is_primary,
                name,
            }
        })
        .collect()
}

/// Terapkan mode tersimpan (dipanggil saat start dan saat diubah).
fn apply(app: &AppHandle) {
    let Some(win) = app.get_webview_window(ISLAND) else {
        return;
    };
    match mode(app).as_str() {
        "primary" => set_target(&win, None),
        "follow" => {} // diurus oleh thread pengikut kursor
        name => {
            // Monitor yang tidak tersambung lagi → kembali ke monitor utama.
            let exists = displays(app).iter().any(|d| d.name == name);
            set_target(&win, exists.then(|| name.to_string()));
        }
    }
}

#[tauri::command]
pub fn display_settings(app: AppHandle) -> DisplaySettings {
    DisplaySettings {
        mode: mode(&app),
        displays: displays(&app),
    }
}

#[tauri::command]
pub fn display_set(app: AppHandle, mode: String) -> Result<DisplaySettings, String> {
    store::write(&app, "display", &serde_json::json!({ "mode": mode }))?;
    apply(&app);
    Ok(display_settings(app))
}

pub fn start(app: AppHandle) {
    apply(&app);
    thread::spawn(move || {
        let mut last: Option<String> = None;
        loop {
            thread::sleep(Duration::from_millis(400));
            if mode(&app) != "follow" {
                last = None;
                continue;
            }
            let mut p = POINT::default();
            if unsafe { GetCursorPos(&mut p) }.is_err() {
                continue;
            }
            let Some(win) = app.get_webview_window(ISLAND) else {
                continue;
            };
            let under = win
                .available_monitors()
                .unwrap_or_default()
                .into_iter()
                .find(|m| {
                    let (o, s) = (m.position(), m.size());
                    p.x >= o.x
                        && p.x < o.x + s.width as i32
                        && p.y >= o.y
                        && p.y < o.y + s.height as i32
                });
            let name = under.and_then(|m| m.name().cloned());
            if name.is_some() && name != last {
                last = name.clone();
                set_target(&win, name);
            }
        }
    });
}
