//! Indikator kamera & mikrofon sedang dipakai (titik hijau / oranye).
//!
//! Windows mencatat pemakaian di registri
//! `HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\{webcam,microphone}`:
//! sebuah aplikasi sedang memakai perangkat bila `LastUsedTimeStart > 0` dan
//! `LastUsedTimeStop == 0`. Catatan itu bisa tertinggal bila aplikasi tertutup paksa
//! saat perangkat aktif, jadi aplikasi desktop hanya dihitung bila prosesnya masih
//! berjalan. Dicek tiap 2 detik (beberapa bacaan registri) dan hanya
//! dikirim ke island saat berubah. Sama dengan sumber ikon privasi di taskbar Windows.

use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
};
use windows_core::{HSTRING, PCWSTR, PWSTR};

use super::media::friendly_app_name;

pub const EVENT: &str = "privacy-update";
const BASE: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore";

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyState {
    /// Aplikasi yang sedang memakai kamera.
    pub camera: Vec<String>,
    /// Aplikasi yang sedang memakai mikrofon.
    pub microphone: Vec<String>,
}

#[tauri::command]
pub fn privacy_state() -> PrivacyState {
    read()
}

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let mut last = PrivacyState::default();
        loop {
            let now = read();
            if now != last {
                last = now.clone();
                let _ = app.emit(EVENT, now);
            }
            thread::sleep(Duration::from_secs(2));
        }
    });
}

pub fn read() -> PrivacyState {
    PrivacyState {
        camera: in_use("webcam"),
        microphone: in_use("microphone"),
    }
}

/// Nama file exe (huruf kecil) dari semua proses yang sedang berjalan.
fn running_exes() -> std::collections::HashSet<String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    let mut out = std::collections::HashSet::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                out.insert(String::from_utf16_lossy(&entry.szExeFile[..len]).to_lowercase());
                if Process32NextW(snap, &mut entry).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// "C:#Users#x#Roblox#RobloxPlayerBeta.exe" → "robloxplayerbeta.exe"
pub fn exe_of_key(key: &str) -> String {
    key.rsplit('#').next().unwrap_or(key).to_lowercase()
}

fn in_use(capability: &str) -> Vec<String> {
    let root = format!("{BASE}\\{capability}");
    let mut apps = Vec::new();
    let mut running: Option<std::collections::HashSet<String>> = None;
    // Aplikasi paket (Store) langsung di bawah kunci, aplikasi desktop di bawah "NonPackaged".
    for key in subkeys(&root) {
        if key == "NonPackaged" {
            for exe in subkeys(&format!("{root}\\NonPackaged")) {
                if active(&format!("{root}\\NonPackaged\\{exe}"))
                    && running
                        .get_or_insert_with(running_exes)
                        .contains(&exe_of_key(&exe))
                {
                    apps.push(app_label(&exe));
                }
            }
        } else if active(&format!("{root}\\{key}")) {
            apps.push(app_label(&key));
        }
    }
    apps.sort();
    apps.dedup();
    apps
}

/// "C:#Program Files#Zoom#bin#Zoom.exe" → "Zoom"; "Microsoft.WindowsCamera_8wekyb3d8bbwe" → "WindowsCamera".
pub fn app_label(key: &str) -> String {
    let last = key.rsplit('#').next().unwrap_or(key);
    let last = last.split('_').next().unwrap_or(last);
    let last = last
        .rsplit('.')
        .find(|p| !p.eq_ignore_ascii_case("exe"))
        .unwrap_or(last);
    friendly_app_name(last)
}

fn open(path: &str) -> Option<HKEY> {
    let mut key = HKEY::default();
    let p = HSTRING::from(path);
    let rc = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(p.as_ptr()),
            Some(0),
            KEY_READ,
            &mut key,
        )
    };
    (rc == ERROR_SUCCESS).then_some(key)
}

fn subkeys(path: &str) -> Vec<String> {
    let Some(key) = open(path) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut i = 0;
    loop {
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let rc = unsafe {
            RegEnumKeyExW(
                key,
                i,
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
                None,
                None,
                None,
                None,
            )
        };
        if rc != ERROR_SUCCESS {
            break;
        }
        out.push(String::from_utf16_lossy(&buf[..len as usize]));
        i += 1;
    }
    unsafe {
        let _ = RegCloseKey(key);
    }
    out
}

fn read_u64(key: HKEY, name: &str) -> Option<u64> {
    let n = HSTRING::from(name);
    let mut value = 0u64;
    let mut size = std::mem::size_of::<u64>() as u32;
    let rc = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(n.as_ptr()),
            None,
            None,
            Some(&mut value as *mut u64 as *mut u8),
            Some(&mut size),
        )
    };
    (rc == ERROR_SUCCESS).then_some(value)
}

fn active(path: &str) -> bool {
    let Some(key) = open(path) else {
        return false;
    };
    let start = read_u64(key, "LastUsedTimeStart").unwrap_or(0);
    let stop = read_u64(key, "LastUsedTimeStop").unwrap_or(1);
    unsafe {
        let _ = RegCloseKey(key);
    }
    start > 0 && stop == 0
}

#[cfg(test)]
mod tests {
    use super::{app_label, exe_of_key, read};

    #[test]
    fn exe_name_from_key() {
        assert_eq!(
            exe_of_key(r"C:#Users#u#Roblox#RobloxPlayerBeta.exe"),
            "robloxplayerbeta.exe"
        );
    }

    #[test]
    #[ignore = "bergantung pada proses yang berjalan di mesin"]
    fn stale_entries_of_closed_apps_are_ignored() {
        // Tidak ada proses Roblox berjalan di mesin uji → tidak boleh dilaporkan.
        let state = read();
        println!("privasi: {state:?}");
        assert!(!state.microphone.iter().any(|a| a.contains("Roblox")));
    }

    #[test]
    fn labels_registry_keys_readably() {
        assert_eq!(app_label("C:#Program Files#Zoom#bin#Zoom.exe"), "Zoom");
        assert_eq!(
            app_label("C:#Users#a#AppData#Local#Discord#app-1.0#Discord.exe"),
            "Discord"
        );
        assert_eq!(
            app_label("Microsoft.WindowsCamera_8wekyb3d8bbwe"),
            "WindowsCamera"
        );
        assert_eq!(
            app_label("C:#Program Files#Google#Chrome#Application#chrome.exe"),
            "Chrome"
        );
    }
}
