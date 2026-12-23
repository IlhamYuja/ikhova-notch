//! Status koneksi untuk notifikasi singkat di island:
//! - Wi-Fi/internet: event `NetworkInformation.NetworkStatusChanged`.
//! - Bluetooth: `DeviceWatcher` untuk perangkat Bluetooth (klasik + LE) yang tersambung.
//!   Event sebelum enumerasi awal selesai diabaikan, agar tidak ada notifikasi saat start.
//! - Baterai Bluetooth: properti `DEVPKEY_Bluetooth_Battery` pada devnode BTHENUM/BTHLE
//!   (nilai yang juga dipakai Pengaturan Windows), dicocokkan lewat alamat MAC.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Devices::Bluetooth::{BluetoothConnectionStatus, BluetoothDevice, BluetoothLEDevice};
use windows::Devices::Enumeration::{DeviceInformation, DeviceInformationKind, DeviceWatcher};
use windows::Foundation::{IPropertyValue, TypedEventHandler};
use windows::Networking::Connectivity::{
    NetworkConnectivityLevel, NetworkInformation, NetworkStatusChangedEventHandler,
};
use windows_collections::IIterable;
use windows_core::{Interface, HSTRING};

pub const NETWORK_EVENT: &str = "network-update";
pub const BLUETOOTH_EVENT: &str = "bluetooth-update";
pub const BLUETOOTH_LOW_EVENT: &str = "bluetooth-battery-low";

