//! Hemat memori WebView2.
//!
//! Saat island tertutup, frontend meminta `MemoryUsageTargetLevel = Low`:
//! Chromium melepas cache dan memori renderer yang tidak terpakai. Saat panel
//! dibuka, level kembali `Normal` agar animasi dan interaksi tetap responsif.
//! API resmi WebView2 (ICoreWebView2_19), tersedia sejak runtime 1.0.1774.

use webview2_com::Microsoft::Web::WebView2::Win32::{
    ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW,
    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
};
use windows_core_wv2::Interface;

#[tauri::command]
pub fn set_memory_low(window: tauri::WebviewWindow, low: bool) -> Result<(), String> {
    window
        .with_webview(move |webview| {
            let level = if low {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            };
            // SAFETY: dipanggil di thread UI WebView2 oleh `with_webview`.
            unsafe {
                if let Ok(core) = webview.controller().CoreWebView2() {
                    if let Ok(core19) = core.cast::<ICoreWebView2_19>() {
                        let _ = core19.SetMemoryUsageTargetLevel(level);
                    }
                }
            }
        })
        .map_err(|e| e.to_string())
}
