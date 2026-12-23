//! Notifikasi Windows (masuk Pusat Notifikasi) untuk peringatan penting: pengingat,
//! waktu sholat, dan acara kalender. Ini cadangan untuk popup di island, supaya
//! peringatan tetap terlihat nanti bila pengguna sedang tidak di depan laptop.

use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

pub fn toast(app: &AppHandle, title: &str, body: &str) {
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        eprintln!("[alert] notifikasi Windows: {e}");
    }
}
