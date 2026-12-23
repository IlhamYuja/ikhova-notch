//! File shelf: tempat file sementara. Hanya menyimpan path (file tidak disalin, FR-SHF-01).
//! Daftar disimpan frontend lewat `store` (kunci `shelf`); modul ini membaca info file,
//! membuka/menampilkan file, menyalin ke clipboard, dan memulai drag keluar ke Explorer.

use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::clipboard;
use crate::island::window::ISLAND;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShelfFile {
    pub path: String,
    pub name: String,
    /// Ekstensi huruf besar, mis. "PDF"; "FOLDER" untuk folder.
    pub ext: String,
    pub size: u64,
    pub exists: bool,
}

pub fn describe(path: &str) -> ShelfFile {
    let p = Path::new(path);
    let meta = std::fs::metadata(p).ok();
    let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
    ShelfFile {
        path: path.to_string(),
        name: p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string()),
        ext: if is_dir {
            "FOLDER".into()
        } else {
            p.extension()
                .map(|e| e.to_string_lossy().to_uppercase())
                .unwrap_or_default()
        },
        size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
        exists: meta.is_some(),
    }
}

#[tauri::command]
pub fn shelf_describe(paths: Vec<String>) -> Vec<ShelfFile> {
    paths.iter().map(|p| describe(p)).collect()
}

#[tauri::command]
pub fn shelf_open(path: String) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(&path)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Tampilkan file di Explorer (terpilih).
#[tauri::command]
pub fn shelf_reveal(path: String) -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{path}"))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn shelf_copy(paths: Vec<String>) -> Result<(), String> {
    clipboard::set_files(&paths)
}

/// Mulai drag file keluar dari island ke Explorer/aplikasi lain (OLE DoDragDrop, thread UI).
#[tauri::command]
pub fn shelf_drag_out(app: AppHandle, paths: Vec<String>) -> Result<(), String> {
    let files: Vec<PathBuf> = paths
        .iter()
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();
    if files.is_empty() {
        return Err("File tidak ditemukan".into());
    }
    let handle = app.clone();
    app.run_on_main_thread(move || {
        if let Some(window) = handle.get_webview_window(ISLAND) {
            let icon = drag::Image::Raw(include_bytes!("../../icons/32x32.png").to_vec());
            let _ = drag::start_drag(
                &window,
                drag::DragItem::Files(files),
                icon,
                |_result, _pos| {},
                drag::Options::default(),
            );
        }
    })
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::describe;

    #[test]
    fn describes_missing_files_without_panicking() {
        let f = describe("C:\\tidak\\ada\\laporan.final.PDF");
        assert_eq!(f.name, "laporan.final.PDF");
        assert_eq!(f.ext, "PDF");
        assert!(!f.exists);
        assert_eq!(f.size, 0);
    }
}
