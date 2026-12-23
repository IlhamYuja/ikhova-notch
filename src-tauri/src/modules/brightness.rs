//! Kecerahan layar.
//!
//! - Layar laptop: WMI `root\WMI` (`WmiMonitorBrightness` untuk membaca,
//!   `WmiMonitorBrightnessMethods.WmiSetBrightness` untuk mengatur, dan
//!   `WmiMonitorBrightnessEvent` untuk event saat tombol kecerahan ditekan).
//! - Monitor eksternal: DDC/CI lewat dxva2. Tidak semua monitor mendukung;
//!   yang tidak mendukung tidak ditampilkan.

use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoSetProxyBlanket, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE,
};
use windows::Win32::System::Rpc::{RPC_C_AUTHN_WINNT, RPC_C_AUTHZ_NONE};
use windows::Win32::System::Variant::{VARIANT, VARIANT_0, VARIANT_0_0, VARIANT_0_0_0, VT_I4};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WbemLocator, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE, WBEM_INFINITE,
};
use windows_core::{w, Result, BOOL, BSTR, PCWSTR};

pub const EVENT: &str = "brightness-update";
const INTERNAL_ID: &str = "internal";

/// Waktu (ms) terakhir kita mengubah kecerahan laptop, agar event WMI
/// yang kita picu sendiri tidak memunculkan notifikasi.
static LAST_OWN_SET_MS: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Display {
    pub id: String,
    pub name: String,
    /// 0–100
    pub level: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrightnessEvent {
    pub id: String,
    pub level: u32,
    pub own: bool,
}

// ---------------------------------------------------------------- perintah

#[tauri::command]
pub fn brightness_list() -> Vec<Display> {
    com_init();
    let mut out = Vec::new();
    if let Ok(level) = internal_get() {
        out.push(Display {
            id: INTERNAL_ID.into(),
            name: "Layar laptop".into(),
            level,
        });
    }
    out.extend(ddc_list());
    out
}

#[tauri::command]
pub fn brightness_set(id: String, level: u32) -> std::result::Result<(), String> {
    let level = level.min(100);
    if id == INTERNAL_ID {
        com_init();
        LAST_OWN_SET_MS.store(now_ms(), Ordering::Relaxed);
        return internal_set(level).map_err(|e| e.message());
    }
    let index: usize = id
        .strip_prefix("ddc:")
        .and_then(|i| i.parse().ok())
        .ok_or("ID layar tidak dikenal")?;
    ddc_set(index, level)
}

// ---------------------------------------------------------------- event

/// Pantau tombol kecerahan laptop lewat WMI di thread tersendiri.
pub fn start(app: AppHandle) {
    thread::spawn(move || {
        com_init();
        if let Err(e) = watch_internal(&app) {
            eprintln!("[brightness] event WMI tidak tersedia: {}", e.message());
        }
    });
}

fn watch_internal(app: &AppHandle) -> Result<()> {
    let svc = wmi()?;
    let events = unsafe {
        svc.ExecNotificationQuery(
            &BSTR::from("WQL"),
            &BSTR::from("SELECT * FROM WmiMonitorBrightnessEvent"),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?
    };
    loop {
        let mut objs = [None];
        let mut returned = 0;
        unsafe { events.Next(WBEM_INFINITE, &mut objs, &mut returned) }.ok()?;
        let Some(obj) = objs[0].take() else { continue };
        if let Ok(level) = get_u32(&obj, w!("Brightness")) {
            let own = now_ms().saturating_sub(LAST_OWN_SET_MS.load(Ordering::Relaxed)) < 800;
            let _ = app.emit(
                EVENT,
                BrightnessEvent {
                    id: INTERNAL_ID.into(),
                    level: level.min(100),
                    own,
                },
            );
        }
    }
}

// ---------------------------------------------------------------- WMI (laptop)

fn com_init() {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn wmi() -> Result<IWbemServices> {
    unsafe {
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let svc = locator.ConnectServer(
            &BSTR::from("ROOT\\WMI"),
            &BSTR::new(),
            &BSTR::new(),
            &BSTR::new(),
            0,
            &BSTR::new(),
            None,
        )?;
        CoSetProxyBlanket(
            &svc,
            RPC_C_AUTHN_WINNT,
            RPC_C_AUTHZ_NONE,
            PCWSTR::null(),
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        Ok(svc)
    }
}

fn query_first(svc: &IWbemServices, wql: &str) -> Result<IWbemClassObject> {
    unsafe {
        let rows = svc.ExecQuery(
            &BSTR::from("WQL"),
            &BSTR::from(wql),
            WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
            None,
        )?;
        let mut objs = [None];
        let mut returned = 0;
        rows.Next(WBEM_INFINITE, &mut objs, &mut returned).ok()?;
        objs[0]
            .take()
            .ok_or_else(|| windows_core::Error::from_hresult(windows_core::HRESULT(1)))
    }
}

fn get_variant(obj: &IWbemClassObject, name: PCWSTR) -> Result<VARIANT> {
    let mut value = VARIANT::default();
    unsafe { obj.Get(name, 0, &mut value, None, None)? };
    Ok(value)
}

fn get_u32(obj: &IWbemClassObject, name: PCWSTR) -> Result<u32> {
    u32::try_from(&get_variant(obj, name)?)
}

fn variant_i32(v: i32) -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt: VT_I4,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: VARIANT_0_0_0 { lVal: v },
            }),
        },
    }
}

