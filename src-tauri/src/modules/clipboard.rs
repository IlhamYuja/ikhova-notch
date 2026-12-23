//! Riwayat clipboard (teks + gambar).
//!
//! - Dicek lewat `GetClipboardSequenceNumber` tiap 500 ms: satu angka, sangat ringan.
//! - Isi dari pengelola kata sandi diabaikan (format
//!   `ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory = 0`).
//! - Hanya di memori: riwayat hilang saat Ikhova Notch ditutup, tidak pernah ditulis ke disk.
//! - Maks. 50 item (yang disematkan tidak dihapus), maks. 5 gambar.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};
use windows_core::w;

pub const EVENT: &str = "clipboard-update";
const MAX_ITEMS: usize = 50;
const MAX_IMAGES: usize = 5;
const MAX_TEXT_CHARS: usize = 100_000;
const MAX_IMAGE_BYTES: usize = 16 * 1024 * 1024;
const MAX_PREVIEW_BYTES: usize = 6 * 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipItem {
    pub id: u64,
    /// "text" atau "image"
    pub kind: &'static str,
    /// Teks lengkap (untuk teks) atau keterangan (untuk gambar).
    pub text: String,
    pub width: i32,
    pub height: i32,
    pub pinned: bool,
    /// ms sejak epoch
    pub at: i64,
}

struct Entry {
    item: ClipItem,
    /// Data CF_DIB mentah, untuk gambar.
    dib: Option<Vec<u8>>,
}

#[derive(Default)]
pub struct Clipboard {
    entries: Mutex<VecDeque<Entry>>,
    next_id: Mutex<u64>,
    last_seq: Mutex<u32>,
}

// ---------------------------------------------------------------- perintah

#[tauri::command]
pub fn clipboard_list(state: tauri::State<'_, Clipboard>) -> Vec<ClipItem> {
    list(&state)
}

#[tauri::command]
pub fn clipboard_preview(state: tauri::State<'_, Clipboard>, id: u64) -> Option<String> {
    let entries = state.entries.lock().ok()?;
    let dib = entries.iter().find(|e| e.item.id == id)?.dib.as_ref()?;
    if dib.len() > MAX_PREVIEW_BYTES {
        return None;
    }
    let bmp = dib_to_bmp(dib)?;
    Some(format!(
        "data:image/bmp;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bmp)
    ))
}

/// Salin item kembali ke clipboard dan pindahkan ke paling atas.
#[tauri::command]
pub fn clipboard_copy(app: AppHandle, id: u64) -> Result<(), String> {
    let state = app.state::<Clipboard>();
    {
        let mut entries = state.entries.lock().map_err(|e| e.to_string())?;
        let pos = entries
            .iter()
            .position(|e| e.item.id == id)
            .ok_or("Item tidak ditemukan")?;
        let entry = entries.remove(pos).ok_or("Item tidak ditemukan")?;
        let result = match &entry.dib {
            Some(dib) => set_clipboard(CF_DIB.0 as u32, dib),
            None => {
                let mut wide: Vec<u16> = entry.item.text.encode_utf16().collect();
                wide.push(0);
                // SAFETY: slice u16 dibaca sebagai byte untuk disalin ke memori global.
                let bytes = unsafe {
                    std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2)
                };
                set_clipboard(CF_UNICODETEXT.0 as u32, bytes)
            }
        };
        entries.push_front(entry);
        result?;
        // Jangan catat ulang perubahan yang kita buat sendiri.
        if let Ok(mut seq) = state.last_seq.lock() {
            *seq = unsafe { GetClipboardSequenceNumber() };
        }
    }
    publish(&app);
    Ok(())
}

#[tauri::command]
pub fn clipboard_pin(app: AppHandle, id: u64, pinned: bool) {
    if let Ok(mut entries) = app.state::<Clipboard>().entries.lock() {
        if let Some(e) = entries.iter_mut().find(|e| e.item.id == id) {
            e.item.pinned = pinned;
        }
    }
    publish(&app);
}

