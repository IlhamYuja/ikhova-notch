//! Ikon tray (area jam): buka panel, jalankan saat Windows mulai, keluar.
//! "Jalankan saat Windows mulai" memakai kunci `HKCU\...\Run` milik pengguna sendiri.

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Emitter};

const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_NAME: &str = "Ikhova Notch";

fn reg(args: &[&str]) -> bool {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn autostart_enabled() -> bool {
    reg(&["query", RUN_KEY, "/v", RUN_NAME])
}

pub fn set_autostart(on: bool) -> bool {
    if on {
        let Ok(exe) = std::env::current_exe() else {
            return false;
        };
        let value = format!("\"{}\"", exe.to_string_lossy());
        reg(&[
            "add", RUN_KEY, "/v", RUN_NAME, "/t", "REG_SZ", "/d", &value, "/f",
        ])
    } else {
        reg(&["delete", RUN_KEY, "/v", RUN_NAME, "/f"])
    }
}

/// Saat pertama kali dijalankan dari hasil instalasi: langsung aktifkan "Jalankan saat
/// Windows mulai" tanpa perlu diklik. Setelah itu pilihan pengguna di menu tray dihormati
/// (bila dimatikan, tidak dinyalakan lagi). Bila aktif, lokasi exe diperbarui (mis. setelah
/// pindah folder instalasi). Build pengembangan (`target\`) tidak didaftarkan.
pub fn init_autostart(app: &AppHandle) {
    let dev_build = std::env::current_exe()
        .map(|p| p.to_string_lossy().to_lowercase().contains("\\target\\"))
        .unwrap_or(true);
    if dev_build {
        return;
    }
    if crate::modules::store::read(app, "autostart-initialized").is_none() {
        set_autostart(true);
        let _ = crate::modules::store::write(
            app,
            "autostart-initialized",
            &serde_json::Value::Bool(true),
        );
    } else if autostart_enabled() {
        set_autostart(true);
    }
}

fn toggle_panel(app: &AppHandle) {
    let _ = app.emit("hotkey", "toggle");
}

pub fn create(app: &App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Buka panel", true, None::<&str>)?;
    let auto = CheckMenuItem::with_id(
        app,
        "autostart",
        "Jalankan saat Windows mulai",
        true,
        autostart_enabled(),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "Keluar", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &auto, &sep, &quit])?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("Ikhova Notch")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| match event.id.as_ref() {
            "open" => toggle_panel(app),
            "autostart" => {
                let want = !autostart_enabled();
                set_autostart(want);
                let _ = auto.set_checked(autostart_enabled());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle_panel(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
