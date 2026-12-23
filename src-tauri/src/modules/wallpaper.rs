//! Ganti wallpaper: dari folder pilihan (berurutan) atau gambar harian Bing,
//! manual atau otomatis (slideshow). Lewat `IDesktopWallpaper` resmi Windows.
//! - Per monitor: tiap monitor aktif mendapat gambar berbeda (folder: gambar berurutan,
//!   Bing: gambar hari-hari sebelumnya).
//! - Jadwal siang/malam: dua gambar pilihan yang dipasang otomatis pada jam tertentu;
//!   saat aktif, slideshow diabaikan.
//!
//! Pengaturan disimpan di store `wallpaper`.

use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::{AppHandle, Manager};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED, COINIT_MULTITHREADED,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    DesktopWallpaper, FileOpenDialog, IDesktopWallpaper, IFileOpenDialog, FOS_FILEMUSTEXIST,
    FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows_core::PWSTR;
use windows_core::{HSTRING, PCWSTR};

use super::{net, store};

const IMAGE_EXT: [&str; 5] = ["jpg", "jpeg", "png", "bmp", "webp"];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WallpaperSettings {
    pub folder: Option<String>,
    /// "folder" atau "bing"
    pub source: String,
    /// "off", "30m", "1h", "1d"
    pub interval: String,
    pub index: usize,
    pub last_change: i64,
    /// Nama gambar terakhir, untuk ditampilkan.
    pub current: Option<String>,
    /// Gambar berbeda di tiap monitor.
    pub per_monitor: bool,
    /// Jadwal siang/malam aktif.
    pub schedule: bool,
    pub day_image: Option<String>,
    pub night_image: Option<String>,
    /// "HH:MM" waktu lokal.
    pub day_start: String,
    pub night_start: String,
    /// "day"/"night" yang terakhir dipasang, agar tidak dipasang ulang tiap menit.
    pub applied_phase: Option<String>,
}

impl Default for WallpaperSettings {
    fn default() -> Self {
        Self {
            folder: None,
            source: "folder".into(),
            interval: "off".into(),
            index: 0,
            last_change: 0,
            current: None,
            per_monitor: false,
            schedule: false,
            day_image: None,
            night_image: None,
            day_start: "06:00".into(),
            night_start: "18:00".into(),
            applied_phase: None,
        }
    }
}

