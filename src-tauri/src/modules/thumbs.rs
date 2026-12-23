//! Thumbnail file dari Windows Shell (sama dengan yang tampil di File Explorer):
//! gambar, video (bingkai dari tengah video) dan cover album pada file musik.
//! Hasilnya data URL PNG kecil, disimpan sementara di memori.

use std::collections::HashMap;
use std::sync::Mutex;

use base64::Engine;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF, SIIGBF_BIGGERSIZEOK,
    SIIGBF_ICONONLY, SIIGBF_THUMBNAILONLY,
};
use windows_core::HSTRING;

/// Cache sederhana: path+ukuran → data URL (dibatasi agar memori tidak terus naik).
static CACHE: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
const CACHE_MAX: usize = 400;

#[tauri::command]
pub async fn file_thumbnail(path: String, size: Option<u32>) -> Option<String> {
    cached(path, size.unwrap_or(160).clamp(32, 512), false).await
}

/// Ikon file (mis. ikon aplikasi dari file .exe), untuk Task manager dan Screen time.
#[tauri::command]
pub async fn file_icon(path: String, size: Option<u32>) -> Option<String> {
    cached(path, size.unwrap_or(32).clamp(16, 256), true).await
}

async fn cached(path: String, size: u32, icon: bool) -> Option<String> {
    let key = format!("{}{size}|{path}", if icon { "i" } else { "t" });
    if let Some(hit) = CACHE
        .lock()
        .ok()
        .and_then(|c| c.as_ref().and_then(|m| m.get(&key).cloned()))
    {
        return hit;
    }
    let result = tauri::async_runtime::spawn_blocking(move || {
        if icon {
            image(&path, size, SIIGBF_ICONONLY)
        } else {
            thumbnail(&path, size)
        }
    })
    .await
    .ok()
    .flatten();
    if let Ok(mut cache) = CACHE.lock() {
        let map = cache.get_or_insert_with(HashMap::new);
        if map.len() >= CACHE_MAX {
            map.clear();
        }
        map.insert(key, result.clone());
    }
    result
}

/// Thumbnail asli saja (bukan ikon jenis file). `None` bila file tidak punya thumbnail.
pub fn thumbnail(path: &str, size: u32) -> Option<String> {
    image(path, size, SIIGBF_THUMBNAILONLY)
}

fn image(path: &str, size: u32, kind: SIIGBF) -> Option<String> {
    super::audio::com_init();
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path), None).ok()?;
        let bitmap = factory
            .GetImage(
                SIZE {
                    cx: size as i32,
                    cy: size as i32,
                },
                kind | SIIGBF_BIGGERSIZEOK,
            )
            .ok()?;
        let result = bitmap_to_png(bitmap, size);
        let _ = DeleteObject(bitmap.into());
        result
    }
}

unsafe fn bitmap_to_png(bitmap: HBITMAP, max: u32) -> Option<String> {
    unsafe {
        let mut info = BITMAP::default();
        if GetObjectW(
            bitmap.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut info as *mut _ as *mut _),
        ) == 0
        {
            return None;
        }
        let (w, h) = (info.bmWidth.unsigned_abs(), info.bmHeight.unsigned_abs());
        if w == 0 || h == 0 {
            return None;
        }
        let mut header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(
            dc,
            bitmap,
            0,
            h,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut header,
            DIB_RGB_COLORS,
        );
        let _ = DeleteDC(dc);
        if lines == 0 {
            return None;
        }
        // BGRA → RGBA. Thumbnail foto/video biasanya tanpa alfa (semua 0): jadikan buram.
        let no_alpha = pixels.chunks_exact(4).all(|p| p[3] == 0);
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
            if no_alpha {
                px[3] = 255;
            }
        }
        let (tw, th, small) = super::capture::downscale(&pixels, w, h, max);
        let png = super::capture::encode_png(&small, tw, th).ok()?;
        Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        ))
    }
}

/// Tes perangkat: `cargo test --lib thumbs::device -- --ignored --nocapture`.
#[cfg(test)]
mod device {
    #[test]
    #[ignore = "butuh Windows Shell"]
    fn reads_exe_icon() {
        let icon = super::image(r"C:\Windows\explorer.exe", 32, super::SIIGBF_ICONONLY);
        println!(
            "ikon explorer: {} byte",
            icon.as_ref().map(|s| s.len()).unwrap_or(0)
        );
        assert!(icon.is_some());
    }
}
