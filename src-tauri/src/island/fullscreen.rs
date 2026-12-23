//! Deteksi aplikasi layar penuh (game, video, presentasi) agar island bersembunyi.
//!
//! `SHQueryUserNotificationState` adalah API yang sama yang dipakai Windows untuk
//! menahan notifikasi saat layar penuh. Dicek tiap detik (satu panggilan ringan)
//! dan hanya dikirim ke frontend saat statusnya berubah.

use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Emitter};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};

pub const EVENT: &str = "fullscreen-update";

pub fn is_fullscreen() -> bool {
    matches!(
        unsafe { SHQueryUserNotificationState() },
        Ok(s) if s == QUNS_BUSY || s == QUNS_RUNNING_D3D_FULL_SCREEN || s == QUNS_PRESENTATION_MODE
    )
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let mut last = false;
        loop {
            let now = is_fullscreen();
            if now != last {
                last = now;
                let _ = app.emit(EVENT, now);
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}

#[tauri::command]
pub fn fullscreen_state() -> bool {
    is_fullscreen()
}
