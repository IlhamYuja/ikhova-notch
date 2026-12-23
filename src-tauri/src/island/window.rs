use tauri::{PhysicalPosition, WebviewWindow};

/// Label jendela island di tauri.conf.json.
pub const ISLAND: &str = "island";

/// Monitor tempat island ditampilkan (nama perangkat, mis. `\\.\DISPLAY2`).
/// `None` = monitor utama.
static TARGET: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Taruh jendela island di tengah atas monitor pilihan (bawaan: monitor utama).
///
/// Jendelanya sendiri lebih besar dari kapsul (ruang untuk state Expanded);
/// area transparan di luar kapsul dibuat tembus klik oleh `hit::spawn_hit_tester`.
pub fn place_top_center(win: &WebviewWindow) -> tauri::Result<()> {
    let wanted = TARGET.lock().ok().and_then(|t| t.clone());
    let chosen = wanted.and_then(|name| {
        win.available_monitors()
            .ok()?
            .into_iter()
            .find(|m| m.name().map(|n| *n == name).unwrap_or(false))
    });
    let monitor = match chosen {
        Some(m) => Some(m),
        None => match win.primary_monitor()? {
            Some(m) => Some(m),
            None => win.current_monitor()?,
        },
    };
    if let Some(m) = monitor {
        let size = win.outer_size()?;
        let origin = m.position();
        let screen = m.size();
        let x = origin.x + (screen.width as i32 - size.width as i32) / 2;
        win.set_position(PhysicalPosition::new(x, origin.y))?;
    }
    Ok(())
}

/// Pilih monitor (nama) lalu pindahkan island ke sana. `None` = monitor utama.
pub fn set_target(win: &WebviewWindow, name: Option<String>) {
    let changed = TARGET.lock().map(|mut t| {
        let changed = *t != name;
        *t = name;
        changed
    });
    if changed.unwrap_or(true) {
        let _ = place_top_center(win);
    }
}

/// Sembunyikan island sebentar selama layar ditangkap (screenshot, color picker).
///
/// Dulu memakai `WDA_EXCLUDEFROMCAPTURE`, tetapi pada jendela transparan WebView2
/// pengaturan itu membuat seluruh latar jendela tampil hitam di layar.
pub fn without_island<T>(app: &tauri::AppHandle, f: impl FnOnce() -> T) -> T {
    use tauri::Manager;
    let win = app.get_webview_window(ISLAND);
    let hidden = win
        .as_ref()
        .is_some_and(|w| w.is_visible().unwrap_or(false) && w.hide().is_ok());
    if hidden {
        // Beri waktu DWM menggambar ulang layar tanpa island.
        std::thread::sleep(std::time::Duration::from_millis(160));
    }
    let out = f();
    if hidden {
        if let Some(w) = win {
            let _ = w.show();
        }
    }
    out
}

/// Ubah tinggi jendela island (piksel logis); lebar dan posisi tengah-atas tetap.
/// Dipanggil frontend agar panel bisa memanjang ke bawah mengikuti isi tab.
#[tauri::command]
pub fn set_island_height(window: WebviewWindow, height: f64) -> Result<(), String> {
    let scale = window.scale_factor().map_err(|e| e.to_string())?;
    let width = window.outer_size().map_err(|e| e.to_string())?.width as f64 / scale;
    let height = height.clamp(200.0, 2000.0);
    window
        .set_size(tauri::LogicalSize::new(width, height))
        .map_err(|e| e.to_string())?;
    place_top_center(&window).map_err(|e| e.to_string())
}
