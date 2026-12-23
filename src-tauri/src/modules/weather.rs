//! Cuaca dari Open-Meteo (gratis, tanpa API key).
//!
//! - HTTP lewat `Windows.Web.Http.HttpClient` bawaan Windows: tanpa pustaka HTTP tambahan.
//! - Lokasi dipilih pengguna (cari nama kota) atau, bila pengguna menekan tombolnya,
//!   dari lokasi perangkat (Windows Geolocator). Disimpan di `settings.json`.
//! - Diperbarui tiap 30 menit, dan langsung saat lokasi diganti.

use std::fs;
use std::path::PathBuf;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};
use windows::Devices::Geolocation::Geolocator;

pub const EVENT: &str = "weather-update";
const REFRESH: Duration = Duration::from_secs(30 * 60);

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub name: String,
    /// Keterangan tambahan, mis. "Jawa Barat, Indonesia".
    pub detail: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    /// "2026-12-22"
    pub date: String,
    pub code: i64,
    pub max: f64,
    pub min: f64,
    pub rain_chance: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeatherState {
    pub place: Place,
    pub temperature: f64,
    pub feels_like: f64,
    pub humidity: Option<i64>,
    /// Kode cuaca WMO; frontend memetakan ke ikon dan teks.
    pub code: i64,
    pub is_day: bool,
    pub days: Vec<Day>,
    /// Waktu pengambilan (ms sejak epoch).
    pub fetched_at: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    #[serde(default)]
    weather_place: Option<Place>,
}

/// State modul: cuaca terakhir + saluran untuk meminta pembaruan segera.
#[derive(Default)]
pub struct Weather {
    last: Mutex<Option<WeatherState>>,
    refresh: Mutex<Option<Sender<()>>>,
}

// ---------------------------------------------------------------- perintah

#[tauri::command]
pub fn weather_get(state: tauri::State<'_, Weather>) -> Option<WeatherState> {
    state.last.lock().ok().and_then(|s| s.clone())
}

#[tauri::command]
pub fn weather_place(app: AppHandle) -> Option<Place> {
    load_settings(&app).weather_place
}

/// Cari kota lewat Open-Meteo Geocoding. Berjalan di thread perintah, bukan UI.
#[tauri::command]
pub async fn weather_search(query: String) -> Result<Vec<Place>, String> {
    let q = query.trim().to_string();
    if q.chars().count() < 2 {
        return Ok(Vec::new());
    }
    tauri::async_runtime::spawn_blocking(move || search(&q))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn weather_set_place(app: AppHandle, place: Place) -> Result<(), String> {
    let mut settings = load_settings(&app);
    settings.weather_place = Some(place);
    save_settings(&app, &settings)?;
    request_refresh(&app);
    Ok(())
}

/// Lokasi perangkat (hanya dipanggil saat pengguna menekan tombolnya).
#[tauri::command]
pub async fn weather_use_device_location(app: AppHandle) -> Result<Place, String> {
    let place = tauri::async_runtime::spawn_blocking(device_place)
        .await
        .map_err(|e| e.to_string())??;
    weather_set_place(app, place.clone())?;
    Ok(place)
}

// ---------------------------------------------------------------- thread pembaruan

pub fn start(app: AppHandle) {
    let (tx, rx) = mpsc::channel();
    if let Ok(mut slot) = app.state::<Weather>().refresh.lock() {
        *slot = Some(tx);
    }
    thread::spawn(move || loop {
        if let Some(place) = load_settings(&app).weather_place {
            match fetch(&place) {
                Ok(state) => {
                    if let Ok(mut last) = app.state::<Weather>().last.lock() {
                        *last = Some(state.clone());
                    }
                    let _ = app.emit(EVENT, state);
                }
                Err(e) => eprintln!("[weather] gagal mengambil cuaca: {e}"),
            }
        }
        match rx.recv_timeout(REFRESH) {
            Ok(()) | Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        }
    });
}

fn request_refresh(app: &AppHandle) {
    if let Some(tx) = app
        .state::<Weather>()
        .refresh
        .lock()
        .ok()
        .and_then(|s| s.clone())
    {
        let _ = tx.send(());
    }
}

// ---------------------------------------------------------------- HTTP + parsing

fn http_get(url: &str) -> Result<String, String> {
    super::net::get_string(url)
}

fn search(query: &str) -> Result<Vec<Place>, String> {
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=6&language=id&format=json",
        encode(query)
    );
    Ok(parse_places(&http_get(&url)?))
}