fn load(app: &AppHandle) -> WallpaperSettings {
    store::read(app, "wallpaper")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

fn save(app: &AppHandle, s: &WallpaperSettings) -> Result<(), String> {
    store::write(
        app,
        "wallpaper",
        &serde_json::to_value(s).map_err(|e| e.to_string())?,
    )
}

pub fn interval_ms(interval: &str) -> Option<i64> {
    match interval {
        "30m" => Some(30 * 60_000),
        "1h" => Some(60 * 60_000),
        "1d" => Some(24 * 60 * 60_000),
        _ => None,
    }
}

/// "06:30" → 390 menit. `None` bila formatnya salah.
pub fn parse_hhmm(v: &str) -> Option<u32> {
    let (h, m) = v.split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// Siang bila `now` berada di [day, night), dengan dukungan rentang yang melewati tengah malam.
pub fn is_day(now: u32, day: u32, night: u32) -> bool {
    if day <= night {
        now >= day && now < night
    } else {
        now >= day || now < night
    }
}

fn local_minutes() -> u32 {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + super::capture::local_offset_secs();
    (secs.rem_euclid(86_400) / 60) as u32
}

// ---------------------------------------------------------------- perintah

#[tauri::command]
pub fn wallpaper_settings(app: AppHandle) -> WallpaperSettings {
    load(&app)
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperChange {
    pub source: Option<String>,
    pub interval: Option<String>,
    pub per_monitor: Option<bool>,
    pub schedule: Option<bool>,
    pub day_start: Option<String>,
    pub night_start: Option<String>,
}

#[tauri::command]
pub fn wallpaper_update(
    app: AppHandle,
    change: WallpaperChange,
) -> Result<WallpaperSettings, String> {
    let WallpaperChange {
        source,
        interval,
        per_monitor,
        schedule,
        day_start,
        night_start,
    } = change;
    let mut s = load(&app);
    if let Some(v) = per_monitor {
        s.per_monitor = v;
    }
    if let Some(v) = schedule {
        s.schedule = v;
        s.applied_phase = None; // pasang segera pada putaran berikutnya
    }
    if let Some(v) = day_start.filter(|v| parse_hhmm(v).is_some()) {
        s.day_start = v;
        s.applied_phase = None;
    }
    if let Some(v) = night_start.filter(|v| parse_hhmm(v).is_some()) {
        s.night_start = v;
        s.applied_phase = None;
    }
    if let Some(src) = source.filter(|v| v == "folder" || v == "bing") {
        s.source = src;
    }
    if let Some(i) = interval.filter(|v| v == "off" || interval_ms(v).is_some()) {
        s.interval = i;
    }
    save(&app, &s)?;
    Ok(s)
}

/// Dialog pilih folder (thread STA tersendiri).
#[tauri::command]
pub async fn wallpaper_pick_folder(app: AppHandle) -> Result<Option<String>, String> {
    let picked =
        tauri::async_runtime::spawn_blocking(|| pick_folder_titled("Pilih folder wallpaper"))
            .await
            .map_err(|e| e.to_string())??;
    if let Some(folder) = &picked {
        let mut s = load(&app);
        s.folder = Some(folder.clone());
        s.source = "folder".into();
        s.index = 0;
        save(&app, &s)?;
    }
    Ok(picked)
}

/// Pilih gambar untuk jadwal siang (`which = "day"`) atau malam (`"night"`).
#[tauri::command]
pub async fn wallpaper_pick_image(
    app: AppHandle,
    which: String,
) -> Result<WallpaperSettings, String> {
    let picked = tauri::async_runtime::spawn_blocking(pick_image)
        .await
        .map_err(|e| e.to_string())??;
    let mut s = load(&app);
    if let Some(path) = picked {
        match which.as_str() {
            "day" => s.day_image = Some(path),
            "night" => s.night_image = Some(path),
            _ => return Err("Pilihan tidak dikenal".into()),
        }
        s.applied_phase = None;
        save(&app, &s)?;
        if s.schedule {
            let handle = app.clone();
            let _ = tauri::async_runtime::spawn_blocking(move || apply_schedule(&handle)).await;
            s = load(&app);
        }
    }
    Ok(s)
}

/// Jumlah monitor aktif yang bisa diberi wallpaper sendiri.
#[tauri::command]
pub async fn wallpaper_monitor_count() -> usize {
    tauri::async_runtime::spawn_blocking(|| monitors().map(|m| m.len()).unwrap_or(1))
        .await
        .unwrap_or(1)
}

/// Ganti ke wallpaper berikutnya sesuai sumber. Mengembalikan nama gambar.
#[tauri::command]
pub async fn wallpaper_next(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || next(&app))
        .await
        .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------- slideshow

pub fn start(app: AppHandle) {
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(60));
        let s = load(&app);
        if s.schedule {
            if let Err(e) = apply_schedule(&app) {
                eprintln!("[wallpaper] jadwal gagal: {e}");
            }
            continue;
        }
        if let Some(every) = interval_ms(&s.interval) {
            if now_ms() - s.last_change >= every {
                if let Err(e) = next(&app) {
                    eprintln!("[wallpaper] slideshow gagal: {e}");
                }
            }
        }
    });
}

// ---------------------------------------------------------------- inti

