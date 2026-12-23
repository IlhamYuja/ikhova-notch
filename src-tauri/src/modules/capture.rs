//! Screenshot dan rekam layar.
//!
//! - Screenshot layar penuh: GDI BitBlt monitor utama → PNG di `Gambar\Ikhova Notch`,
//!   sekaligus disalin ke clipboard. Island disembunyikan sesaat selama penangkapan
//!   (lihat `island::window::without_island`).
//! - Screenshot area/jendela: alat potong layar bawaan Windows (`ms-screenclip:`);
//!   hasilnya masuk clipboard dan tercatat di riwayat clipboard.
//! - Rekam layar: Windows Graphics Capture + encoder H.264 hardware (crate
//!   `windows-capture`) → MP4 di `Video\Ikhova Notch`, dengan suara sistem (AAC) dari
//!   WASAPI loopback (`modules::loopback`) bila diaktifkan.

use std::collections::VecDeque;
use std::error::Error;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS, SRCCOPY,
};
use windows_capture::capture::{CaptureControl, Context, GraphicsCaptureApiHandler};
use windows_capture::encoder::{
    AudioSettingsBuilder, ContainerSettingsBuilder, VideoEncoder, VideoSettingsBuilder,
};
use windows_capture::frame::Frame;
use windows_capture::graphics_capture_api::InternalCaptureControl;
use windows_capture::monitor::Monitor;
use windows_capture::settings::{
    ColorFormat, CursorCaptureSettings, DirtyRegionSettings, DrawBorderSettings,
    MinimumUpdateIntervalSettings, SecondaryWindowSettings, Settings,
};

pub const REC_EVENT: &str = "recording-update";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Shot {
    pub path: String,
    pub width: u32,
    pub height: u32,
    /// Thumbnail PNG kecil (data URL) untuk island.
    pub preview: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordingState {
    pub active: bool,
    /// ms sejak epoch saat rekaman dimulai.
    pub started_at: i64,
    pub path: Option<String>,
    pub error: Option<String>,
    /// Rekaman ini menyertakan suara sistem.
    pub audio: bool,
}

type RecError = Box<dyn Error + Send + Sync>;

#[derive(Default)]
pub struct Recorder {
    control: Mutex<Option<CaptureControl<Recording, RecError>>>,
    path: Mutex<Option<PathBuf>>,
    /// Penangkap suara yang berjalan (suara sistem dan/atau mikrofon).
    loopback: Mutex<Vec<super::loopback::Loopback>>,
}

// ---------------------------------------------------------------- screenshot

#[tauri::command]
pub async fn screenshot_full(app: AppHandle) -> Result<Shot, String> {
    let shot = tauri::async_runtime::spawn_blocking(move || -> Result<Shot, String> {
        let (x, y, w, h) = primary_bounds(&app)?;
        let rgba = crate::island::window::without_island(&app, || grab_rgba(x, y, w, h))?;
        let png = encode_png(&rgba, w, h)?;
        let path = output_path(&app, Folder::Pictures, "Screenshot", "png")?;
        std::fs::write(&path, &png).map_err(|e| e.to_string())?;
        let _ = super::clipboard::set_image_rgba(&rgba, w, h);
        let (tw, th, thumb) = downscale(&rgba, w, h, 240);
        let preview = format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(encode_png(&thumb, tw, th)?)
        );
        Ok(Shot {
            path: path.to_string_lossy().into_owned(),
            width: w,
            height: h,
            preview,
        })
    })
    .await
    .map_err(|e| e.to_string())??;
    Ok(shot)
}

