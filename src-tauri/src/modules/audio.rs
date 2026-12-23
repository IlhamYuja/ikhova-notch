//! Volume & mixer lewat Windows Core Audio.
//!
//! - Thread audio memasang `IAudioEndpointVolumeCallback` pada speaker default,
//!   jadi setiap perubahan volume (tombol keyboard, aplikasi lain, atau kita)
//!   dikirim ke frontend sebagai event `volume-update`. Tanpa polling.
//! - `IMMNotificationClient` memasang ulang callback saat perangkat default berganti.
//! - Perintah mixer (sesi per aplikasi, perangkat, mikrofon) dibaca saat diminta.

use std::sync::mpsc;
use std::thread;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, PROPERTYKEY};
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, AudioSessionStateExpired, EDataFlow, ERole, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, ISimpleAudioVolume, MMDeviceEnumerator,
    AUDIO_VOLUME_NOTIFICATION_DATA, DEVICE_STATE, DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_core::{implement, Interface, Result, GUID, PCWSTR, PWSTR};

use super::media::friendly_app_name;

pub const EVENT: &str = "volume-update";

/// Penanda perubahan yang kita buat sendiri, agar island tidak "berkedip"
/// saat pengguna menggeser slider di panel Mixer.
const OUR_CONTEXT: GUID = GUID::from_u128(0x5b1c_2e0a_7d3f_4c6e_9a41_57a9_e3d2_0b11);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeState {
    /// 0–100
    pub level: u32,
    pub muted: bool,
    /// true bila perubahan berasal dari Ikhova Notch sendiri.
    pub own: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSession {
    pub pid: u32,
    pub name: String,
    pub level: u32,
    pub muted: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputDevice {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MixerState {
    pub master: VolumeState,
    /// `None` bila tidak ada mikrofon.
    pub mic_muted: Option<bool>,
    /// Volume input mikrofon default (0–100), `None` bila tidak ada mikrofon.
    pub mic_level: Option<u32>,
    pub sessions: Vec<AppSession>,
    /// Perangkat output (speaker/headset).
    pub devices: Vec<OutputDevice>,
    /// Perangkat input (mikrofon).
    pub inputs: Vec<OutputDevice>,
}

// ---------------------------------------------------------------- perintah

#[tauri::command]
pub fn audio_get() -> std::result::Result<VolumeState, String> {
    com_init();
    endpoint_volume(eRender)
        .and_then(|v| read_volume(&v))
        .map_err(|e| e.message())
}

#[tauri::command]
pub fn audio_set_volume(level: u32) -> std::result::Result<(), String> {
    com_init();
    let scalar = level.min(100) as f32 / 100.0;
    endpoint_volume(eRender)
        .and_then(|v| unsafe { v.SetMasterVolumeLevelScalar(scalar, &OUR_CONTEXT) })
        .map_err(|e| e.message())
}

#[tauri::command]
pub fn audio_set_mute(muted: bool) -> std::result::Result<(), String> {
    com_init();
    endpoint_volume(eRender)
        .and_then(|v| unsafe { v.SetMute(muted, &OUR_CONTEXT) })
        .map_err(|e| e.message())
}

#[tauri::command]
pub fn audio_set_mic_volume(level: u32) -> std::result::Result<(), String> {
    com_init();
    let scalar = level.min(100) as f32 / 100.0;
    endpoint_volume(eCapture)
        .and_then(|v| unsafe { v.SetMasterVolumeLevelScalar(scalar, &OUR_CONTEXT) })
        .map_err(|e| e.message())
}

#[tauri::command]
pub fn audio_set_mic_mute(muted: bool) -> std::result::Result<(), String> {
    com_init();
    endpoint_volume(eCapture)
        .and_then(|v| unsafe { v.SetMute(muted, &OUR_CONTEXT) })
        .map_err(|e| e.message())
}

#[tauri::command]
pub fn audio_mixer() -> std::result::Result<MixerState, String> {
    com_init();
    let master = endpoint_volume(eRender)
        .and_then(|v| read_volume(&v))
        .map_err(|e| e.message())?;
    let mic = endpoint_volume(eCapture).ok();
    let mic_muted = mic
        .as_ref()
        .and_then(|v| unsafe { v.GetMute() }.ok())
        .map(|b| b.as_bool());
    let mic_level = mic
        .as_ref()
        .and_then(|v| unsafe { v.GetMasterVolumeLevelScalar() }.ok())
        .map(to_percent);
    Ok(MixerState {
        master,
        mic_muted,
        mic_level,
        sessions: list_sessions().unwrap_or_default(),
        devices: list_devices(eRender).unwrap_or_default(),
        inputs: list_devices(eCapture).unwrap_or_default(),
    })
}

/// Atur volume dan/atau mute semua sesi milik satu proses.
#[tauri::command]
pub fn audio_set_session(
    pid: u32,
    level: Option<u32>,
    muted: Option<bool>,
) -> std::result::Result<(), String> {
    com_init();
    for_each_session(|ctl, vol| unsafe {
        if ctl.GetProcessId().unwrap_or(u32::MAX) == pid {
            if let Some(l) = level {
                vol.SetMasterVolume(l.min(100) as f32 / 100.0, &OUR_CONTEXT)?;
            }
            if let Some(m) = muted {
                vol.SetMute(m, &OUR_CONTEXT)?;
            }
        }
        Ok(())
    })
    .map_err(|e| e.message())
}

// ---------------------------------------------------------------- event

#[implement(IAudioEndpointVolumeCallback)]
struct VolumeCallback {
    app: AppHandle,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeCallback_Impl {
    fn OnNotify(&self, data: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        // SAFETY: Windows memberi pointer valid selama panggilan ini.
        if let Some(d) = unsafe { data.as_ref() } {
            let state = VolumeState {
                level: to_percent(d.fMasterVolume),
                muted: d.bMuted.as_bool(),
                own: d.guidEventContext == OUR_CONTEXT,
            };
            let _ = self.app.emit(EVENT, state);
        }
        Ok(())
    }
}

#[implement(IMMNotificationClient)]
struct DeviceWatcher {
    changed: mpsc::Sender<()>,
}

impl IMMNotificationClient_Impl for DeviceWatcher_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flow == eRender && role == eConsole {
            let _ = self.changed.send(());
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

/// Thread audio: pasang callback volume, pasang ulang saat speaker default berganti.
pub fn start(app: AppHandle) {
    thread::spawn(move || {
        com_init();
        let Ok(enumerator) = enumerator() else {
            eprintln!("[audio] Core Audio tidak tersedia");
            return;
        };
        let (tx, rx) = mpsc::channel();
        let watcher: IMMNotificationClient = DeviceWatcher { changed: tx }.into();
        // SAFETY: `enumerator` dan `watcher` hidup selama thread ini berjalan.
        let _ = unsafe { enumerator.RegisterEndpointNotificationCallback(&watcher) };

        loop {
            let callback: IAudioEndpointVolumeCallback = VolumeCallback { app: app.clone() }.into();
            let endpoint = endpoint_volume(eRender).ok();
            if let Some(v) = &endpoint {
                let _ = unsafe { v.RegisterControlChangeNotify(&callback) };
            }
            if rx.recv().is_err() {
                break;
            }
            if let Some(v) = &endpoint {
                let _ = unsafe { v.UnregisterControlChangeNotify(&callback) };
            }
            // Perangkat baru: kirim volumenya agar island menampilkan nilai yang benar.
            if let Ok(state) = endpoint_volume(eRender).and_then(|v| read_volume(&v)) {
                let _ = app.emit(EVENT, state);
            }
        }
    });
}

// ---------------------------------------------------------------- bantuan

pub(crate) fn com_init() {
    // Aman dipanggil berkali-kali; S_FALSE bila thread sudah diinisialisasi.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

pub(crate) fn default_device(flow: EDataFlow) -> Result<IMMDevice> {
    unsafe { enumerator()?.GetDefaultAudioEndpoint(flow, eConsole) }
}

fn endpoint_volume(flow: EDataFlow) -> Result<IAudioEndpointVolume> {
    unsafe { default_device(flow)?.Activate(CLSCTX_ALL, None) }
}

fn read_volume(v: &IAudioEndpointVolume) -> Result<VolumeState> {
    unsafe {
        Ok(VolumeState {
            level: to_percent(v.GetMasterVolumeLevelScalar()?),
            muted: v.GetMute()?.as_bool(),
            own: false,
        })
    }
}

pub fn to_percent(scalar: f32) -> u32 {
    (scalar.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// Ambil string dari PWSTR milik COM lalu bebaskan memorinya.
fn take_pwstr(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

fn for_each_session(
    mut f: impl FnMut(&IAudioSessionControl2, &ISimpleAudioVolume) -> Result<()>,
) -> Result<()> {
    unsafe {
        let manager: IAudioSessionManager2 = default_device(eRender)?.Activate(CLSCTX_ALL, None)?;
        let sessions = manager.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            let ctl: IAudioSessionControl2 = sessions.GetSession(i)?.cast()?;
            if ctl.GetState()? == AudioSessionStateExpired {
                continue;
            }
            let vol: ISimpleAudioVolume = ctl.cast()?;
            f(&ctl, &vol)?;
        }
    }
    Ok(())
}

fn list_sessions() -> Result<Vec<AppSession>> {
    let mut out: Vec<AppSession> = Vec::new();
    for_each_session(|ctl, vol| unsafe {
        let pid = ctl.GetProcessId().unwrap_or(0);
        if out.iter().any(|s| s.pid == pid) {
            return Ok(()); // satu proses bisa punya beberapa sesi (mis. Chrome)
        }
        let display = ctl.GetDisplayName().map(take_pwstr).unwrap_or_default();
        let name = if ctl.IsSystemSoundsSession().is_ok() && pid == 0 {
            "Suara sistem".to_string()
        } else if !display.is_empty() && !display.starts_with('@') {
            display
        } else {
            process_name(pid).unwrap_or_else(|| format!("Proses {pid}"))
        };
        out.push(AppSession {
            pid,
            name,
            level: to_percent(vol.GetMasterVolume().unwrap_or(0.0)),
            muted: vol.GetMute().map(|b| b.as_bool()).unwrap_or(false),
        });
        Ok(())
    })?;
    out.sort_by(|a, b| (a.pid == 0).cmp(&(b.pid == 0)).then(a.name.cmp(&b.name)));
    Ok(out)
}

fn process_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        ok.ok()?;
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let file = path.rsplit('\\').next().unwrap_or(&path).to_string();
        Some(friendly_app_name(&file))
    }
}

fn list_devices(flow: EDataFlow) -> Result<Vec<OutputDevice>> {
    unsafe {
        let enumerator = enumerator()?;
        let default_id = enumerator
            .GetDefaultAudioEndpoint(flow, eConsole)
            .and_then(|d| d.GetId())
            .map(take_pwstr)
            .unwrap_or_default();
        let collection = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
        let mut out = Vec::new();
        for i in 0..collection.GetCount()? {
            let device = collection.Item(i)?;
            let id = take_pwstr(device.GetId()?);
            let name = device
                .OpenPropertyStore(STGM_READ)
                .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
                .and_then(|value| PropVariantToStringAlloc(&value))
                .map(take_pwstr)
                .unwrap_or_else(|_| "Perangkat audio".to_string());
            out.push(OutputDevice {
                is_default: id == default_id,
                id,
                name,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::to_percent;

    #[test]
    fn scalar_to_percent_is_clamped_and_rounded() {
        assert_eq!(to_percent(0.0), 0);
        assert_eq!(to_percent(0.655), 66);
        assert_eq!(to_percent(1.0), 100);
        assert_eq!(to_percent(1.7), 100);
        assert_eq!(to_percent(-0.2), 0);
    }
}

// ---------------------------------------------------------------- ganti perangkat output

/// Antarmuka COM tidak resmi yang dipakai Windows sendiri (dan aplikasi seperti
/// EarTrumpet / SoundSwitch) untuk mengganti perangkat audio default.
/// Hanya `SetDefaultEndpoint` yang dipakai; method lain dideklarasikan agar urutan vtable benar.
/// Nama method harus PascalCase agar sama dengan vtable COM.
#[allow(non_snake_case)]
mod policy {
    use windows::Win32::Media::Audio::ERole;
    use windows_core::PCWSTR;

    #[windows_core::interface("f8679f50-850a-41cf-9c72-430f290290c8")]
    pub unsafe trait IPolicyConfig: windows_core::IUnknown {
        fn GetMixFormat(
            &self,
            id: PCWSTR,
            format: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT;
        fn GetDeviceFormat(
            &self,
            id: PCWSTR,
            default: i32,
            format: *mut *mut core::ffi::c_void,
        ) -> windows_core::HRESULT;
        fn ResetDeviceFormat(&self, id: PCWSTR) -> windows_core::HRESULT;
        fn SetDeviceFormat(
            &self,
            id: PCWSTR,
            endpoint: *mut core::ffi::c_void,
            mix: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT;
        fn GetProcessingPeriod(
            &self,
            id: PCWSTR,
            default: i32,
            period: *mut i64,
            min: *mut i64,
        ) -> windows_core::HRESULT;
        fn SetProcessingPeriod(&self, id: PCWSTR, period: *mut i64) -> windows_core::HRESULT;
        fn GetShareMode(&self, id: PCWSTR, mode: *mut core::ffi::c_void) -> windows_core::HRESULT;
        fn SetShareMode(&self, id: PCWSTR, mode: *mut core::ffi::c_void) -> windows_core::HRESULT;
        fn GetPropertyValue(
            &self,
            id: PCWSTR,
            key: *const core::ffi::c_void,
            value: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT;
        fn SetPropertyValue(
            &self,
            id: PCWSTR,
            key: *const core::ffi::c_void,
            value: *mut core::ffi::c_void,
        ) -> windows_core::HRESULT;
        fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> windows_core::HRESULT;
        fn SetEndpointVisibility(&self, id: PCWSTR, visible: i32) -> windows_core::HRESULT;
    }

    /// Jadikan `id` perangkat default untuk `role`.
    pub fn set_default(policy: &IPolicyConfig, id: PCWSTR, role: ERole) -> windows_core::HRESULT {
        // SAFETY: `id` menunjuk string UTF-16 yang hidup selama panggilan.
        unsafe { policy.SetDefaultEndpoint(id, role) }
    }
}
use policy::IPolicyConfig;

const CLSID_POLICY_CONFIG: GUID = GUID::from_u128(0x870a_f99c_171d_4f9e_af0d_e63d_f40c_2bc9);

/// Jadikan perangkat ini output default (untuk semua peran: konsol, multimedia, komunikasi).
#[tauri::command]
/// Jadikan perangkat (output maupun mikrofon) sebagai default Windows.
/// ID perangkat sudah menentukan arahnya, jadi mikrofon memakai jalur yang sama.
pub fn audio_set_output(id: String) -> std::result::Result<(), String> {
    use windows::Win32::Media::Audio::{eCommunications, eMultimedia};
    com_init();
    let id = windows_core::HSTRING::from(id);
    unsafe {
        let config: IPolicyConfig = CoCreateInstance(&CLSID_POLICY_CONFIG, None, CLSCTX_ALL)
            .map_err(|e: windows_core::Error| e.message())?;
        for role in [eConsole, eMultimedia, eCommunications] {
            policy::set_default(&config, PCWSTR(id.as_ptr()), role)
                .ok()
                .map_err(|e| e.message())?;
        }
    }
    Ok(())
}