/// DEVPKEY_Bluetooth_Battery: persentase baterai (u8) yang dilaporkan perangkat.
const BATTERY_KEY: &str = "{104EA319-6EE2-4701-BD47-8DDBF425BBE5} 2";
/// Peringatan baterai Bluetooth lemah di/di bawah nilai ini.
const BT_LOW: u8 = 20;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NetworkState {
    pub connected: bool,
    pub wifi: bool,
    /// Nama jaringan Wi-Fi bila terhubung lewat Wi-Fi.
    pub ssid: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothEvent {
    pub name: String,
    pub connected: bool,
    pub battery: Option<u8>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BluetoothInfo {
    pub name: String,
    /// Alamat MAC, 12 digit heksadesimal huruf besar.
    pub address: String,
    pub battery: Option<u8>,
}

/// Ambil alamat MAC (12 heksa) dari instance id devnode, mis.
/// `BTHENUM\{...}_LOCALMFG&0002\7&2D35&0&F4B62DAAC2EB_C00000000` atau `BTHLE\DEV_F4B62DAAC2EB\...`.
pub fn mac_from_instance(id: &str) -> Option<String> {
    id.split(['\\', '&', '_', '#', '-', '{', '}'])
        .rfind(|t| t.len() == 12 && t.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|t| t.to_ascii_uppercase())
}

/// MAC → baterai, untuk semua perangkat Bluetooth yang pernah melaporkannya.
fn battery_by_mac() -> HashMap<String, u8> {
    let mut out = HashMap::new();
    let mut run = || -> windows_core::Result<()> {
        let props = IIterable::<HSTRING>::from(vec![HSTRING::from(BATTERY_KEY)]);
        let aqs = HSTRING::from(r#"System.Devices.DeviceInstanceId:~<"BTH""#);
        let list = DeviceInformation::FindAllAsyncWithKindAqsFilterAndAdditionalProperties(
            &aqs,
            &props,
            DeviceInformationKind::Device,
        )?
        .join()?;
        for i in 0..list.Size()? {
            let info = list.GetAt(i)?;
            let map = info.Properties()?;
            let key = HSTRING::from(BATTERY_KEY);
            if !map.HasKey(&key).unwrap_or(false) {
                continue;
            }
            let Ok(value) = map.Lookup(&key) else {
                continue;
            };
            let Ok(pv) = value.cast::<IPropertyValue>() else {
                continue;
            };
            let (Ok(level), Some(mac)) = (
                pv.GetUInt8(),
                mac_from_instance(&info.Id()?.to_string_lossy()),
            ) else {
                continue;
            };
            // Satu perangkat bisa punya beberapa devnode: ambil nilai terkecil (paling hati-hati).
            out.entry(mac)
                .and_modify(|v: &mut u8| *v = (*v).min(level))
                .or_insert(level.min(100));
        }
        Ok(())
    };
    let _ = run();
    out
}

/// Perangkat Bluetooth yang sedang tersambung, beserta baterainya bila diketahui.
pub fn connected_devices() -> Vec<BluetoothInfo> {
    let battery = battery_by_mac();
    let mut seen = HashMap::<String, BluetoothInfo>::new();
    let classic = BluetoothDevice::GetDeviceSelectorFromConnectionStatus(
        BluetoothConnectionStatus::Connected,
    );
    let le = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
        BluetoothConnectionStatus::Connected,
    );
    for (selector, is_le) in [(classic, false), (le, true)] {
        let Ok(selector) = selector else { continue };
        let Ok(list) = DeviceInformation::FindAllAsyncAqsFilter(&selector).and_then(|op| op.join())
        else {
            continue;
        };
        for i in 0..list.Size().unwrap_or(0) {
            let Ok(info) = list.GetAt(i) else { continue };
            let (Ok(id), Ok(name)) = (info.Id(), info.Name()) else {
                continue;
            };
            let address = if is_le {
                BluetoothLEDevice::FromIdAsync(&id)
                    .and_then(|op| op.join())
                    .and_then(|d| d.BluetoothAddress())
            } else {
                BluetoothDevice::FromIdAsync(&id)
                    .and_then(|op| op.join())
                    .and_then(|d| d.BluetoothAddress())
            };
            let Ok(address) = address else { continue };
            let address = format!("{address:012X}");
            let name = name.to_string_lossy();
            if name.is_empty() {
                continue;
            }
            seen.entry(address.clone()).or_insert(BluetoothInfo {
                battery: battery.get(&address).copied(),
                name,
                address,
            });
        }
    }
    let mut list: Vec<_> = seen.into_values().collect();
    list.sort_by(|a, b| a.name.cmp(&b.name));
    list
}

#[tauri::command]
pub async fn bluetooth_devices() -> Vec<BluetoothInfo> {
    tauri::async_runtime::spawn_blocking(connected_devices)
        .await
        .unwrap_or_default()
}

/// Baterai satu perangkat (dicari lewat namanya) beberapa saat setelah tersambung:
/// perangkat biasanya baru melaporkan baterai 1–2 detik setelah terhubung.
fn battery_for_name(name: &str) -> Option<u8> {
    connected_devices()
        .into_iter()
        .find(|d| d.name == name)
        .and_then(|d| d.battery)
}

/// Cek baterai perangkat tersambung tiap 2 menit; peringatan sekali per perangkat
/// saat turun ke 20% atau kurang (diulang lagi setelah sempat naik di atas 25%).
fn spawn_battery_watch(app: AppHandle) {
    std::thread::spawn(move || {
        let mut warned = std::collections::HashSet::<String>::new();
        loop {
            std::thread::sleep(Duration::from_secs(120));
            for d in connected_devices() {
                let Some(level) = d.battery else { continue };
                if level <= BT_LOW && warned.insert(d.address.clone()) {
                    let _ = app.emit(
                        BLUETOOTH_LOW_EVENT,
                        BluetoothEvent {
                            name: d.name,
                            connected: true,
                            battery: Some(level),
                        },
                    );
                } else if level > BT_LOW + 5 {
                    warned.remove(&d.address);
                }
            }
        }
    });
}

pub fn network() -> NetworkState {
    let Ok(profile) = NetworkInformation::GetInternetConnectionProfile() else {
        return NetworkState {
            connected: false,
            wifi: false,
            ssid: None,
        };
    };
    let connected = profile
        .GetNetworkConnectivityLevel()
        .map(|l| l == NetworkConnectivityLevel::InternetAccess)
        .unwrap_or(false);
    let wifi = profile.IsWlanConnectionProfile().unwrap_or(false);
    let ssid = if wifi {
        profile
            .WlanConnectionProfileDetails()
            .and_then(|d| d.GetConnectedSsid())
            .map(|s| s.to_string_lossy())
            .ok()
            .filter(|s| !s.is_empty())
    } else {
        None
    };
    NetworkState {
        connected,
        wifi,
        ssid,
    }
}

#[tauri::command]
pub fn network_state() -> NetworkState {
    network()
}

/// Simpan watcher agar tidak dibuang (event berhenti bila objeknya hilang).
#[derive(Default)]
pub struct Connectivity {
    watchers: Mutex<Vec<DeviceWatcher>>,
}

pub fn start(app: AppHandle, state: &Connectivity) {
    // ---- jaringan
    let last = Arc::new(Mutex::new(network()));
    let handle = app.clone();
    let _ = NetworkInformation::NetworkStatusChanged(&NetworkStatusChangedEventHandler::new(
        move |_| {
            let now = network();
            if let Ok(mut prev) = last.lock() {
                if *prev != now {
                    *prev = now.clone();
                    let _ = handle.emit(NETWORK_EVENT, now);
                }
            }
            Ok(())
        },
    ));

    // ---- Bluetooth (klasik + LE)
    let selectors = [
        BluetoothDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        ),
        BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
            BluetoothConnectionStatus::Connected,
        ),
    ];
    let mut watchers = Vec::new();
    for selector in selectors.into_iter().flatten() {
        if let Ok(w) = watch_bluetooth(app.clone(), &selector) {
            watchers.push(w);
        }
    }
    if let Ok(mut slot) = state.watchers.lock() {
        *slot = watchers;
    }
    spawn_battery_watch(app);
}

