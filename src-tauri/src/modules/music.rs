//! Pustaka musik lokal: memindai folder (bawaan: Musik dan Unduhan) untuk file audio
//! dan membaca judul, artis, album, serta durasi lewat property store Windows
//! (data yang sama dengan kolom File Explorer). Pemutarannya sendiri di frontend
//! (elemen audio WebView2) lewat protokol `asset:`, yang hanya diizinkan untuk
//! folder pustaka.
//!
//! Hasil baca metadata disimpan di store `music-cache` (per path + waktu ubah),
//! jadi pemindaian berikutnya hanya membaca file baru.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_Media_Duration, PKEY_Music_AlbumTitle, PKEY_Music_Artist, PKEY_Title,
};
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantClear, PropVariantToStringAlloc, PropVariantToUInt64,
};
use windows::Win32::UI::Shell::PropertiesSystem::{
    IPropertyStore, SHGetPropertyStoreFromParsingName, GPS_DEFAULT,
};
use windows_core::HSTRING;

use super::store;

pub const AUDIO_EXT: [&str; 8] = ["mp3", "m4a", "aac", "flac", "wav", "ogg", "opus", "wma"];
const MAX_TRACKS: usize = 5000;
const MAX_DEPTH: usize = 6;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Track {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    /// Folder pustaka asal lagu.
    pub folder: String,
    #[serde(default)]
    pub modified: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    pub path: String,
    pub name: String,
    pub count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub folders: Vec<Folder>,
    pub tracks: Vec<Track>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    folders: Vec<String>,
    initialized: bool,
}

fn load_settings(app: &AppHandle) -> Settings {
    let mut s: Settings = store::read(app, "music")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    if !s.initialized {
        // Folder bawaan: Musik dan Unduhan (banyak orang menyimpan lagu di Unduhan).
        let path = app.path();
        s.folders = [path.audio_dir(), path.download_dir()]
            .into_iter()
            .flatten()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        s.initialized = true;
        let _ = save_settings(app, &s);
    }
    s
}

fn save_settings(app: &AppHandle, s: &Settings) -> Result<(), String> {
    store::write(
        app,
        "music",
        &serde_json::to_value(s).map_err(|e| e.to_string())?,
    )
}

/// Izinkan protokol `asset:` membaca folder pustaka (dipanggil saat start dan saat menambah folder).
pub fn allow_folders(app: &AppHandle) {
    let scope = app.asset_protocol_scope();
    for f in load_settings(app).folders {
        let _ = scope.allow_directory(&f, true);
    }
}

// ---------------------------------------------------------------- perintah

#[tauri::command]
pub async fn music_library(app: AppHandle) -> Result<Library, String> {
    tauri::async_runtime::spawn_blocking(move || scan(&app))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn music_add_folder(app: AppHandle) -> Result<Option<Library>, String> {
    let picked = tauri::async_runtime::spawn_blocking(|| {
        super::wallpaper::pick_folder_titled("Pilih folder musik")
    })
    .await
    .map_err(|e| e.to_string())??;
    let Some(folder) = picked else {
        return Ok(None);
    };
    let mut s = load_settings(&app);
    if !s.folders.iter().any(|f| f.eq_ignore_ascii_case(&folder)) {
        s.folders.push(folder.clone());
        save_settings(&app, &s)?;
    }
    let _ = app.asset_protocol_scope().allow_directory(&folder, true);
    music_library(app).await.map(Some)
}

#[tauri::command]
pub async fn music_remove_folder(app: AppHandle, path: String) -> Result<Library, String> {
    let mut s = load_settings(&app);
    s.folders.retain(|f| f != &path);
    save_settings(&app, &s)?;
    music_library(app).await
}

// ---------------------------------------------------------------- pemindaian

fn scan(app: &AppHandle) -> Library {
    super::audio::com_init();
    let settings = load_settings(app);
    let mut cache: HashMap<String, Track> = store::read(app, "music-cache")
        .and_then(|v| serde_json::from_value::<Vec<Track>>(v).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|t| (t.path.clone(), t))
        .collect();

    let mut tracks = Vec::new();
    let mut folders = Vec::new();
    for folder in &settings.folders {
        let mut files = Vec::new();
        collect(Path::new(folder), 0, &mut files);
        let before = tracks.len();
        for file in files {
            if tracks.len() >= MAX_TRACKS {
                break;
            }
            let path = file.to_string_lossy().into_owned();
            let modified = std::fs::metadata(&file)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let track = match cache.remove(&path) {
                Some(t) if t.modified == modified => Track {
                    folder: folder.clone(),
                    ..t
                },
                _ => read_track(&file, folder, modified),
            };
            tracks.push(track);
        }
        folders.push(Folder {
            name: folder_name(folder),
            path: folder.clone(),
            count: tracks.len() - before,
        });
    }
    // Lagu yang sama bisa ada di dua folder yang saling bersarang.
    let mut seen = std::collections::HashSet::new();
    tracks.retain(|t| seen.insert(t.path.to_lowercase()));
    tracks.sort_by_key(|t| t.title.to_lowercase());
    let _ = store::write(
        app,
        "music-cache",
        &serde_json::to_value(&tracks).unwrap_or_default(),
    );
    Library { folders, tracks }
}

fn collect(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_DEPTH || out.len() >= MAX_TRACKS {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            // Lewati folder tersembunyi/sistem seperti ".git" atau "node_modules".
            let name = entry.file_name().to_string_lossy().to_lowercase();
            if !name.starts_with('.') && name != "node_modules" {
                collect(&path, depth + 1, out);
            }
        } else if is_audio(&path) {
            out.push(path);
        }
    }
}