#[tauri::command]
pub fn clipboard_delete(app: AppHandle, id: u64) {
    if let Ok(mut entries) = app.state::<Clipboard>().entries.lock() {
        entries.retain(|e| e.item.id != id);
    }
    publish(&app);
}

/// Hapus semua kecuali yang disematkan.
#[tauri::command]
pub fn clipboard_clear(app: AppHandle) {
    if let Ok(mut entries) = app.state::<Clipboard>().entries.lock() {
        entries.retain(|e| e.item.pinned);
    }
    publish(&app);
}

// ---------------------------------------------------------------- pemantau

pub fn start(app: AppHandle) {
    thread::spawn(move || {
        let state = app.state::<Clipboard>();
        if let Ok(mut seq) = state.last_seq.lock() {
            // Isi clipboard yang sudah ada sebelum Ikhova Notch berjalan tidak dicatat.
            *seq = unsafe { GetClipboardSequenceNumber() };
        }
        loop {
            thread::sleep(Duration::from_millis(500));
            let seq = unsafe { GetClipboardSequenceNumber() };
            let changed = match state.last_seq.lock() {
                Ok(mut last) if *last != seq => {
                    *last = seq;
                    true
                }
                _ => false,
            };
            if changed && capture(&state) {
                publish(&app);
            }
        }
    });
}

fn list(state: &Clipboard) -> Vec<ClipItem> {
    state
        .entries
        .lock()
        .map(|e| e.iter().map(|e| e.item.clone()).collect())
        .unwrap_or_default()
}

fn publish(app: &AppHandle) {
    let _ = app.emit(EVENT, list(&app.state::<Clipboard>()));
}

/// Baca isi clipboard saat ini dan tambahkan ke riwayat. `true` bila ada yang ditambah.
fn capture(state: &Clipboard) -> bool {
    let Some((text, dib)) = read_clipboard() else {
        return false;
    };
    let mut entries = match state.entries.lock() {
        Ok(e) => e,
        Err(_) => return false,
    };
    // Teks yang sama dengan item teratas tidak dicatat ulang.
    if let (Some(t), Some(top)) = (&text, entries.front()) {
        if top.dib.is_none() && &top.item.text == t {
            return false;
        }
    }
    let id = {
        let mut next = state.next_id.lock().map(|n| *n).unwrap_or(0);
        next += 1;
        if let Ok(mut n) = state.next_id.lock() {
            *n = next;
        }
        next
    };
    let at = now_ms();
    let entry = match (text, dib) {
        (Some(text), _) => Entry {
            item: ClipItem {
                id,
                kind: "text",
                text,
                width: 0,
                height: 0,
                pinned: false,
                at,
            },
            dib: None,
        },
        (None, Some(dib)) => {
            let (w, h) = dib_size(&dib);
            Entry {
                item: ClipItem {
                    id,
                    kind: "image",
                    text: format!("Gambar {w} × {h}"),
                    width: w,
                    height: h,
                    pinned: false,
                    at,
                },
                dib: Some(dib),
            }
        }
        _ => return false,
    };
    entries.push_front(entry);
    trim(&mut entries);
    true
}

/// Batasi jumlah item dan gambar; item yang disematkan tidak pernah dibuang.
pub fn trim_counts(kinds_pinned: &[(bool, bool)]) -> Vec<usize> {
    // Mengembalikan indeks yang harus dibuang, dari belakang ke depan.
    let mut drop = Vec::new();
    let (mut items, mut images) = (0usize, 0usize);
    for (i, (is_image, pinned)) in kinds_pinned.iter().enumerate() {
        if *pinned {
            continue;
        }
        items += 1;
        if *is_image {
            images += 1;
        }
        if items > MAX_ITEMS || (*is_image && images > MAX_IMAGES) {
            drop.push(i);
            items -= 1;
            if *is_image {
                images -= 1;
            }
        }
    }
    drop.reverse();
    drop
}

fn trim(entries: &mut VecDeque<Entry>) {
    let flags: Vec<(bool, bool)> = entries
        .iter()
        .map(|e| (e.dib.is_some(), e.item.pinned))
        .collect();
    for i in trim_counts(&flags) {
        entries.remove(i);
    }
}