fn watch_bluetooth(
    app: AppHandle,
    selector: &windows_core::HSTRING,
) -> windows_core::Result<DeviceWatcher> {
    let watcher = DeviceInformation::CreateWatcherAqsFilter(selector)?;
    let names: Arc<Mutex<HashMap<String, String>>> = Arc::default();
    let ready = Arc::new(AtomicBool::new(false));

    let (n, r, a) = (names.clone(), ready.clone(), app.clone());
    watcher.Added(&TypedEventHandler::new(
        move |_, info: windows_core::Ref<DeviceInformation>| {
            if let Some(info) = info.as_ref() {
                let id = info.Id()?.to_string_lossy();
                let name = info.Name()?.to_string_lossy();
                if let Ok(mut map) = n.lock() {
                    map.insert(id, name.clone());
                }
                if r.load(Ordering::SeqCst) && !name.is_empty() {
                    let a = a.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(2500));
                        let battery = battery_for_name(&name);
                        let _ = a.emit(
                            BLUETOOTH_EVENT,
                            BluetoothEvent {
                                name,
                                connected: true,
                                battery,
                            },
                        );
                    });
                }
            }
            Ok(())
        },
    ))?;

    let (n, r, a) = (names.clone(), ready.clone(), app.clone());
    watcher.Removed(
        &TypedEventHandler::new(
            move |_,
                  update: windows_core::Ref<
                windows::Devices::Enumeration::DeviceInformationUpdate,
            >| {
                if let Some(update) = update.as_ref() {
                    let id = update.Id()?.to_string_lossy();
                    let name = n.lock().ok().and_then(|mut map| map.remove(&id));
                    if let (true, Some(name)) = (r.load(Ordering::SeqCst), name) {
                        let _ = a.emit(
                            BLUETOOTH_EVENT,
                            BluetoothEvent {
                                name,
                                connected: false,
                                battery: None,
                            },
                        );
                    }
                }
                Ok(())
            },
        ),
    )?;

    watcher.EnumerationCompleted(&TypedEventHandler::new(move |_, _| {
        ready.store(true, Ordering::SeqCst);
        Ok(())
    }))?;
    watcher.Start()?;
    Ok(watcher)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_is_read_from_instance_ids() {
        assert_eq!(
            mac_from_instance(r"BTHENUM\{0000111E-0000-1000-8000-00805F9B34FB}_LOCALMFG&0002\7&2D3506B8&0&F4B62DAAC2EB_C00000000").as_deref(),
            Some("F4B62DAAC2EB")
        );
        assert_eq!(
            mac_from_instance(r"BTHLE\DEV_50aad24703a3\8&1&0").as_deref(),
            Some("50AAD24703A3")
        );
        assert_eq!(mac_from_instance(r"USB\VID_1234&PID_5678"), None);
    }
}

/// Tes perangkat: `cargo test --lib connectivity::device -- --ignored --nocapture`.
#[cfg(test)]
mod device {
    #[test]
    #[ignore = "butuh Bluetooth asli"]
    fn lists_bluetooth_battery() {
        for d in super::connected_devices() {
            println!("bt: {} {} {:?}", d.name, d.address, d.battery);
        }
        println!("baterai tercatat: {:?}", super::battery_by_mac());
    }
}