pub fn parse_places(body: &str) -> Vec<Place> {
    let Ok(json) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    json["results"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .filter_map(|r| {
                    let detail = [r["admin1"].as_str(), r["country"].as_str()]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(", ");
                    Some(Place {
                        name: r["name"].as_str()?.to_string(),
                        detail,
                        latitude: r["latitude"].as_f64()?,
                        longitude: r["longitude"].as_f64()?,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn fetch(place: &Place) -> Result<WeatherState, String> {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.4}&longitude={:.4}\
         &current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day\
         &daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max\
         &timezone=auto&forecast_days=5",
        place.latitude, place.longitude
    );
    parse_forecast(&http_get(&url)?, place.clone())
        .ok_or_else(|| "format data tidak dikenal".into())
}

pub fn parse_forecast(body: &str, place: Place) -> Option<WeatherState> {
    let json: Value = serde_json::from_str(body).ok()?;
    let cur = &json["current"];
    let daily = &json["daily"];
    let dates = daily["time"].as_array()?;
    let days = dates
        .iter()
        .enumerate()
        .filter_map(|(i, d)| {
            Some(Day {
                date: d.as_str()?.to_string(),
                code: daily["weather_code"][i].as_i64().unwrap_or(0),
                max: daily["temperature_2m_max"][i].as_f64()?,
                min: daily["temperature_2m_min"][i].as_f64()?,
                rain_chance: daily["precipitation_probability_max"][i].as_i64(),
            })
        })
        .collect();
    Some(WeatherState {
        place,
        temperature: cur["temperature_2m"].as_f64()?,
        feels_like: cur["apparent_temperature"].as_f64().unwrap_or(f64::NAN),
        humidity: cur["relative_humidity_2m"].as_i64(),
        code: cur["weather_code"].as_i64().unwrap_or(0),
        is_day: cur["is_day"].as_i64().unwrap_or(1) == 1,
        days,
        fetched_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0),
    })
}

/// Percent-encoding sederhana untuk nama kota di URL.
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn device_place() -> Result<Place, String> {
    let run = || -> windows_core::Result<Place> {
        let locator = Geolocator::new()?;
        let pos = locator.GetGeopositionAsync()?.join()?;
        let p = pos.Coordinate()?.Point()?.Position()?;
        Ok(Place {
            name: "Lokasi saat ini".into(),
            detail: format!("{:.2}, {:.2}", p.Latitude, p.Longitude),
            latitude: p.Latitude,
            longitude: p.Longitude,
        })
    };
    run().map_err(|_| {
        "Lokasi perangkat tidak tersedia. Aktifkan di Pengaturan Windows > Privasi > Lokasi, \
         atau cari nama kota."
            .to_string()
    })
}

// ---------------------------------------------------------------- pengaturan

fn settings_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("settings.json"))
}

fn load_settings(app: &AppHandle) -> Settings {
    settings_path(app)
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_settings(app: &AppHandle, settings: &Settings) -> Result<(), String> {
    let path = settings_path(app).ok_or("Folder pengaturan tidak ditemukan")?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let body = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(path, body).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jakarta() -> Place {
        Place {
            name: "Jakarta".into(),
            detail: "Indonesia".into(),
            latitude: -6.2,
            longitude: 106.8,
        }
    }

    #[test]
    fn encodes_city_names() {
        assert_eq!(encode("Jakarta"), "Jakarta");
        assert_eq!(encode("New York"), "New%20York");
        assert_eq!(encode("São Paulo"), "S%C3%A3o%20Paulo");
    }

    #[test]
    fn parses_geocoding_results() {
        let body = r#"{"results":[{"name":"Bandung","latitude":-6.92,"longitude":107.6,"admin1":"Jawa Barat","country":"Indonesia"},{"name":"Tanpa koordinat"}]}"#;
        let places = parse_places(body);
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].name, "Bandung");
        assert_eq!(places[0].detail, "Jawa Barat, Indonesia");
        assert!(parse_places("{}").is_empty());
        assert!(parse_places("bukan json").is_empty());
    }

    #[test]
    fn parses_forecast() {
        let body = r#"{
            "current":{"temperature_2m":28.4,"apparent_temperature":31.2,"relative_humidity_2m":74,"weather_code":2,"is_day":1},
            "daily":{"time":["2026-12-22","2026-12-23"],"weather_code":[2,61],
                     "temperature_2m_max":[31.0,29.5],"temperature_2m_min":[24.1,23.8],
                     "precipitation_probability_max":[30,null]}
        }"#;
        let w = parse_forecast(body, jakarta()).expect("forecast valid");
        assert_eq!(w.temperature, 28.4);
        assert_eq!(w.humidity, Some(74));
        assert_eq!(w.code, 2);
        assert!(w.is_day);
        assert_eq!(w.days.len(), 2);
        assert_eq!(w.days[1].code, 61);
        assert_eq!(w.days[1].rain_chance, None);
        assert!(parse_forecast("{}", jakarta()).is_none());
    }
}

/// Tes jaringan (memanggil Open-Meteo): `cargo test -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    #[test]
    #[ignore = "butuh internet"]
    fn fetches_from_open_meteo() {
        let places = super::search("Bandung").expect("geocoding");
        println!("kota: {:?}", places.first());
        let w = super::fetch(&places[0]).expect("forecast");
        println!(
            "cuaca: {}°C kode {} · {} hari",
            w.temperature,
            w.code,
            w.days.len()
        );
    }
}