fn internal_get() -> Result<u32> {
    let svc = wmi()?;
    let row = query_first(
        &svc,
        "SELECT CurrentBrightness FROM WmiMonitorBrightness WHERE Active=TRUE",
    )?;
    get_u32(&row, w!("CurrentBrightness")).map(|v| v.min(100))
}

fn internal_set(level: u32) -> Result<()> {
    let svc = wmi()?;
    unsafe {
        let mut class = None;
        svc.GetObject(
            &BSTR::from("WmiMonitorBrightnessMethods"),
            WBEM_GENERIC_FLAG_TYPE(0),
            None,
            Some(&mut class),
            None,
        )?;
        let class: IWbemClassObject = class.ok_or_else(windows_core::Error::empty)?;
        let mut in_sig = None;
        let mut out_sig = None;
        class.GetMethod(w!("WmiSetBrightness"), 0, &mut in_sig, &mut out_sig)?;
        let params = in_sig
            .ok_or_else(windows_core::Error::empty)?
            .SpawnInstance(0)?;
        params.Put(w!("Timeout"), 0, &variant_i32(0), 0)?;
        params.Put(w!("Brightness"), 0, &variant_i32(level as i32), 0)?;

        let instance = query_first(
            &svc,
            "SELECT * FROM WmiMonitorBrightnessMethods WHERE Active=TRUE",
        )?;
        let path = BSTR::try_from(&get_variant(&instance, w!("__PATH"))?)?;
        svc.ExecMethod(
            &path,
            &BSTR::from("WmiSetBrightness"),
            WBEM_GENERIC_FLAG_TYPE(0),
            None,
            &params,
            None,
            None,
        )
    }
}

// ---------------------------------------------------------------- DDC/CI (monitor eksternal)

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    // SAFETY: `data` adalah pointer ke Vec milik `physical_monitors` selama enumerasi.
    let list = unsafe { &mut *(data.0 as *mut Vec<HMONITOR>) };
    list.push(monitor);
    BOOL(1)
}

/// Jalankan `f` untuk setiap monitor fisik yang mendukung kecerahan DDC/CI.
/// Argumen: indeks urut, nama, handle, (min, saat ini, max).
fn for_each_ddc(mut f: impl FnMut(usize, String, &PHYSICAL_MONITOR, (u32, u32, u32))) {
    let mut monitors: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect_monitor),
            LPARAM(&mut monitors as *mut _ as isize),
        );
    }
    let mut index = 0;
    for hm in monitors {
        let mut count = 0u32;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hm, &mut count) }.is_err() || count == 0
        {
            continue;
        }
        let mut physical = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(hm, &mut physical) }.is_err() {
            continue;
        }
        for pm in &physical {
            let (mut min, mut cur, mut max) = (0u32, 0u32, 0u32);
            let handle = pm.hPhysicalMonitor;
            let ok = unsafe { GetMonitorBrightness(handle, &mut min, &mut cur, &mut max) };
            if ok != 0 && max > min {
                // Struct packed: salin dulu, jangan buat referensi ke field-nya.
                let desc = pm.szPhysicalMonitorDescription;
                let name = String::from_utf16_lossy(&desc)
                    .trim_end_matches('\0')
                    .trim()
                    .to_string();
                f(index, name, pm, (min, cur, max));
                index += 1;
            }
        }
        let _ = unsafe { DestroyPhysicalMonitors(&physical) };
    }
}

fn ddc_list() -> Vec<Display> {
    let mut out = Vec::new();
    for_each_ddc(|i, name, _, (min, cur, max)| {
        out.push(Display {
            id: format!("ddc:{i}"),
            name: if name.is_empty() || name.starts_with("Generic") {
                format!("Monitor {}", i + 2)
            } else {
                name
            },
            level: to_percent(cur, min, max),
        });
    });
    out
}

fn ddc_set(index: usize, level: u32) -> std::result::Result<(), String> {
    let mut done = false;
    for_each_ddc(|i, _, pm, (min, _, max)| {
        if i == index {
            let raw = min + (max - min) * level / 100;
            let handle = pm.hPhysicalMonitor;
            done = unsafe { SetMonitorBrightness(handle, raw) } != 0;
        }
    });
    if done {
        Ok(())
    } else {
        Err("Monitor tidak merespons DDC/CI".into())
    }
}

pub fn to_percent(cur: u32, min: u32, max: u32) -> u32 {
    if max <= min {
        return 0;
    }
    (cur.clamp(min, max) - min) * 100 / (max - min)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::to_percent;

    #[test]
    fn ddc_range_maps_to_percent() {
        assert_eq!(to_percent(50, 0, 100), 50);
        assert_eq!(to_percent(0, 0, 100), 0);
        assert_eq!(to_percent(255, 0, 255), 100);
        assert_eq!(to_percent(10, 20, 80), 0);
        assert_eq!(to_percent(50, 20, 80), 50);
        assert_eq!(to_percent(5, 5, 5), 0);
    }
}

/// Tes perangkat keras (hanya membaca): `cargo test -- --ignored --nocapture`.
#[cfg(test)]
mod hardware {
    #[test]
    #[ignore = "butuh perangkat keras asli"]
    fn reads_displays_and_battery() {
        let displays = super::brightness_list();
        println!("layar: {displays:?}");
        println!("baterai: {:?}", crate::modules::battery::read());
    }
}