/// Buka alat potong layar Windows (area, jendela, atau bentuk bebas).
#[tauri::command]
pub fn screenshot_area() -> Result<(), String> {
    std::process::Command::new("explorer.exe")
        .arg("ms-screenclip:")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Tangkap monitor utama sebagai RGBA (dipakai juga oleh color picker).
pub fn capture_primary(app: &AppHandle) -> Result<(Vec<u8>, u32, u32), String> {
    let (x, y, w, h) = primary_bounds(app)?;
    let rgba = crate::island::window::without_island(app, || grab_rgba(x, y, w, h))?;
    Ok((rgba, w, h))
}

fn primary_bounds(app: &AppHandle) -> Result<(i32, i32, u32, u32), String> {
    let m = app
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("Monitor tidak ditemukan")?;
    Ok((
        m.position().x,
        m.position().y,
        m.size().width,
        m.size().height,
    ))
}

/// BitBlt area layar ke DIB 32-bit top-down, lalu ubah BGRA → RGBA.
fn grab_rgba(x: i32, y: i32, w: u32, h: u32) -> Result<Vec<u8>, String> {
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32), // negatif = top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let result = (|| -> windows_core::Result<Vec<u8>> {
            let bitmap = CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let old = SelectObject(mem, bitmap.into());
            let blit = BitBlt(
                mem,
                0,
                0,
                w as i32,
                h as i32,
                Some(screen),
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            );
            let len = (w * h * 4) as usize;
            let mut out = std::slice::from_raw_parts(bits as *const u8, len).to_vec();
            SelectObject(mem, old);
            let _ = DeleteObject(bitmap.into());
            blit?;
            for px in out.chunks_exact_mut(4) {
                px.swap(0, 2);
                px[3] = 255;
            }
            Ok(out)
        })();
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        result.map_err(|e| e.message())
    }
}

pub fn encode_png(rgba: &[u8], w: u32, h: u32) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(Cursor::new(&mut out), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Perkecil dengan rata-rata kotak (cukup tajam untuk thumbnail).
pub fn downscale(rgba: &[u8], w: u32, h: u32, max_w: u32) -> (u32, u32, Vec<u8>) {
    if w <= max_w || w == 0 || h == 0 {
        return (w, h, rgba.to_vec());
    }
    let tw = max_w;
    let th = ((h as u64 * tw as u64) / w as u64).max(1) as u32;
    let mut out = vec![0u8; (tw * th * 4) as usize];
    for ty in 0..th {
        let y0 = ty * h / th;
        let y1 = ((ty + 1) * h / th).max(y0 + 1);
        for tx in 0..tw {
            let x0 = tx * w / tw;
            let x1 = ((tx + 1) * w / tw).max(x0 + 1);
            let mut acc = [0u64; 4];
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * w + x) * 4) as usize;
                    for c in 0..4 {
                        acc[c] += rgba[i + c] as u64;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u64;
            let o = ((ty * tw + tx) * 4) as usize;
            for c in 0..4 {
                out[o + c] = (acc[c] / n) as u8;
            }
        }
    }
    (tw, th, out)
}

// ---------------------------------------------------------------- rekam layar

pub struct Recording {
    encoder: Option<VideoEncoder>,
}

impl GraphicsCaptureApiHandler for Recording {
    /// (file, lebar, tinggi, dengan audio)
    type Flags = (PathBuf, u32, u32, bool);
    type Error = RecError;

    fn new(ctx: Context<Self::Flags>) -> Result<Self, Self::Error> {
        use super::loopback::{BITS, CHANNELS, SAMPLE_RATE};
        let (path, w, h, audio) = ctx.flags;
        let encoder = VideoEncoder::new(
            VideoSettingsBuilder::new(w, h)
                .frame_rate(30)
                .bitrate(8_000_000),
            AudioSettingsBuilder::default()
                .sample_rate(SAMPLE_RATE)
                .channel_count(CHANNELS)
                .bit_per_sample(BITS)
                .bitrate(160_000)
                .disabled(!audio),
            ContainerSettingsBuilder::default(),
            &path,
        )?;
        Ok(Self {
            encoder: Some(encoder),
        })
    }

    fn on_frame_arrived(
        &mut self,
        frame: &mut Frame,
        _control: InternalCaptureControl,
    ) -> Result<(), Self::Error> {
        if let Some(encoder) = self.encoder.as_mut() {
            encoder.send_frame(frame)?;
        }
        Ok(())
    }

    fn on_closed(&mut self) -> Result<(), Self::Error> {
        if let Some(encoder) = self.encoder.take() {
            encoder.finish()?;
        }
        Ok(())
    }
}