/// Pasang gambar siang/malam bila fasenya berganti (atau belum pernah dipasang).
fn apply_schedule(app: &AppHandle) -> Result<(), String> {
    let mut s = load(app);
    let (Some(day), Some(night)) = (parse_hhmm(&s.day_start), parse_hhmm(&s.night_start)) else {
        return Ok(());
    };
    let phase = if is_day(local_minutes(), day, night) {
        "day"
    } else {
        "night"
    };
    if s.applied_phase.as_deref() == Some(phase) {
        return Ok(());
    }
    let image = if phase == "day" {
        &s.day_image
    } else {
        &s.night_image
    };
    let Some(image) = image.clone() else {
        return Ok(());
    };
    let path = PathBuf::from(&image);
    if !path.exists() {
        return Err(format!("Gambar {phase} tidak ditemukan"));
    }
    set_wallpaper(&path, None)?;
    s.applied_phase = Some(phase.into());
    s.current = path.file_name().map(|n| n.to_string_lossy().into_owned());
    s.last_change = now_ms();
    save(app, &s)
}

fn next(app: &AppHandle) -> Result<String, String> {
    let mut s = load(app);
    let screens = if s.per_monitor {
        monitors().unwrap_or_default()
    } else {
        Vec::new()
    };
    let count = screens.len().max(1);
    let paths: Vec<PathBuf> = if s.source == "bing" {
        (0..count)
            .map(|i| bing_day(app, i))
            .collect::<Result<_, _>>()?
    } else {
        let folder = s.folder.clone().ok_or("Pilih folder wallpaper dulu")?;
        let images = list_images(Path::new(&folder));
        if images.is_empty() {
            return Err("Tidak ada gambar di folder itu".into());
        }
        s.index = (s.index + 1) % images.len();
        (0..count)
            .map(|i| images[(s.index + i) % images.len()].clone())
            .collect()
    };
    if screens.len() > 1 {
        for (monitor, path) in screens.iter().zip(&paths) {
            set_wallpaper(path, Some(monitor))?;
        }
        // Lanjutkan setelah gambar terakhir yang dipakai.
        s.index += screens.len() - 1;
    } else {
        set_wallpaper(&paths[0], None)?;
    }
    s.applied_phase = None;
    let path = &paths[0];
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    s.last_change = now_ms();
    s.current = Some(name.clone());
    save(app, &s)?;
    Ok(name)
}

pub fn list_images(folder: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|rd| {
            rd.filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.extension()
                        .map(|e| IMAGE_EXT.contains(&e.to_string_lossy().to_lowercase().as_str()))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

fn desktop_wallpaper() -> Result<IDesktopWallpaper, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL).map_err(|e| e.message())
    }
}

/// Monitor aktif (path perangkat). Monitor yang terputus dilewati.
fn monitors() -> Result<Vec<HSTRING>, String> {
    let wallpaper = desktop_wallpaper()?;
    let mut out = Vec::new();
    unsafe {
        let count = wallpaper
            .GetMonitorDevicePathCount()
            .map_err(|e| e.message())?;
        for i in 0..count {
            let Ok(id) = wallpaper.GetMonitorDevicePathAt(i) else {
                continue;
            };
            let path = take_pwstr(id);
            let hs = HSTRING::from(path.as_str());
            if wallpaper.GetMonitorRECT(&hs).is_ok() {
                out.push(hs);
            }
        }
    }
    Ok(out)
}

