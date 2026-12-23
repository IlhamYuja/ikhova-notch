//! Klik-tembus untuk area transparan.
//!
//! Jendela island berukuran tetap (cukup untuk state terbesar), tapi hanya
//! kapsulnya yang boleh menerima klik. Frontend mengirim kotak kapsul
//! (dalam piksel CSS) lewat `set_hit_rect`; sebuah thread kecil mengecek
//! posisi kursor ~30 kali per detik dan menyalakan/mematikan
//! `set_ignore_cursor_events` hanya saat statusnya berubah.

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::window::ISLAND;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.x + self.w && py >= self.y && py <= self.y + self.h
    }
}

#[derive(Default)]
pub struct HitState(pub Mutex<Option<Rect>>);

#[tauri::command]
pub fn set_hit_rect(state: tauri::State<'_, HitState>, rect: Rect) {
    if let Ok(mut slot) = state.0.lock() {
        *slot = Some(rect);
    }
}

const POLL: Duration = Duration::from_millis(33);

pub fn spawn_hit_tester(app: AppHandle) {
    thread::spawn(move || {
        let mut ignoring: Option<bool> = None;
        loop {
            thread::sleep(POLL);
            let Some(win) = app.get_webview_window(ISLAND) else {
                continue;
            };
            let rect = app.state::<HitState>().0.lock().ok().and_then(|r| *r);
            let inside = match (
                rect,
                app.cursor_position(),
                win.outer_position(),
                win.scale_factor(),
            ) {
                (Some(r), Ok(cursor), Ok(origin), Ok(scale)) => {
                    let lx = (cursor.x - origin.x as f64) / scale;
                    let ly = (cursor.y - origin.y as f64) / scale;
                    r.contains(lx, ly)
                }
                // Belum tahu kotaknya: biarkan jendela menerima klik.
                _ => true,
            };
            let want_ignore = !inside;
            if ignoring != Some(want_ignore) && win.set_ignore_cursor_events(want_ignore).is_ok() {
                ignoring = Some(want_ignore);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::Rect;

    #[test]
    fn rect_contains_edges_and_inside() {
        let r = Rect {
            x: 196.0,
            y: 8.0,
            w: 168.0,
            h: 36.0,
        };
        assert!(r.contains(196.0, 8.0));
        assert!(r.contains(280.0, 26.0));
        assert!(r.contains(364.0, 44.0));
        assert!(!r.contains(195.9, 20.0));
        assert!(!r.contains(280.0, 44.1));
    }
}