/// Campur mikrofon ke dalam paket suara sistem (PCM 16-bit stereo 48 kHz, sama format).
/// Mikrofon disimpan di antrean; paket sistem yang menentukan waktu, sehingga audio
/// tetap sinkron dengan video. Antrean dibatasi 0,5 dtk agar mikrofon tidak tertinggal.
fn mix_into(pcm: &[u8], mic: &mut VecDeque<i16>) -> Vec<u8> {
    let mut out = Vec::with_capacity(pcm.len());
    for s in pcm.chunks_exact(2) {
        let a = i16::from_le_bytes([s[0], s[1]]) as i32;
        let b = mic.pop_front().unwrap_or(0) as i32;
        out.extend_from_slice(
            &((a + b).clamp(i16::MIN as i32, i16::MAX as i32) as i16).to_le_bytes(),
        );
    }
    out
}

const MIC_QUEUE_MAX: usize = 48_000; // 0,5 dtk × 2 kanal

/// `audio`: "none" | "system" | "both" (suara sistem + mikrofon). Nilai lama `true`/`false`
/// dari versi sebelumnya juga diterima.
/// Menyiapkan audio, mikrofon, dan encoder butuh ratusan ms: dijalankan di thread
/// latar (perintah async) supaya thread utama dan animasi island tidak tersendat.
#[tauri::command]
pub async fn recording_start(
    app: AppHandle,
    audio: Option<serde_json::Value>,
) -> Result<RecordingState, String> {
    tauri::async_runtime::spawn_blocking(move || start_recording(&app, audio))
        .await
        .map_err(|e| e.to_string())?
}

fn start_recording(
    app: &AppHandle,
    audio: Option<serde_json::Value>,
) -> Result<RecordingState, String> {
    let mode = match audio {
        Some(serde_json::Value::String(s)) => s,
        Some(serde_json::Value::Bool(false)) => "none".into(),
        _ => "system".into(),
    };
    let recorder = app.state::<Recorder>();
    let mut slot = recorder.control.lock().map_err(|e| e.to_string())?;
    if slot.is_some() {
        return Err("Rekaman sudah berjalan".into());
    }
    let monitor = Monitor::primary().map_err(|e| e.to_string())?;
    // H.264 butuh dimensi genap.
    let w = monitor.width().map_err(|e| e.to_string())? & !1;
    let h = monitor.height().map_err(|e| e.to_string())? & !1;
    let path = output_path(app, Folder::Videos, "Rekaman layar", "mp4")?;
    // Siapkan loopback dulu: bila gagal (tidak ada perangkat output), rekam tanpa suara
    // agar encoder tidak menunggu audio yang tak pernah datang.
    let mut system = if mode != "none" {
        super::loopback::Loopback::prepare()
            .map_err(|e| eprintln!("[rekam] suara sistem tidak tersedia: {e}"))
            .ok()
    } else {
        None
    };
    let mut mic = if mode == "both" {
        super::loopback::Loopback::prepare_mic()
            .map_err(|e| eprintln!("[rekam] mikrofon tidak tersedia: {e}"))
            .ok()
    } else {
        None
    };
    let with_audio = system.is_some() || mic.is_some();
    let settings = Settings::new(
        monitor,
        CursorCaptureSettings::WithCursor,
        DrawBorderSettings::WithoutBorder,
        SecondaryWindowSettings::Default,
        MinimumUpdateIntervalSettings::Default,
        DirtyRegionSettings::Default,
        ColorFormat::Bgra8,
        (path.clone(), w, h, with_audio),
    );
    let control = Recording::start_free_threaded(settings).map_err(|e| e.to_string())?;
    let send = {
        let callback = control.callback();
        move |pcm: &[u8]| {
            if let Some(encoder) = callback.lock().encoder.as_mut() {
                let _ = encoder.send_audio_buffer(pcm, 0);
            }
        }
    };
    match (system.as_mut(), mic.as_mut()) {
        (Some(sys), Some(m)) => {
            let queue: Arc<Mutex<VecDeque<i16>>> = Arc::default();
            let q = queue.clone();
            m.run(Box::new(move |pcm| {
                if let Ok(mut q) = q.lock() {
                    q.extend(
                        pcm.chunks_exact(2)
                            .map(|s| i16::from_le_bytes([s[0], s[1]])),
                    );
                    let extra = q.len().saturating_sub(MIC_QUEUE_MAX);
                    q.drain(..extra);
                }
            }));
            sys.run(Box::new(move |pcm| {
                let mixed = match queue.lock() {
                    Ok(mut q) => mix_into(pcm, &mut q),
                    Err(_) => pcm.to_vec(),
                };
                send(&mixed);
            }));
        }
        (Some(only), None) | (None, Some(only)) => only.run(Box::new(move |pcm| send(pcm))),
        (None, None) => {}
    }
    if let Ok(mut l) = recorder.loopback.lock() {
        *l = system.into_iter().chain(mic).collect();
    }
    *slot = Some(control);
    if let Ok(mut p) = recorder.path.lock() {
        *p = Some(path);
    }
    let state = RecordingState {
        active: true,
        started_at: now_ms(),
        path: None,
        error: None,
        audio: with_audio,
    };
    let _ = app.emit(REC_EVENT, state.clone());
    Ok(state)
}