fn take_pwstr(p: PWSTR) -> String {
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

/// `monitor` None = semua monitor.
fn set_wallpaper(path: &Path, monitor: Option<&HSTRING>) -> Result<(), String> {
    let wide = HSTRING::from(path.as_os_str());
    let wallpaper = desktop_wallpaper()?;
    unsafe {
        match monitor {
            Some(m) => wallpaper.SetWallpaper(m, &wide),
            None => wallpaper.SetWallpaper(PCWSTR::null(), &wide),
        }
        .map_err(|e| e.message())
    }
}

/// Gambar Bing `days_ago` hari lalu (0 = hari ini), diunduh sekali ke folder data aplikasi.
fn bing_day(app: &AppHandle, days_ago: usize) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("wallpapers");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let json: Value = serde_json::from_str(&net::get_string(&format!(
        "https://www.bing.com/HPImageArchive.aspx?format=js&idx={}&n=1&mkt=en-US",
        days_ago.min(7)
    ))?)
    .map_err(|e| e.to_string())?;
    let image = &json["images"][0];
    let date = image["startdate"].as_str().unwrap_or("hari-ini");
    let file = dir.join(format!("bing-{date}.jpg"));
    if !file.exists() {
        let url = image["url"].as_str().ok_or("Format Bing tidak dikenal")?;
        let bytes = net::get_bytes(&format!("https://www.bing.com{url}"), 20 * 1024 * 1024)?;
        std::fs::write(&file, bytes).map_err(|e| e.to_string())?;
    }
    Ok(file)
}

fn pick_image() -> Result<Option<String>, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| e.message())?;
        let options = dialog.GetOptions().map_err(|e| e.message())?;
        dialog
            .SetOptions(options | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM)
            .map_err(|e| e.message())?;
        let name = HSTRING::from("Gambar");
        let spec = HSTRING::from("*.jpg;*.jpeg;*.png;*.bmp;*.webp");
        let filters = [COMDLG_FILTERSPEC {
            pszName: PCWSTR(name.as_ptr()),
            pszSpec: PCWSTR(spec.as_ptr()),
        }];
        let _ = dialog.SetFileTypes(&filters);
        let _ = dialog.SetTitle(&HSTRING::from("Pilih gambar wallpaper"));
        if dialog.Show(None).is_err() {
            return Ok(None);
        }
        let item = dialog.GetResult().map_err(|e| e.message())?;
        let path = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| e.message())?;
        Ok(Some(take_pwstr(path)))
    }
}

/// Dialog pilih folder Windows (dipakai juga oleh pustaka musik). Jalankan di thread sendiri.
pub(crate) fn pick_folder_titled(title: &str) -> Result<Option<String>, String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| e.message())?;
        let options = dialog.GetOptions().map_err(|e| e.message())?;
        dialog
            .SetOptions(options | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
            .map_err(|e| e.message())?;
        let _ = dialog.SetTitle(&HSTRING::from(title));
        if dialog.Show(None).is_err() {
            return Ok(None); // dibatalkan
        }
        let item = dialog.GetResult().map_err(|e| e.message())?;
        let name = item
            .GetDisplayName(SIGDN_FILESYSPATH)
            .map_err(|e| e.message())?;
        let path = name.to_string().unwrap_or_default();
        CoTaskMemFree(Some(name.0 as *const _));
        Ok(Some(path))
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intervals_are_parsed() {
        assert_eq!(interval_ms("30m"), Some(1_800_000));
        assert_eq!(interval_ms("1d"), Some(86_400_000));
        assert_eq!(interval_ms("off"), None);
        assert_eq!(interval_ms("5m"), None);
    }

    #[test]
    fn day_night_phase_handles_midnight() {
        assert_eq!(parse_hhmm("06:30"), Some(390));
        assert_eq!(parse_hhmm("24:00"), None);
        assert_eq!(parse_hhmm("abc"), None);
        // siang 06:00–18:00
        assert!(is_day(12 * 60, 360, 1080));
        assert!(!is_day(20 * 60, 360, 1080));
        assert!(!is_day(5 * 60, 360, 1080));
        // "siang" yang melewati tengah malam (mis. pekerja malam): 20:00–04:00
        assert!(is_day(23 * 60, 1200, 240));
        assert!(is_day(60, 1200, 240));
        assert!(!is_day(12 * 60, 1200, 240));
    }

    #[test]
    fn lists_only_images_sorted() {
        let dir = std::env::temp_dir().join(format!("winisland-wp-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        for f in ["b.JPG", "a.png", "catatan.txt", "c.webp"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        let names: Vec<String> = list_images(&dir)
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["a.png", "b.JPG", "c.webp"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
