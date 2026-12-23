//! Pusat kontrol: sakelar cepat seperti Action Center Windows.
//! - Wi-Fi dan Bluetooth: `Windows.Devices.Radios` (sama dengan sakelar di Pengaturan).
//! - Mode gelap: nilai registri tema Windows + siaran `ImmersiveColorSet`.
//! - Cast (Win+K) dan Proyeksikan (Win+P): panel bawaan Windows.
//! - Hotspot seluler: `NetworkOperatorTetheringManager` (API resmi).
//! - Hemat daya: ambang baterai skema daya aktif (`powercfg`, sama dengan
//!   "Nyalakan hemat daya otomatis pada" di Pengaturan) dinaikkan ke 100% saat
//!   dinyalakan, lalu dikembalikan ke nilai semula. Hanya berlaku saat memakai baterai.
//! - Lampu malam, Fokus, Mode pesawat: tidak ada API publik, jadi membuka Pengaturan.

use serde::Serialize;
use windows::Devices::Radios::{Radio, RadioAccessStatus, RadioKind, RadioState};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::{
    RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_K,
    VK_LWIN, VK_P,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE,
};
use windows_core::{HSTRING, PCWSTR};

const THEME_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ControlState {
    /// `None` bila perangkat tidak punya radio tersebut.
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub dark_mode: bool,
    /// `None` bila perangkat tidak bisa menjadi hotspot.
    pub hotspot: Option<bool>,
    pub battery_saver: bool,
    /// Sedang memakai charger (hemat daya Windows tidak aktif saat dicas).
    pub plugged: bool,
}

#[tauri::command]
pub async fn control_state() -> ControlState {
    tauri::async_runtime::spawn_blocking(|| {
        let (saver, plugged) = power_status();
        ControlState {
            wifi: radio_state(RadioKind::WiFi),
            bluetooth: radio_state(RadioKind::Bluetooth),
            dark_mode: dark_mode(),
            hotspot: hotspot_state(),
            battery_saver: saver,
            plugged,
        }
    })
    .await
    .unwrap_or(ControlState {
        wifi: None,
        bluetooth: None,
        dark_mode: false,
        hotspot: None,
        battery_saver: false,
        plugged: false,
    })
}

/// `kind` = "wifi" atau "bluetooth".
#[tauri::command]
pub async fn control_set_radio(kind: String, on: bool) -> Result<(), String> {
    let kind = match kind.as_str() {
        "wifi" => RadioKind::WiFi,
        "bluetooth" => RadioKind::Bluetooth,
        _ => return Err("Radio tidak dikenal".into()),
    };
    tauri::async_runtime::spawn_blocking(move || set_radio(kind, on))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn control_set_hotspot(on: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || set_hotspot(on))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn control_set_battery_saver(app: tauri::AppHandle, on: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || set_battery_saver(&app, on))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn control_set_dark_mode(on: bool) -> Result<(), String> {
    let value: u32 = if on { 0 } else { 1 };
    for name in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
        let key = HSTRING::from(THEME_KEY);
        let name = HSTRING::from(name);
        let rc = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                REG_DWORD.0,
                Some(&value as *const u32 as *const _),
                4,
            )
        };
        if rc.is_err() {
            return Err("Gagal mengubah tema".into());
        }
    }
    // Beri tahu aplikasi lain agar ikut berganti tema.
    let topic = HSTRING::from("ImmersiveColorSet");
    unsafe {
        let _ = SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            WPARAM(0),
            LPARAM(topic.as_ptr() as isize),
            SMTO_ABORTIFHUNG,
            200,
            None,
        );
    }
    Ok(())
}

/// Aksi sekali tekan. Nama aksi dibatasi pada daftar ini.
#[tauri::command]
pub fn control_action(action: String) -> Result<(), String> {
    let uri = match action.as_str() {
        "cast" => return win_key(VK_K),
        "project" => return win_key(VK_P),
        "lock" => {
            return unsafe { windows::Win32::System::Shutdown::LockWorkStation() }
                .map_err(|e| e.message())
        }
        "nearby" => "ms-settings:crossdevice",
        "hotspot" => "ms-settings:network-mobilehotspot",
        "nightlight" => "ms-settings:nightlight",
        "focus" => "ms-settings:focus",
        "battery" => "ms-settings:batterysaver",
        "hotspotsettings" => "ms-settings:network-mobilehotspot",
        "airplane" => "ms-settings:network-airplanemode",
        "display" => "ms-settings:display",
        "sound" => "ms-settings:sound",
        "settings" => "ms-settings:",
        _ => return Err("Aksi tidak dikenal".into()),
    };
    std::process::Command::new("explorer.exe")
        .arg(uri)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn dark_mode() -> bool {
    let key = HSTRING::from(THEME_KEY);
    let name = HSTRING::from("AppsUseLightTheme");
    let mut value: u32 = 1;
    let mut size = 4u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    rc.is_ok() && value == 0
}

fn find_radio(kind: RadioKind) -> Option<Radio> {
    let list = Radio::GetRadiosAsync().ok()?.join().ok()?;
    (0..list.Size().ok()?)
        .filter_map(|i| list.GetAt(i).ok())
        .find(|r| r.Kind().map(|k| k == kind).unwrap_or(false))
}

fn radio_state(kind: RadioKind) -> Option<bool> {
    find_radio(kind)
        .and_then(|r| r.State().ok())
        .map(|s| s == RadioState::On)
}

fn set_radio(kind: RadioKind, on: bool) -> Result<(), String> {
    let access = Radio::RequestAccessAsync()
        .and_then(|op| op.join())
        .map_err(|e| e.message())?;
    if access != RadioAccessStatus::Allowed {
        return Err("Windows tidak mengizinkan mengubah radio".into());
    }
    let radio = find_radio(kind).ok_or("Perangkat tidak ditemukan")?;
    let status = radio
        .SetStateAsync(if on { RadioState::On } else { RadioState::Off })
        .and_then(|op| op.join())
        .map_err(|e| e.message())?;
    if status == RadioAccessStatus::Allowed {
        Ok(())
    } else {
        Err("Windows menolak perubahan".into())
    }
}

/// Tekan Win + `key` (membuka panel Cast / Proyeksikan bawaan Windows).
fn win_key(key: VIRTUAL_KEY) -> Result<(), String> {
    let make = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    Default::default()
                },
                ..Default::default()
            },
        },
    };
    let inputs = [
        make(VK_LWIN, false),
        make(key, false),
        make(key, true),
        make(VK_LWIN, true),
    ];
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("Gagal mengirim pintasan".into())
    }
}

