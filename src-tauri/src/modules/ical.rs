//! Kalender Google/Outlook/iCloud lewat tautan iCal (.ics) — tanpa login.
//! Pengguna menyalin "Alamat rahasia dalam format iCal" (Google) atau tautan ICS
//! terbitan (Outlook). Diambil saat start, saat ditambahkan, lalu tiap 30 menit.
//! Acara yang dimulai sekarang dikirim ke island sebagai pengingat.

use std::collections::HashMap;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use super::{net, store};

pub const EVENT: &str = "calendar-event";
const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Subscription {
    pub url: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalEvent {
    pub id: String,
    pub title: String,
    /// ms sejak epoch (untuk acara seharian: tengah malam lokal).
    pub start: i64,
    pub all_day: bool,
    pub calendar: String,
}

#[derive(Default)]
pub struct Calendars {
    events: Mutex<Vec<CalEvent>>,
    errors: Mutex<HashMap<String, String>>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CalendarState {
    pub subscriptions: Vec<Subscription>,
    pub events: Vec<CalEvent>,
    pub errors: HashMap<String, String>,
}

fn subscriptions(app: &AppHandle) -> Vec<Subscription> {
    store::read(app, "calendars")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------- parser ICS

/// Gabungkan baris lanjutan (diawali spasi/tab) sesuai RFC 5545.
fn unfold(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for raw in text.lines() {
        if (raw.starts_with(' ') || raw.starts_with('\t')) && !out.is_empty() {
            out.last_mut().unwrap().push_str(&raw[1..]);
        } else {
            out.push(raw.to_string());
        }
    }
    out
}

fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// "20261224T090000Z" / "20261224T090000" / "20261224" → (ms, seharian).
/// Waktu tanpa Z (lokal/TZID) dianggap waktu lokal komputer.
pub fn parse_dt(value: &str, local_offset_ms: i64) -> Option<(i64, bool)> {
    let v = value.trim();
    let date = v.get(0..8)?;
    let (y, m, d) = (
        date[0..4].parse().ok()?,
        date[4..6].parse().ok()?,
        date[6..8].parse().ok()?,
    );
    let day_ms = days_from_civil(y, m, d) * DAY_MS;
    if v.len() == 8 {
        return Some((day_ms - local_offset_ms, true));
    }
    let t = v.get(9..15)?;
    let secs: i64 = t[0..2].parse::<i64>().ok()? * 3600
        + t[2..4].parse::<i64>().ok()? * 60
        + t[4..6].parse::<i64>().ok()?;
    let ms = day_ms + secs * 1000;
    Some(if v.ends_with('Z') {
        (ms, false)
    } else {
        (ms - local_offset_ms, false)
    })
}

/// Acara dalam rentang [from, to), termasuk pengulangan sederhana (RRULE FREQ/INTERVAL/COUNT/UNTIL).
pub fn parse_ics(
    text: &str,
    calendar: &str,
    from: i64,
    to: i64,
    local_offset_ms: i64,
) -> Vec<CalEvent> {
    let mut out = Vec::new();
    let mut cur: Option<HashMap<String, String>> = None;
    for line in unfold(text) {
        if line == "BEGIN:VEVENT" {
            cur = Some(HashMap::new());
            continue;
        }
        if line == "END:VEVENT" {
            if let Some(ev) = cur.take() {
                expand(&ev, calendar, from, to, local_offset_ms, &mut out);
            }
            continue;
        }
        if let Some(ev) = cur.as_mut() {
            if let Some((key, value)) = line.split_once(':') {
                let name = key.split(';').next().unwrap_or(key).to_uppercase();
                ev.entry(name).or_insert_with(|| value.to_string());
            }
        }
    }
    out.sort_by_key(|e| e.start);
    out
}

fn expand(
    ev: &HashMap<String, String>,
    calendar: &str,
    from: i64,
    to: i64,
    off: i64,
    out: &mut Vec<CalEvent>,
) {
    if ev.get("STATUS").map(|s| s == "CANCELLED").unwrap_or(false) {
        return;
    }
    let Some((start, all_day)) = ev.get("DTSTART").and_then(|v| parse_dt(v, off)) else {
        return;
    };
    let title = ev
        .get("SUMMARY")
        .map(|s| {
            s.replace("\\,", ",")
                .replace("\\;", ";")
                .replace("\\n", " ")
        })
        .unwrap_or_else(|| "(Tanpa judul)".into());
    let uid = ev
        .get("UID")
        .cloned()
        .unwrap_or_else(|| format!("{title}{start}"));
    let mut push = |t: i64| {
        if t >= from && t < to {
            out.push(CalEvent {
                id: format!("{uid}@{t}"),
                title: title.clone(),
                start: t,
                all_day,
                calendar: calendar.to_string(),
            });
        }
    };
    let Some(rule) = ev.get("RRULE") else {
        push(start);
        return;
    };
    let parts: HashMap<&str, &str> = rule.split(';').filter_map(|p| p.split_once('=')).collect();
    let interval: i64 = parts
        .get("INTERVAL")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1)
        .max(1);
    let count: Option<usize> = parts.get("COUNT").and_then(|v| v.parse().ok());
    let until = parts
        .get("UNTIL")
        .and_then(|v| parse_dt(v, off))
        .map(|(t, _)| t)
        .unwrap_or(i64::MAX);
    let step_days = match parts.get("FREQ").copied() {
        Some("DAILY") => Some(1),
        Some("WEEKLY") => Some(7),
        _ => None,
    };
    let mut t = start;
    for i in 0..2000 {
        if t > until || t >= to || count.is_some_and(|c| i as usize >= c) {
            break;
        }
        push(t);
        t = match (step_days, parts.get("FREQ").copied()) {
            (Some(d), _) => start + (i + 1) * d * interval * DAY_MS,
            (None, Some("MONTHLY")) => add_months(start, (i + 1) * interval, off),
            (None, Some("YEARLY")) => add_months(start, (i + 1) * 12 * interval, off),
            _ => break,
        };
    }
}

fn add_months(t: i64, months: i64, off: i64) -> i64 {
    let local = t + off;
    let days = local.div_euclid(DAY_MS);
    let rem = local.rem_euclid(DAY_MS);
    let (y, m, d) = super::capture::civil_from_days(days);
    let total = y * 12 + (m as i64 - 1) + months;
    let (ny, nm) = (total.div_euclid(12), (total.rem_euclid(12) + 1) as u32);
    days_from_civil(ny, nm, d.min(28)) * DAY_MS + rem - off
}

// ---------------------------------------------------------------- sinkronisasi

fn refresh(app: &AppHandle) {
    let off = super::capture::local_offset_secs() * 1000;
    let now = now_ms();
    let (from, to) = (now - 60 * DAY_MS, now + 400 * DAY_MS);
    let mut events = Vec::new();
    let mut errors = HashMap::new();
    for sub in subscriptions(app) {
        let url = sub.url.trim().replacen("webcal://", "https://", 1);
        match net::get_string(&url) {
            Ok(body) if body.contains("BEGIN:VCALENDAR") => {
                events.extend(parse_ics(&body, &sub.name, from, to, off))
            }
            Ok(_) => {
                errors.insert(sub.url.clone(), "Bukan tautan kalender iCal".into());
            }
            Err(e) => {
                errors.insert(sub.url.clone(), e);
            }
        }
    }
    events.sort_by_key(|e| e.start);
    let state = app.state::<Calendars>();
    if let Ok(mut slot) = state.events.lock() {
        *slot = events;
    }
    if let Ok(mut slot) = state.errors.lock() {
        *slot = errors;
    };
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let mut fired = std::collections::HashSet::new();
        let mut since_refresh = u32::MAX;
        loop {
            if since_refresh >= 90 {
                refresh(&app);
                since_refresh = 0;
            }
            since_refresh += 1;
            let now = now_ms();
            let due: Vec<CalEvent> = app
                .state::<Calendars>()
                .events
                .lock()
                .map(|e| {
                    e.iter()
                        .filter(|e| !e.all_day && e.start <= now && now - e.start < 120_000)
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            for e in due {
                if fired.insert(e.id.clone()) {
                    super::alert::toast(&app, &e.title, &format!("Acara dimulai · {}", e.calendar));
                    let _ = app.emit(EVENT, e);
                }
            }
            thread::sleep(Duration::from_secs(20));
        }
    });
}

#[tauri::command]
pub fn calendar_state(app: AppHandle) -> CalendarState {
    let state = app.state::<Calendars>();
    let events = state.events.lock().map(|e| e.clone()).unwrap_or_default();
    let errors = state.errors.lock().map(|e| e.clone()).unwrap_or_default();
    CalendarState {
        subscriptions: subscriptions(&app),
        events,
        errors,
    }
}

#[tauri::command]
pub async fn calendar_add(
    app: AppHandle,
    url: String,
    name: String,
) -> Result<CalendarState, String> {
    let url = url.trim().to_string();
    if !(url.starts_with("https://") || url.starts_with("webcal://")) {
        return Err("Tautan harus diawali https:// atau webcal://".into());
    }
    let mut subs = subscriptions(&app);
    if !subs.iter().any(|s| s.url == url) {
        let name = if name.trim().is_empty() {
            "Kalender".to_string()
        } else {
            name.trim().to_string()
        };
        subs.push(Subscription { url, name });
        store::write(
            &app,
            "calendars",
            &serde_json::to_value(&subs).map_err(|e| e.to_string())?,
        )?;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || refresh(&handle))
        .await
        .map_err(|e| e.to_string())?;
    Ok(calendar_state(app))
}

#[tauri::command]
pub async fn calendar_remove(app: AppHandle, url: String) -> Result<CalendarState, String> {
    let mut subs = subscriptions(&app);
    subs.retain(|s| s.url != url);
    store::write(
        &app,
        "calendars",
        &serde_json::to_value(&subs).map_err(|e| e.to_string())?,
    )?;
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || refresh(&handle))
        .await
        .map_err(|e| e.to_string())?;
    Ok(calendar_state(app))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:a\r\nDTSTART:20261224T020000Z\r\nSUMMARY:Rapat\\, tim\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:b\r\nDTSTART;VALUE=DATE:20261225\r\nSUMMARY:Libur pan\r\n jang\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nUID:c\r\nDTSTART;TZID=Asia/Jakarta:20261201T080000\r\nRRULE:FREQ=WEEKLY;COUNT=3\r\nSUMMARY:Senam\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn parses_events_folding_and_weekly_rules() {
        let off = 7 * 3_600_000; // WIB
        let ev = parse_ics(ICS, "Kerja", 0, i64::MAX, off);
        let titles: Vec<&str> = ev.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(
            titles,
            vec!["Senam", "Senam", "Senam", "Rapat, tim", "Libur panjang"]
        );
        assert!(
            ev.iter()
                .find(|e| e.title == "Libur panjang")
                .unwrap()
                .all_day
        );
        // 02:00 UTC = 09:00 WIB
        let rapat = ev.iter().find(|e| e.title == "Rapat, tim").unwrap();
        assert_eq!(rapat.start, parse_dt("20261224T090000", off).unwrap().0);
        // Senam mingguan: selisih 7 hari
        assert_eq!(ev[1].start - ev[0].start, 7 * DAY_MS);
    }
}
