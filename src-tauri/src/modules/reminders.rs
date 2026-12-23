//! Penjadwal pengingat.
//!
//! Data pengingat dikelola frontend dan disimpan lewat `store` (kunci `reminders`).
//! Thread ini membacanya tiap 15 detik dan mengirim `reminder-due` saat waktunya tiba.
//! Pengingat yang terlewat saat komputer sleep/mati tetap dikirim begitu aktif lagi
//! (maksimal 12 jam ke belakang), sesuai PRD FR-REM-03.

use std::collections::HashSet;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::store;

pub const EVENT: &str = "reminder-due";
const CHECK_EVERY: Duration = Duration::from_secs(15);
const CATCH_UP_MS: i64 = 12 * 60 * 60 * 1000;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub title: String,
    /// Waktu berikutnya (ms sejak epoch).
    pub at: i64,
    #[serde(default)]
    pub done: bool,
}

/// Pengingat yang jatuh tempo pada `now`: belum selesai, waktunya sudah lewat,
/// tapi tidak lebih dari 12 jam yang lalu.
pub fn due(reminders: &[Reminder], now: i64) -> Vec<&Reminder> {
    reminders
        .iter()
        .filter(|r| !r.done && r.at <= now && now - r.at <= CATCH_UP_MS)
        .collect()
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        // (id, waktu) yang sudah dikirim, agar satu kejadian tidak dikirim dua kali.
        let mut sent: HashSet<(String, i64)> = HashSet::new();
        loop {
            let list: Vec<Reminder> = store::read(&app, "reminders")
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let now = now_ms();
            for r in due(&list, now) {
                if sent.insert((r.id.clone(), r.at)) {
                    super::alert::toast(&app, &r.title, "Pengingat · sekarang");
                    let _ = app.emit(EVENT, r.clone());
                }
            }
            thread::sleep(CHECK_EVERY);
        }
    });
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{due, Reminder};

    fn r(id: &str, at: i64, done: bool) -> Reminder {
        Reminder {
            id: id.into(),
            title: id.into(),
            at,
            done,
        }
    }

    #[test]
    fn only_open_reminders_within_catch_up_window_are_due() {
        let now = 100 * 60 * 60 * 1000;
        let list = vec![
            r("lewat-sedikit", now - 30_000, false),
            r("belum", now + 60_000, false),
            r("selesai", now - 30_000, true),
            r("terlalu-lama", now - 13 * 60 * 60 * 1000, false),
            r("tepat", now, false),
        ];
        let ids: Vec<_> = due(&list, now).iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["lewat-sedikit", "tepat"]);
    }
}