/// Tes perangkat: `cargo test --lib control::device -- --ignored --nocapture` (hanya membaca).
#[cfg(test)]
mod device {
    #[test]
    #[ignore = "butuh perangkat asli"]
    fn reads_state() {
        println!(
            "wifi={:?} bt={:?} gelap={}",
            super::radio_state(super::RadioKind::WiFi),
            super::radio_state(super::RadioKind::Bluetooth),
            super::dark_mode()
        );
    }
}

// ---------------------------------------------------------------- hotspot

fn tethering() -> Option<windows::Networking::NetworkOperators::NetworkOperatorTetheringManager> {
    use windows::Networking::Connectivity::NetworkInformation;
    use windows::Networking::NetworkOperators::{
        NetworkOperatorTetheringManager, TetheringCapability,
    };
    let profile = NetworkInformation::GetInternetConnectionProfile().ok()?;
    let capable =
        NetworkOperatorTetheringManager::GetTetheringCapabilityFromConnectionProfile(&profile)
            .ok()?;
    if capable != TetheringCapability::Enabled {
        return None;
    }
    NetworkOperatorTetheringManager::CreateFromConnectionProfile(&profile).ok()
}

fn hotspot_state() -> Option<bool> {
    use windows::Networking::NetworkOperators::TetheringOperationalState;
    let state = tethering()?.TetheringOperationalState().ok()?;
    Some(state == TetheringOperationalState::On)
}

fn set_hotspot(on: bool) -> Result<(), String> {
    use windows::Networking::NetworkOperators::TetheringOperationStatus;
    let manager = tethering().ok_or("Hotspot tidak tersedia (butuh koneksi internet aktif)")?;
    let op = if on {
        manager.StartTetheringAsync()
    } else {
        manager.StopTetheringAsync()
    };
    let result = op.and_then(|o| o.join()).map_err(|e| e.message())?;
    let status = result.Status().map_err(|e| e.message())?;
    if status == TetheringOperationStatus::Success {
        Ok(())
    } else {
        let msg = result
            .AdditionalErrorMessage()
            .map(|m| m.to_string_lossy())
            .unwrap_or_default();
        Err(if msg.is_empty() {
            format!("Hotspot gagal ({})", status.0)
        } else {
            msg
        })
    }
}

// ---------------------------------------------------------------- hemat daya

/// (hemat daya aktif, sedang dicas)
fn power_status() -> (bool, bool) {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut st = SYSTEM_POWER_STATUS::default();
    if unsafe { GetSystemPowerStatus(&mut st) }.is_err() {
        return (false, false);
    }
    (st.SystemStatusFlag == 1, st.ACLineStatus == 1)
}

fn powercfg(args: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("powercfg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err("powercfg gagal".into())
    }
}

/// Ambang baterai (DC) untuk hemat daya otomatis, dari keluaran `powercfg /q`.
pub fn parse_threshold(output: &str) -> Option<u32> {
    output.lines().rev().find_map(|l| {
        l.split("0x")
            .nth(1)
            .and_then(|hex| u32::from_str_radix(hex.trim(), 16).ok())
    })
}

fn set_battery_saver(app: &tauri::AppHandle, on: bool) -> Result<(), String> {
    let query = [
        "/qh",
        "SCHEME_CURRENT",
        "SUB_ENERGYSAVER",
        "ESBATTTHRESHOLD",
    ];
    let current = parse_threshold(&powercfg(&query)?).unwrap_or(20);
    let target = if on {
        // Simpan ambang semula agar bisa dikembalikan.
        if current < 100 {
            let _ = super::store::write(
                app,
                "battery-saver",
                &serde_json::json!({ "threshold": current }),
            );
        }
        100
    } else {
        super::store::read(app, "battery-saver")
            .and_then(|v| v["threshold"].as_u64())
            .map(|v| v as u32)
            .filter(|v| *v < 100)
            .unwrap_or(20)
    };
    let value = target.to_string();
    powercfg(&[
        "/setdcvalueindex",
        "SCHEME_CURRENT",
        "SUB_ENERGYSAVER",
        "ESBATTTHRESHOLD",
        &value,
    ])?;
    powercfg(&["/setactive", "SCHEME_CURRENT"])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_powercfg_threshold() {
        let out = "Power Setting GUID: e69653ca-...  (Energy Saver battery threshold)\n    Current AC Power Setting Index: 0x00000000\n    Current DC Power Setting Index: 0x00000014\n";
        assert_eq!(super::parse_threshold(out), Some(20));
    }
}
