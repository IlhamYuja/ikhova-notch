//! Notifikasi Windows di island (UserNotificationListener).
//!
//! Butuh izin pengguna (Pengaturan Windows > Privasi > Notifikasi). Izin hanya diminta
//! saat pengguna menekan tombol "Aktifkan" di tab Sistem. Event `NotificationChanged`
//! tidak tersedia untuk aplikasi non-paket, jadi daftar notifikasi dibaca tiap 2 detik
//! (satu panggilan ringan) dan hanya notifikasi baru yang dikirim ke island.
//! Isi notifikasi tidak pernah disimpan ke disk.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::UI::Notifications::Management::{
    UserNotificationListener, UserNotificationListenerAccessStatus,
};
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};

use super::store;

pub const EVENT: &str = "notification";
static RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Toast {
    pub id: u32,
    pub app: String,
    pub title: String,
    pub body: String,
}

fn status_name(s: UserNotificationListenerAccessStatus) -> &'static str {
    match s {
        UserNotificationListenerAccessStatus::Allowed => "allowed",
        UserNotificationListenerAccessStatus::Denied => "denied",
        _ => "unspecified",
    }
}

/// "allowed" | "denied" | "unspecified" | "unavailable" (tanpa memunculkan dialog).
#[tauri::command]
pub fn notifications_status() -> &'static str {
    UserNotificationListener::Current()
        .and_then(|l| l.GetAccessStatus())
        .map(status_name)
        .unwrap_or("unavailable")
}

/// Minta izin (bisa memunculkan dialog Windows) dan nyalakan bila diizinkan.
#[tauri::command]
pub async fn notifications_enable(app: AppHandle) -> Result<&'static str, String> {
    let status = tauri::async_runtime::spawn_blocking(|| {
        UserNotificationListener::Current()
            .and_then(|l| l.RequestAccessAsync()?.join())
            .map(status_name)
            .unwrap_or("unavailable")
    })
    .await
    .map_err(|e| e.to_string())?;
    let enabled = status == "allowed";
    store::write(
        &app,
        "notifications",
        &serde_json::json!({ "enabled": enabled }),
    )?;
    if enabled {
        start(app);
    }
    Ok(status)
}

#[tauri::command]
pub fn notifications_disable(app: AppHandle) -> Result<(), String> {
    RUNNING.store(false, Ordering::SeqCst);
    store::write(
        &app,
        "notifications",
        &serde_json::json!({ "enabled": false }),
    )
}

#[tauri::command]
pub fn notifications_enabled(app: AppHandle) -> bool {
    store::read(&app, "notifications")
        .and_then(|v| v["enabled"].as_bool())
        .unwrap_or(false)
}

/// Mulai memantau bila pengguna pernah mengaktifkan dan izinnya masih ada.
pub fn start(app: AppHandle) {
    if !notifications_enabled(app.clone()) || notifications_status() != "allowed" {
        return;
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return; // sudah berjalan
    }
    thread::spawn(move || {
        let Ok(listener) = UserNotificationListener::Current() else {
            RUNNING.store(false, Ordering::SeqCst);
            return;
        };
        // Notifikasi yang sudah ada saat mulai tidak ditampilkan ulang.
        let mut seen: HashSet<u32> = read_all(&listener).iter().map(|t| t.id).collect();
        while RUNNING.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_secs(2));
            let current = read_all(&listener);
            for toast in &current {
                if seen.insert(toast.id) && !toast.title.is_empty() {
                    let _ = app.emit(EVENT, toast.clone());
                }
            }
            // Lupakan id yang sudah hilang dari Pusat Notifikasi.
            let ids: HashSet<u32> = current.iter().map(|t| t.id).collect();
            seen.retain(|id| ids.contains(id));
        }
    });
}

fn read_all(listener: &UserNotificationListener) -> Vec<Toast> {
    let Ok(list) = listener
        .GetNotificationsAsync(NotificationKinds::Toast)
        .and_then(|op| op.join())
    else {
        return Vec::new();
    };
    list.into_iter().filter_map(|n| read_one(&n).ok()).collect()
}

fn read_one(n: &UserNotification) -> windows_core::Result<Toast> {
    let app = n
        .AppInfo()
        .and_then(|a| a.DisplayInfo())
        .and_then(|d| d.DisplayName())
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    let binding = n
        .Notification()?
        .Visual()?
        .GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    let texts: Vec<String> = binding
        .GetTextElements()?
        .into_iter()
        .filter_map(|t| t.Text().ok().map(|s| s.to_string_lossy()))
        .collect();
    Ok(Toast {
        id: n.Id()?,
        app,
        title: texts.first().cloned().unwrap_or_default(),
        body: texts.iter().skip(1).cloned().collect::<Vec<_>>().join(" "),
    })
}