// ---------------------------------------------------------------- Win32 clipboard

fn read_clipboard() -> Option<(Option<String>, Option<Vec<u8>>)> {
    unsafe {
        // Clipboard bisa sedang dipegang aplikasi lain: coba beberapa kali.
        let mut opened = false;
        for _ in 0..5 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            thread::sleep(Duration::from_millis(30));
        }
        if !opened {
            return None;
        }
        let result = read_open_clipboard();
        let _ = CloseClipboard();
        result
    }
}

/// SAFETY: clipboard harus sudah dibuka oleh thread ini.
unsafe fn read_open_clipboard() -> Option<(Option<String>, Option<Vec<u8>>)> {
    unsafe {
        let exclude = RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if IsClipboardFormatAvailable(exclude).is_ok() {
            return None;
        }
        let history = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if IsClipboardFormatAvailable(history).is_ok() {
            if let Some(bytes) = global_bytes(GetClipboardData(history).ok()?) {
                if bytes.len() >= 4
                    && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == 0
                {
                    return None;
                }
            }
        }
        if IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_ok() {
            let bytes = global_bytes(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?)?;
            let wide: Vec<u16> = bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|&c| c != 0)
                .take(MAX_TEXT_CHARS)
                .collect();
            let text = String::from_utf16_lossy(&wide);
            return if text.trim().is_empty() {
                None
            } else {
                Some((Some(text), None))
            };
        }
        if IsClipboardFormatAvailable(CF_DIB.0 as u32).is_ok() {
            let dib = global_bytes(GetClipboardData(CF_DIB.0 as u32).ok()?)?;
            if dib.len() >= 40 && dib.len() <= MAX_IMAGE_BYTES {
                return Some((None, Some(dib)));
            }
        }
        None
    }
}

/// Salin isi memori global milik clipboard.
unsafe fn global_bytes(handle: HANDLE) -> Option<Vec<u8>> {
    unsafe {
        let global = HGLOBAL(handle.0);
        let size = GlobalSize(global);
        let ptr = GlobalLock(global) as *const u8;
        if ptr.is_null() || size == 0 {
            return None;
        }
        let bytes = std::slice::from_raw_parts(ptr, size).to_vec();
        let _ = GlobalUnlock(global);
        Some(bytes)
    }
}

fn set_clipboard(format: u32, data: &[u8]) -> Result<(), String> {
    unsafe {
        OpenClipboard(None).map_err(|e| e.message())?;
        let result = (|| -> windows_core::Result<()> {
            EmptyClipboard()?;
            let global = GlobalAlloc(GMEM_MOVEABLE, data.len())?;
            let ptr = GlobalLock(global) as *mut u8;
            if ptr.is_null() {
                return Err(windows_core::Error::from_thread());
            }
            std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
            let _ = GlobalUnlock(global);
            // Setelah berhasil, memori menjadi milik sistem.
            SetClipboardData(format, Some(HANDLE(global.0)))?;
            Ok(())
        })();
        let _ = CloseClipboard();
        result.map_err(|e| e.message())
    }
}

// ---------------------------------------------------------------- DIB → BMP

fn le_u32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

pub fn dib_size(dib: &[u8]) -> (i32, i32) {
    if dib.len() < 12 {
        return (0, 0);
    }
    (le_u32(dib, 4) as i32, (le_u32(dib, 8) as i32).abs())
}

