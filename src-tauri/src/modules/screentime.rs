//! Screen time: berapa lama tiap aplikasi dipakai (jendela aktif), per hari.
//!
//! Dicek tiap 5 detik. Waktu tidak dihitung saat pengguna diam lebih dari 2 menit
//! atau layar terkunci. Disimpan di store `screentime` untuk 7 hari terakhir.
//! Semuanya tetap di komputer ini.

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::{activity, store};

const TICK_SECS: u64 = 5;
const IDLE_LIMIT_SECS: u64 = 120;
const KEEP_DAYS: usize = 7;

/// tanggal "YYYY-MM-DD" → exe → detik
type Days = BTreeMap<String, HashMap<String, u64>>;

#[derive(Default)]
pub struct ScreenTime {
    days: Mutex<Days>,
    /// exe → path lengkap (untuk ikon aplikasi).
    paths: Mutex<HashMap<String, String>>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUsage {
    pub exe: String,
    pub name: String,
    pub secs: u64,
    pub path: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayTotal {
    pub date: String,
    pub secs: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScreenTimeReport {
    pub today_secs: u64,
    pub apps: Vec<AppUsage>,
    /// 7 hari terakhir, terlama dulu → terbaru.
    pub week: Vec<DayTotal>,
}

pub fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + super::capture::local_offset_secs();
    let (y, m, d) = super::capture::civil_from_days(secs.div_euclid(86_400));
    format!("{y:04}-{m:02}-{d:02}")
}

/// "chrome.exe" → "Chrome"; nama yang dikenal memakai label yang ramah.
pub fn app_name(exe: &str) -> String {
    let known = [
        ("explorer.exe", "File Explorer"),
        ("code.exe", "VS Code"),
        ("winword.exe", "Word"),
        ("excel.exe", "Excel"),
        ("powerpnt.exe", "PowerPoint"),
        ("windowsterminal.exe", "Terminal"),
        ("claude.exe", "Claude"),
    ];
    if let Some((_, n)) = known.iter().find(|(k, _)| *k == exe) {
        return (*n).to_string();
    }
    super::media::friendly_app_name(exe.trim_end_matches(".exe"))
}

pub fn start(app: AppHandle) {
    if let Some(saved) =
        store::read(&app, "screentime").and_then(|v| serde_json::from_value::<Days>(v).ok())
    {
        if let Ok(mut d) = app.state::<ScreenTime>().days.lock() {
            *d = saved;
        }
    }
    if let Some(saved) = store::read(&app, "screentime-paths")
        .and_then(|v| serde_json::from_value::<HashMap<String, String>>(v).ok())
    {
        if let Ok(mut p) = app.state::<ScreenTime>().paths.lock() {
            *p = saved;
        }
    }
    thread::spawn(move || {
        let mut ticks = 0u32;
        loop {
            thread::sleep(Duration::from_secs(TICK_SECS));
            if activity::idle_secs() > IDLE_LIMIT_SECS {
                continue;
            }
            let Some(path) = activity::foreground_exe() else {
                continue;
            };
            let exe = activity::exe_name(&path);
            // Layar kunci / alih tugas bukan pemakaian aplikasi.
            if matches!(
                exe.as_str(),
                "lockapp.exe" | "logonui.exe" | "winisland.exe" | "ikhova-notch.exe"
            ) {
                continue;
            }
            let state = app.state::<ScreenTime>();
            if let Ok(mut paths) = state.paths.lock() {
                paths.entry(exe.clone()).or_insert(path);
            }
            let Ok(mut days) = state.days.lock() else {
                continue;
            };
            *days.entry(today()).or_default().entry(exe).or_default() += TICK_SECS;
            while days.len() > KEEP_DAYS {
                let oldest = days.keys().next().cloned();
                if let Some(k) = oldest {
                    days.remove(&k);
                }
            }
            ticks += 1;
            // Simpan tiap menit, bukan tiap 5 detik.
            if ticks % 12 == 0 {
                let _ = store::write(
                    &app,
                    "screentime",
                    &serde_json::to_value(&*days).unwrap_or_default(),
                );
                if let Ok(paths) = state.paths.lock() {
                    let _ = store::write(
                        &app,
                        "screentime-paths",
                        &serde_json::to_value(&*paths).unwrap_or_default(),
                    );
                }
            }
        }
    });
}

pub fn report(days: &Days, today: &str, paths: &HashMap<String, String>) -> ScreenTimeReport {
    let mut apps: Vec<AppUsage> = days
        .get(today)
        .map(|m| {
            m.iter()
                .map(|(exe, secs)| AppUsage {
                    name: app_name(exe),
                    path: paths.get(exe).cloned(),
                    exe: exe.clone(),
                    secs: *secs,
                })
                .collect()
        })
        .unwrap_or_default();
    apps.sort_by_key(|a| std::cmp::Reverse(a.secs));
    let week = days
        .iter()
        .map(|(date, m)| DayTotal {
            date: date.clone(),
            secs: m.values().sum(),
        })
        .collect();
    ScreenTimeReport {
        today_secs: apps.iter().map(|a| a.secs).sum(),
        apps,
        week,
    }
}

#[tauri::command]
pub fn screentime_report(state: tauri::State<'_, ScreenTime>) -> ScreenTimeReport {
    let days = state.days.lock().map(|d| d.clone()).unwrap_or_default();
    let paths = state.paths.lock().map(|p| p.clone()).unwrap_or_default();
    report(&days, &today(), &paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_sorts_apps_and_sums_days() {
        let mut days = Days::new();
        days.insert(
            "2026-12-22".into(),
            HashMap::from([("code.exe".into(), 600)]),
        );
        days.insert(
            "2026-12-23".into(),
            HashMap::from([("chrome.exe".into(), 300), ("code.exe".into(), 900)]),
        );
        let r = report(&days, "2026-12-23", &HashMap::new());
        assert_eq!(r.today_secs, 1200);
        assert_eq!(r.apps[0].name, "VS Code");
        assert_eq!(r.apps[1].name, "Chrome");
        assert_eq!(r.week.len(), 2);
        assert_eq!(r.week[0].secs, 600);
    }
}