pub fn is_audio(path: &Path) -> bool {
    path.extension()
        .map(|e| AUDIO_EXT.contains(&e.to_string_lossy().to_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn folder_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

/// Judul dari nama file bila tag kosong: "01 - Artis - Judul_lagu.mp3" → "Artis - Judul lagu".
pub fn title_from_file(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let cleaned = stem.replace('_', " ");
    let trimmed = cleaned
        .trim_start_matches(|c: char| c.is_ascii_digit())
        .trim_start_matches([' ', '-', '.']);
    let out = if trimmed.is_empty() {
        cleaned.trim()
    } else {
        trimmed.trim()
    };
    out.to_string()
}

fn read_track(path: &Path, folder: &str, modified: u64) -> Track {
    let (mut title, mut artist, mut album, mut duration_ms) =
        (String::new(), String::new(), String::new(), 0);
    unsafe {
        if let Ok(store) = SHGetPropertyStoreFromParsingName::<_, _, IPropertyStore>(
            &HSTRING::from(path.as_os_str()),
            None,
            GPS_DEFAULT,
        ) {
            title = prop_string(&store, &PKEY_Title);
            artist = prop_string(&store, &PKEY_Music_Artist);
            album = prop_string(&store, &PKEY_Music_AlbumTitle);
            if let Ok(mut v) = store.GetValue(&PKEY_Media_Duration) {
                // satuan 100 ns
                duration_ms = PropVariantToUInt64(&v).unwrap_or(0) / 10_000;
                let _ = PropVariantClear(&mut v);
            }
        }
    }
    if title.trim().is_empty() {
        title = title_from_file(path);
    }
    Track {
        path: path.to_string_lossy().into_owned(),
        title,
        artist,
        album,
        duration_ms,
        folder: folder.to_string(),
        modified,
    }
}

unsafe fn prop_string(
    store: &IPropertyStore,
    key: &windows::Win32::Foundation::PROPERTYKEY,
) -> String {
    unsafe {
        let Ok(mut v) = store.GetValue(key) else {
            return String::new();
        };
        let out = match PropVariantToStringAlloc(&v) {
            Ok(p) if !p.is_null() => {
                let s = p.to_string().unwrap_or_default();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            }
            _ => String::new(),
        };
        let _ = PropVariantClear(&mut v);
        out.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_from_file_names() {
        assert_eq!(
            title_from_file(Path::new(r"C:\m\01 - Hindia - Evaluasi.mp3")),
            "Hindia - Evaluasi"
        );
        assert_eq!(
            title_from_file(Path::new(r"C:\m\lagu_santai.m4a")),
            "lagu santai"
        );
        assert_eq!(title_from_file(Path::new(r"C:\m\1989.mp3")), "1989");
    }

    #[test]
    fn audio_extensions() {
        assert!(is_audio(Path::new("a.MP3")));
        assert!(is_audio(Path::new("b.flac")));
        assert!(!is_audio(Path::new("c.mp4")));
        assert!(!is_audio(Path::new("d")));
    }
}

/// Tes perangkat: `cargo test --lib music::device -- --ignored --nocapture`.
#[cfg(test)]
mod device {
    #[test]
    #[ignore = "butuh file musik asli"]
    fn reads_downloads() {
        super::super::audio::com_init();
        let dir = std::path::PathBuf::from(std::env::var("USERPROFILE").unwrap()).join("Downloads");
        let mut files = Vec::new();
        super::collect(&dir, 0, &mut files);
        println!("file audio: {}", files.len());
        for f in files.iter().take(5) {
            let t = super::read_track(f, "", 0);
            println!(
                "{} | {} | {} | {} ms",
                t.title, t.artist, t.album, t.duration_ms
            );
            if let Some(thumb) = super::super::thumbs::thumbnail(&t.path, 96) {
                println!("  cover: {} byte", thumb.len());
            }
        }
    }
}