/// Tambahkan header file BMP (14 byte) di depan data CF_DIB.
pub fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let header = le_u32(dib, 0) as usize;
    let bit_count = u16::from_le_bytes([dib[14], dib[15]]) as u32;
    let compression = le_u32(dib, 16);
    let colors_used = le_u32(dib, 32) as usize;
    let colors = if colors_used > 0 {
        colors_used
    } else if bit_count <= 8 {
        1usize << bit_count
    } else {
        0
    };
    // BI_BITFIELDS dengan header 40 byte: 3 mask warna setelah header.
    let masks = if compression == 3 && header == 40 {
        12
    } else {
        0
    };
    let offset = 14 + header + colors * 4 + masks;
    let total = 14 + dib.len();
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&[0, 0, 0, 0]);
    out.extend_from_slice(&(offset as u32).to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------- dipakai modul lain

#[tauri::command]
pub fn clipboard_set_text(text: String) -> Result<(), String> {
    set_text(&text)
}

/// Salin teks ke clipboard.
pub fn set_text(text: &str) -> Result<(), String> {
    let mut wide: Vec<u16> = text.encode_utf16().collect();
    wide.push(0);
    let bytes: Vec<u8> = wide.iter().flat_map(|c| c.to_le_bytes()).collect();
    set_clipboard(CF_UNICODETEXT.0 as u32, &bytes)
}

/// Salin gambar RGBA (top-down) ke clipboard sebagai CF_DIB 32-bit bottom-up.
pub fn set_image_rgba(rgba: &[u8], w: u32, h: u32) -> Result<(), String> {
    let mut dib = Vec::with_capacity(40 + rgba.len());
    dib.extend_from_slice(&40u32.to_le_bytes());
    dib.extend_from_slice(&(w as i32).to_le_bytes());
    dib.extend_from_slice(&(h as i32).to_le_bytes()); // positif = bottom-up
    dib.extend_from_slice(&1u16.to_le_bytes());
    dib.extend_from_slice(&32u16.to_le_bytes());
    dib.extend_from_slice(&[0u8; 24]); // BI_RGB, ukuran, resolusi, warna
    let row = (w * 4) as usize;
    for y in (0..h as usize).rev() {
        for px in rgba[y * row..(y + 1) * row].chunks_exact(4) {
            dib.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    }
    set_clipboard(CF_DIB.0 as u32, &dib)
}

/// Salin daftar file (CF_HDROP), agar bisa ditempel di Explorer dengan Ctrl+V.
pub fn set_files(paths: &[String]) -> Result<(), String> {
    const CF_HDROP: u32 = 15;
    // DROPFILES: pFiles (u32) = 20, pt (2 × i32), fNC (BOOL), fWide (BOOL) = 1.
    let mut data = Vec::new();
    data.extend_from_slice(&20u32.to_le_bytes());
    data.extend_from_slice(&[0u8; 12]);
    data.extend_from_slice(&1u32.to_le_bytes());
    for p in paths {
        for c in p.encode_utf16().chain(std::iter::once(0)) {
            data.extend_from_slice(&c.to_le_bytes());
        }
    }
    data.extend_from_slice(&[0, 0]);
    set_clipboard(CF_HDROP, &data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dib_24bit(w: u32, h: u32) -> Vec<u8> {
        let mut d = vec![0u8; 40];
        d[0..4].copy_from_slice(&40u32.to_le_bytes());
        d[4..8].copy_from_slice(&w.to_le_bytes());
        d[8..12].copy_from_slice(&h.to_le_bytes());
        d[12..14].copy_from_slice(&1u16.to_le_bytes());
        d[14..16].copy_from_slice(&24u16.to_le_bytes());
        d.extend(vec![0u8; (w * h * 3) as usize]);
        d
    }

    #[test]
    fn bmp_header_points_at_pixels() {
        let dib = dib_24bit(2, 2);
        let bmp = dib_to_bmp(&dib).unwrap();
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(le_u32(&bmp, 2) as usize, bmp.len());
        assert_eq!(le_u32(&bmp, 10), 54);
        assert_eq!(dib_size(&dib), (2, 2));
        assert!(dib_to_bmp(&[0u8; 10]).is_none());
    }

    #[test]
    fn trimming_keeps_pinned_and_limits_images() {
        // 7 gambar tidak disematkan → 2 terlama dibuang; gambar disematkan tetap.
        let mut flags = vec![(true, false); 7];
        flags.push((true, true));
        let dropped = trim_counts(&flags);
        assert_eq!(dropped, vec![6, 5]);

        let texts = vec![(false, false); MAX_ITEMS + 3];
        assert_eq!(trim_counts(&texts).len(), 3);
    }
}
