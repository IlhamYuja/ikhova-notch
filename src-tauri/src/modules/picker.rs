//! Color picker: layar dibekukan (screenshot monitor utama), ditampilkan di jendela
//! layar penuh sementara, lalu pengguna memilih piksel dengan kaca pembesar.
//! Jendela ditutup setelah memilih, jadi memorinya hanya terpakai sesaat.

use std::sync::Mutex;

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

use super::{capture, clipboard};

pub const LABEL: &str = "picker";
pub const EVENT: &str = "color-picked";

/// Argumen WebView2 harus sama untuk semua jendela (satu environment WebView2).
pub const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,BackForwardCache,Translate,AutofillServerCommunication --disable-gpu --disable-background-networking --disable-component-update --disable-sync --renderer-process-limit=1";

#[derive(Default)]
pub struct Picker {
    image: Mutex<Option<String>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Picked {
    pub hex: String,
}

#[tauri::command]
pub async fn picker_open(app: AppHandle) -> Result<(), String> {
    if app.get_webview_window(LABEL).is_some() {
        return Ok(());
    }
    let handle = app.clone();
    let image = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let (rgba, w, h) = capture::capture_primary(&handle)?;
        let png = capture::encode_png(&rgba, w, h)?;
        Ok(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(png)
        ))
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Ok(mut slot) = app.state::<Picker>().image.lock() {
        *slot = Some(image);
    }
    let monitor = app
        .primary_monitor()
        .map_err(|e| e.to_string())?
        .ok_or("Monitor tidak ditemukan")?;
    let scale = monitor.scale_factor();
    let pos = monitor.position().to_logical::<f64>(scale);
    let size = monitor.size().to_logical::<f64>(scale);
    WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html?picker".into()))
        .title("Pilih warna")
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .shadow(false)
        .position(pos.x, pos.y)
        .inner_size(size.width, size.height)
        .focused(true)
        .additional_browser_args(BROWSER_ARGS)
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Gambar layar beku untuk jendela picker (diambil sekali, lalu dibuang).
#[tauri::command]
pub fn picker_image(app: AppHandle) -> Option<String> {
    app.state::<Picker>().image.lock().ok()?.take()
}

/// Selesai: salin HEX ke clipboard, beri tahu island, tutup jendela. `None` = batal.
#[tauri::command]
pub fn picker_done(app: AppHandle, hex: Option<String>) -> Result<(), String> {
    if let Some(hex) = &hex {
        clipboard::set_text(hex)?;
        let _ = app.emit(EVENT, Picked { hex: hex.clone() });
    }
    if let Some(window) = app.get_webview_window(LABEL) {
        window.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}