#[tauri::command]
pub fn recording_stop(app: AppHandle) -> Result<(), String> {
    let recorder = app.state::<Recorder>();
    let control = recorder
        .control
        .lock()
        .map_err(|e| e.to_string())?
        .take()
        .ok_or("Tidak ada rekaman yang berjalan")?;
    let path = recorder.path.lock().ok().and_then(|mut p| p.take());
    let loopback: Vec<_> = recorder
        .loopback
        .lock()
        .map(|mut l| std::mem::take(&mut *l))
        .unwrap_or_default();
    let audio = !loopback.is_empty();
    let handle = app.clone();
    // Menyelesaikan file MP4 bisa butuh beberapa ratus ms: jangan tahan thread perintah.
    thread::spawn(move || {
        let finished = (|| -> Result<(), String> {
            // Hentikan suara lebih dulu, baru tutup file.
            for lb in loopback {
                lb.stop();
            }
            let callback = control.callback();
            if let Some(encoder) = callback.lock().encoder.take() {
                encoder.finish().map_err(|e| e.to_string())?;
            }
            control.stop().map_err(|e| e.to_string())
        })();
        let _ = handle.emit(
            REC_EVENT,
            RecordingState {
                active: false,
                started_at: 0,
                path: path.map(|p| p.to_string_lossy().into_owned()),
                error: finished.err(),
                audio,
            },
        );
    });
    Ok(())
}

#[tauri::command]
pub fn recording_active(app: AppHandle) -> bool {
    app.state::<Recorder>()
        .control
        .lock()
        .map(|c| c.is_some())
        .unwrap_or(false)
}

// ---------------------------------------------------------------- file

enum Folder {
    Pictures,
    Videos,
}

fn output_path(
    app: &AppHandle,
    folder: Folder,
    prefix: &str,
    ext: &str,
) -> Result<PathBuf, String> {
    let base = match folder {
        Folder::Pictures => app.path().picture_dir(),
        Folder::Videos => app.path().video_dir(),
    }
    .map_err(|e| e.to_string())?
    .join("Ikhova Notch");
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    Ok(base.join(format!("{prefix} {}.{ext}", timestamp())))
}

/// "2026-12-23 091530" (waktu lokal tidak tersedia tanpa crate tambahan: pakai UTC+offset sistem).
fn timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        + local_offset_secs();
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}{:02}{:02}",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

pub(crate) fn local_offset_secs() -> i64 {
    use windows::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz = TIME_ZONE_INFORMATION::default();
    let kind = unsafe { GetTimeZoneInformation(&mut tz) };
    // 2 = TIME_ZONE_ID_DAYLIGHT
    let bias = tz.Bias
        + if kind == 2 {
            tz.DaylightBias
        } else {
            tz.StandardBias
        };
    -(bias as i64) * 60
}

