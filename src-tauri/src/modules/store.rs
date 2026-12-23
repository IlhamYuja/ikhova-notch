//! Penyimpanan data lokal sederhana: satu file JSON per kunci di
//! `%APPDATA%\dev.winisland.app\data\<kunci>.json` (catatan, to-do, pengingat).
//! Ditulis atomik (file sementara lalu rename) agar tidak rusak saat listrik mati.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;
use tauri::{AppHandle, Manager};

pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 32
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn path_for(app: &AppHandle, key: &str) -> Result<PathBuf, String> {
    if !valid_key(key) {
        return Err(format!("Kunci tidak valid: {key}"));
    }
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("data");
    Ok(dir.join(format!("{key}.json")))
}

/// Baca nilai; `None` bila belum ada atau rusak.
pub fn read(app: &AppHandle, key: &str) -> Option<Value> {
    let path = path_for(app, key).ok()?;
    serde_json::from_str(&fs::read_to_string(path).ok()?).ok()
}

pub fn write(app: &AppHandle, key: &str, value: &Value) -> Result<(), String> {
    let path = path_for(app, key)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    fs::write(&tmp, body).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn store_get(app: AppHandle, key: String) -> Result<Value, String> {
    path_for(&app, &key)?;
    Ok(read(&app, &key).unwrap_or(Value::Null))
}

#[tauri::command]
pub fn store_set(app: AppHandle, key: String, value: Value) -> Result<(), String> {
    write(&app, &key, &value)
}

#[cfg(test)]
mod tests {
    use super::valid_key;

    #[test]
    fn keys_cannot_escape_the_data_folder() {
        assert!(valid_key("notes"));
        assert!(valid_key("todos_2"));
        assert!(!valid_key(""));
        assert!(!valid_key("../settings"));
        assert!(!valid_key("a/b"));
        assert!(!valid_key("Notes"));
        assert!(!valid_key(&"x".repeat(33)));
    }
}
