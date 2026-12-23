//! Jadwal sholat dihitung di komputer (tanpa internet) dari lokasi cuaca yang dipilih.
//!
//! Metode Kemenag RI: Subuh 20°, Isya 18°, Ashar mazhab Syafi'i (bayangan 1×),
//! ihtiyat +2 menit (Terbit −2 menit), Imsak = Subuh − 10 menit.
//! Rumus posisi matahari mengikuti PrayTimes.org (akurasi ±1 menit).
//! Saat waktu sholat tiba, event `prayer-due` dikirim ke island.

use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

use super::store;

pub const EVENT: &str = "prayer-due";
const IHTIYAT_MIN: f64 = 2.0;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PrayerTime {
    /// "imsak", "subuh", "terbit", "dzuhur", "ashar", "maghrib", "isya"
    pub key: String,
    pub name: String,
    /// "HH:MM" waktu lokal
    pub time: String,
    /// menit sejak tengah malam
    pub minutes: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrayerDay {
    pub city: String,
    pub times: Vec<PrayerTime>,
    pub enabled: bool,
    pub offsets: std::collections::HashMap<String, i32>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    disabled: bool,
    /// Koreksi menit per waktu (mis. {"subuh": -9}) agar sama dengan jadwal masjid setempat.
    offsets: std::collections::HashMap<String, i32>,
}

fn load_settings(app: &AppHandle) -> Settings {
    store::read(app, "prayer")
        .and_then(|v| serde_json::from_value::<Settings>(v).ok())
        .unwrap_or_default()
}

/// Terapkan koreksi menit; Imsak ikut Subuh bila tidak dikoreksi sendiri.
pub fn apply_offsets(times: &mut [PrayerTime], offsets: &std::collections::HashMap<String, i32>) {
    let subuh = offsets.get("subuh").copied().unwrap_or(0);
    for t in times.iter_mut() {
        let off = match offsets.get(&t.key) {
            Some(v) => *v,
            None if t.key == "imsak" => subuh,
            None => 0,
        };
        if off != 0 {
            let m = (t.minutes as i32 + off).rem_euclid(1440) as u32;
            *t = entry(&t.key, &t.name, m);
        }
    }
}

fn rad(d: f64) -> f64 {
    d.to_radians()
}
fn deg(r: f64) -> f64 {
    r.to_degrees()
}
fn fix(a: f64, b: f64) -> f64 {
    a - b * (a / b).floor()
}

fn julian(y: i64, m: u32, d: u32) -> f64 {
    let (mut y, mut m) = (y as f64, m as f64);
    if m <= 2.0 {
        y -= 1.0;
        m += 12.0;
    }
    let a = (y / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y + 4716.0)).floor() + (30.6001 * (m + 1.0)).floor() + d as f64 + b - 1524.5
}

/// (deklinasi °, equation of time jam) pada hari Julian `jd`.
fn sun(jd: f64) -> (f64, f64) {
    let d = jd - 2451545.0;
    let g = fix(357.529 + 0.98560028 * d, 360.0);
    let q = fix(280.459 + 0.98564736 * d, 360.0);
    let l = fix(q + 1.915 * rad(g).sin() + 0.020 * rad(2.0 * g).sin(), 360.0);
    let e = 23.439 - 0.00000036 * d;
    let ra = fix(
        deg((rad(e).cos() * rad(l).sin()).atan2(rad(l).cos())) / 15.0,
        24.0,
    );
    let decl = deg((rad(e).sin() * rad(l).sin()).asin());
    let eqt = q / 15.0 - ra;
    (decl, eqt)
}

/// Waktu (jam lokal) untuk sudut matahari `angle` di bawah ufuk; `after` = setelah dzuhur.
fn time_for_angle(angle: f64, noon: f64, decl: f64, lat: f64, after: bool) -> Option<f64> {
    let cos_h =
        (-rad(angle).sin() - rad(decl).sin() * rad(lat).sin()) / (rad(decl).cos() * rad(lat).cos());
    if !(-1.0..=1.0).contains(&cos_h) {
        return None;
    }
    let t = deg(cos_h.acos()) / 15.0;
    Some(if after { noon + t } else { noon - t })
}

/// Jadwal untuk tanggal (y, m, d) di (lat, lon) dengan zona waktu `tz` jam.
pub fn compute(y: i64, m: u32, d: u32, lat: f64, lon: f64, tz: f64) -> Vec<PrayerTime> {
    let jd = julian(y, m, d) - lon / (15.0 * 24.0);
    let (decl, eqt) = sun(jd + 0.5);
    let noon = 12.0 + tz - lon / 15.0 - eqt;
    // Ashar: panjang bayangan = 1 × tinggi benda + bayangan saat dzuhur.
    let asr_angle = -deg((1.0 / (1.0 + rad((lat - decl).abs()).tan())).atan());
    let raw = [
        (
            "subuh",
            "Subuh",
            time_for_angle(20.0, noon, decl, lat, false),
            IHTIYAT_MIN,
        ),
        (
            "terbit",
            "Terbit",
            time_for_angle(0.833, noon, decl, lat, false),
            -IHTIYAT_MIN,
        ),
        ("dzuhur", "Dzuhur", Some(noon), IHTIYAT_MIN),
        (
            "ashar",
            "Ashar",
            time_for_angle(asr_angle, noon, decl, lat, true),
            IHTIYAT_MIN,
        ),
        (
            "maghrib",
            "Maghrib",
            time_for_angle(0.833, noon, decl, lat, true),
            IHTIYAT_MIN,
        ),
        (
            "isya",
            "Isya",
            time_for_angle(18.0, noon, decl, lat, true),
            IHTIYAT_MIN,
        ),
    ];
    let mut out = Vec::new();
    for (key, name, hours, adj) in raw {
        let Some(h) = hours else { continue };
        let minutes = (fix(h * 60.0 + adj, 1440.0)).round() as u32 % 1440;
        if key == "subuh" {
            let imsak = (minutes + 1440 - 10) % 1440;
            out.push(entry("imsak", "Imsak", imsak));
        }
        out.push(entry(key, name, minutes));
    }
    out
}