/// Hari sejak 1970-01-01 → (tahun, bulan, tanggal). Algoritme Howard Hinnant.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod mix_tests {
    use super::*;

    #[test]
    fn mixes_and_clamps_mic() {
        let pcm: Vec<u8> = [1000i16, -1000, 30000, 0]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let mut mic: VecDeque<i16> = VecDeque::from(vec![500, 500, 10000]);
        let out: Vec<i16> = mix_into(&pcm, &mut mic)
            .chunks_exact(2)
            .map(|s| i16::from_le_bytes([s[0], s[1]]))
            .collect();
        assert_eq!(out, vec![1500, -500, i16::MAX, 0]);
        assert!(mic.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_dates_are_correct() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_446), (2025, 12, 24));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }

    #[test]
    fn downscale_averages_and_keeps_ratio() {
        // 4×2 putih-hitam → 2×1: tiap piksel rata-rata 2×2.
        let mut img = vec![0u8; 4 * 2 * 4];
        for (i, px) in img.chunks_exact_mut(4).enumerate() {
            let v = if i % 2 == 0 { 255 } else { 0 };
            px.copy_from_slice(&[v, v, v, 255]);
        }
        let (w, h, out) = downscale(&img, 4, 2, 2);
        assert_eq!((w, h), (2, 1));
        assert_eq!(&out[0..4], &[127, 127, 127, 255]);
        let (w2, h2, _) = downscale(&img, 4, 2, 10);
        assert_eq!((w2, h2), (4, 2));
    }

    #[test]
    fn png_roundtrip_has_signature() {
        let png = encode_png(&[255, 0, 0, 255], 1, 1).unwrap();
        assert_eq!(&png[1..4], b"PNG");
    }
}

/// Tes perangkat keras: `cargo test --lib capture::hardware -- --ignored --nocapture`.
/// Merekam 2 detik ke folder sementara lalu menghapusnya; tidak ada yang disimpan.
#[cfg(test)]
mod hardware {
    use super::*;

    #[test]
    #[ignore = "butuh layar asli"]
    fn grabs_screen_and_records_briefly() {
        let rgba = grab_rgba(0, 0, 64, 64).expect("GDI capture");
        assert_eq!(rgba.len(), 64 * 64 * 4);
        println!("gdi: ok, piksel pertama {:?}", &rgba[0..4]);

        let path = std::env::temp_dir().join(format!("winisland-test-{}.mp4", now_ms()));
        let monitor = Monitor::primary().expect("monitor");
        let w = monitor.width().unwrap() & !1;
        let h = monitor.height().unwrap() & !1;
        let settings = Settings::new(
            monitor,
            CursorCaptureSettings::WithCursor,
            DrawBorderSettings::WithoutBorder,
            SecondaryWindowSettings::Default,
            MinimumUpdateIntervalSettings::Default,
            DirtyRegionSettings::Default,
            ColorFormat::Bgra8,
            (path.clone(), w, h, true),
        );
        let control = Recording::start_free_threaded(settings).expect("mulai rekam");
        let callback = control.callback();
        let mut lb = crate::modules::loopback::Loopback::prepare().expect("loopback");
        lb.run(Box::new(move |pcm| {
            if let Some(e) = callback.lock().encoder.as_mut() {
                let _ = e.send_audio_buffer(pcm, 0);
            }
        }));
        std::thread::sleep(std::time::Duration::from_secs(2));
        lb.stop();
        if let Some(encoder) = control.callback().lock().encoder.take() {
            encoder.finish().expect("finish");
        }
        control.stop().expect("stop");
        let bytes = std::fs::read(&path).unwrap_or_default();
        let size = bytes.len();
        // Trek audio MP4 ditandai handler "soun" di kotak hdlr.
        let has_audio = bytes.windows(4).any(|w| w == b"soun");
        println!("rekaman: {w}x{h}, {size} byte, trek audio: {has_audio}");
        let _ = std::fs::remove_file(&path);
        assert!(size > 0, "file rekaman kosong");
        assert!(has_audio, "rekaman tidak punya trek audio");
    }
}