fn entry(key: &str, name: &str, minutes: u32) -> PrayerTime {
    PrayerTime {
        key: key.into(),
        name: name.into(),
        time: format!("{:02}:{:02}", minutes / 60, minutes % 60),
        minutes,
    }
}

fn local_now() -> (i64, u32, u32, u32) {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + super::capture::local_offset_secs();
    let (y, m, d) = super::capture::civil_from_days(secs.div_euclid(86_400));
    (y, m, d, (secs.rem_euclid(86_400) / 60) as u32)
}

fn today(app: &AppHandle) -> Option<(String, Vec<PrayerTime>)> {
    let place = super::weather::weather_place(app.clone())?;
    let (y, m, d, _) = local_now();
    let tz = super::capture::local_offset_secs() as f64 / 3600.0;
    let mut times = compute(y, m, d, place.latitude, place.longitude, tz);
    apply_offsets(&mut times, &load_settings(app).offsets);
    Some((place.name.clone(), times))
}

fn enabled(app: &AppHandle) -> bool {
    !load_settings(app).disabled
}

#[tauri::command]
pub fn prayer_today(app: AppHandle) -> Option<PrayerDay> {
    let (city, times) = today(&app)?;
    let s = load_settings(&app);
    Some(PrayerDay {
        city,
        times,
        enabled: !s.disabled,
        offsets: s.offsets,
    })
}

#[tauri::command]
pub fn prayer_set_enabled(app: AppHandle, on: bool) -> Result<(), String> {
    let mut s = load_settings(&app);
    s.disabled = !on;
    store::write(
        &app,
        "prayer",
        &serde_json::to_value(&s).map_err(|e| e.to_string())?,
    )
}

/// Koreksi menit satu waktu sholat (−30…+30).
#[tauri::command]
pub fn prayer_set_offset(
    app: AppHandle,
    key: String,
    minutes: i32,
) -> Result<Option<PrayerDay>, String> {
    let mut s = load_settings(&app);
    if minutes == 0 {
        s.offsets.remove(&key);
    } else {
        s.offsets.insert(key, minutes.clamp(-30, 30));
    }
    store::write(
        &app,
        "prayer",
        &serde_json::to_value(&s).map_err(|e| e.to_string())?,
    )?;
    Ok(prayer_today(app))
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let mut last_fired = String::new();
        loop {
            thread::sleep(Duration::from_secs(20));
            if !enabled(&app) {
                continue;
            }
            let Some((_, times)) = today(&app) else {
                continue;
            };
            let (y, m, d, now) = local_now();
            for t in times.iter().filter(|t| t.key != "terbit") {
                let id = format!("{y}-{m}-{d}-{}", t.key);
                // Tepat pada menitnya (atau tertinggal ≤ 2 menit, mis. setelah sleep singkat).
                if now >= t.minutes && now - t.minutes <= 2 && last_fired != id {
                    last_fired = id;
                    super::alert::toast(
                        &app,
                        &format!("Waktunya {}", t.name),
                        &format!("{} · Mari bersiap sholat", t.time),
                    );
                    let _ = app.emit(EVENT, t.clone());
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::compute;

    fn at(list: &[super::PrayerTime], key: &str) -> u32 {
        list.iter().find(|t| t.key == key).unwrap().minutes
    }

    #[test]
    fn jakarta_schedule_is_close_to_kemenag() {
        // Jakarta, 23 Des 2026. Jadwal Kemenag untuk tanggal ini kira-kira:
        // Subuh 04:05, Dzuhur 11:52, Ashar 15:18, Maghrib 18:07, Isya 19:22.
        // Hitungan astronomis murni bisa berbeda beberapa menit (koreksi ketinggian tempat).
        let t = compute(2026, 12, 23, -6.2, 106.816, 7.0);
        for (k, expect) in [
            ("subuh", 245),
            ("dzuhur", 712),
            ("ashar", 918),
            ("maghrib", 1087),
            ("isya", 1162),
        ] {
            let got = at(&t, k) as i32;
            assert!((got - expect).abs() <= 10, "{k}: {got} vs {expect}");
        }
        assert_eq!(at(&t, "imsak") + 10, at(&t, "subuh"));
    }

    #[test]
    fn offsets_shift_times_and_imsak_follows_subuh() {
        let mut t = compute(2026, 12, 23, -6.2, 106.816, 7.0);
        let subuh = at(&t, "subuh");
        let imsak = at(&t, "imsak");
        let offs = std::collections::HashMap::from([("subuh".to_string(), -9)]);
        super::apply_offsets(&mut t, &offs);
        assert_eq!(at(&t, "subuh"), subuh - 9);
        assert_eq!(at(&t, "imsak"), imsak - 9);
    }
}
