mod island;
mod modules;

use std::sync::Arc;

use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// Hotkey global → nama aksi yang dikirim ke frontend (event `hotkey`).
const HOTKEYS: [(&str, &str); 7] = [
    ("ctrl+alt+space", "toggle"),
    // Cadangan bila Ctrl+Alt+Space sudah dipakai aplikasi lain.
    ("ctrl+alt+i", "toggle"),
    ("ctrl+alt+s", "screenshot"),
    ("ctrl+alt+a", "screenshot-area"),
    ("ctrl+alt+r", "record"),
    ("ctrl+alt+c", "picker"),
    ("ctrl+alt+f", "search"),
];

pub fn run() {
    let shortcuts: Vec<(Shortcut, &str)> = HOTKEYS
        .iter()
        .filter_map(|(keys, action)| keys.parse::<Shortcut>().ok().map(|s| (s, *action)))
        .collect();
    let hotkey_list: Vec<Shortcut> = shortcuts.iter().map(|(s, _)| *s).collect();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        if let Some((_, action)) = shortcuts.iter().find(|(s, _)| s == shortcut) {
                            let _ = app.emit("hotkey", *action);
                        }
                    }
                })
                .build(),
        )
        .manage(island::hit::HitState::default())
        .manage(Arc::new(modules::media::Media::default()))
        .manage(modules::weather::Weather::default())
        .manage(modules::clipboard::Clipboard::default())
        .manage(modules::capture::Recorder::default())
        .manage(modules::picker::Picker::default())
        .manage(modules::screentime::ScreenTime::default())
        .manage(modules::taskmgr::TaskManager::default())
        .manage(modules::search::SearchIndex::default())
        .manage(modules::ical::Calendars::default())
        .manage(modules::market::Market::default())
        .manage(modules::meeting::Meeting::default())
        .manage(modules::connectivity::Connectivity::default())
        .manage(modules::sysmon::SysMon::default())
        .manage(modules::lyrics::Lyrics::default())
        .invoke_handler(tauri::generate_handler![
            island::hit::set_hit_rect,
            island::window::set_island_height,
            island::display::display_settings,
            island::display::display_set,
            island::memory::set_memory_low,
            modules::media::media_state,
            modules::media::media_control,
            modules::media::media_seek,
            modules::media::media_set_repeat,
            modules::audio::audio_get,
            modules::audio::audio_set_volume,
            modules::audio::audio_set_mute,
            modules::audio::audio_set_mic_mute,
            modules::audio::audio_set_mic_volume,
            modules::audio::audio_mixer,
            modules::audio::audio_set_session,
            modules::audio::audio_set_output,
            modules::brightness::brightness_list,
            modules::brightness::brightness_set,
            modules::battery::battery_state,
            modules::weather::weather_get,
            modules::weather::weather_place,
            modules::weather::weather_search,
            modules::weather::weather_set_place,
            modules::weather::weather_use_device_location,
            modules::store::store_get,
            modules::store::store_set,
            modules::clipboard::clipboard_list,
            modules::clipboard::clipboard_preview,
            modules::clipboard::clipboard_copy,
            modules::clipboard::clipboard_pin,
            modules::clipboard::clipboard_delete,
            modules::clipboard::clipboard_clear,
            modules::clipboard::clipboard_set_text,
            island::fullscreen::fullscreen_state,
            modules::capture::screenshot_full,
            modules::capture::screenshot_area,
            modules::capture::recording_start,
            modules::capture::recording_stop,
            modules::capture::recording_active,
            modules::shelf::shelf_describe,
            modules::shelf::shelf_open,
            modules::shelf::shelf_reveal,
            modules::shelf::shelf_copy,
            modules::shelf::shelf_drag_out,
            modules::picker::picker_open,
            modules::picker::picker_image,
            modules::picker::picker_done,
            modules::wallpaper::wallpaper_settings,
            modules::wallpaper::wallpaper_update,
            modules::wallpaper::wallpaper_pick_folder,
            modules::wallpaper::wallpaper_next,
            modules::wallpaper::wallpaper_pick_image,
            modules::wallpaper::wallpaper_monitor_count,
            modules::notifications::notifications_status,
            modules::notifications::notifications_enable,
            modules::notifications::notifications_disable,
            modules::notifications::notifications_enabled,
            modules::privacy::privacy_state,
            modules::connectivity::network_state,
            modules::connectivity::bluetooth_devices,
            modules::sysmon::sysmon_stats,
            modules::lyrics::lyrics_get,
            modules::music::music_library,
            modules::music::music_add_folder,
            modules::music::music_remove_folder,
            modules::thumbs::file_thumbnail,
            modules::thumbs::file_icon,
            modules::control::control_state,
            modules::control::control_set_radio,
            modules::control::control_set_dark_mode,
            modules::control::control_set_hotspot,
            modules::control::control_set_battery_saver,
            modules::control::control_action,
            modules::screentime::screentime_report,
            modules::taskmgr::task_list,
            modules::taskmgr::task_end,
            modules::search::search_query,
            modules::search::search_ready,
            modules::ical::calendar_state,
            modules::ical::calendar_add,
            modules::ical::calendar_remove,
            modules::market::market_get,
            modules::market::market_set_watch,
            modules::radio::radio_search,
            modules::radio::podcast_search,
            modules::radio::podcast_episodes,
            modules::pdf::pdf_window_open,
            modules::pdf::pdf_pick,
            modules::pdf::pdf_allow,
            modules::pdf::pdf_save,
            modules::pdf::pdf_convert,
            modules::meeting::meeting_state,
            modules::meeting::meeting_install,
            modules::meeting::meeting_start,
            modules::meeting::meeting_stop,
            modules::translate::translate_text,
            modules::prayer::prayer_today,
            modules::prayer::prayer_set_enabled,
            modules::prayer::prayer_set_offset,
            modules::eyecare::eyecare_get,
            modules::eyecare::eyecare_set,
        ])
        .setup(move |app| {
            let win = app
                .get_webview_window(island::window::ISLAND)
                .expect("jendela island tidak ditemukan");
            island::window::place_top_center(&win)?;
            // Hotkey yang sudah dipakai aplikasi lain dilewati, bukan membuat aplikasi berhenti.
            for shortcut in &hotkey_list {
                if let Err(e) = app.global_shortcut().register(*shortcut) {
                    eprintln!("[hotkey] {shortcut} tidak bisa didaftarkan: {e}");
                }
            }
            island::tray::init_autostart(app.handle());
            if let Err(e) = island::tray::create(app) {
                eprintln!("[tray] {e}");
            }
            island::hit::spawn_hit_tester(app.handle().clone());
            modules::music::allow_folders(app.handle());
            modules::search::start(app.handle().clone());
            modules::ical::start(app.handle().clone());
            modules::market::start(app.handle().clone());
            island::display::start(app.handle().clone());
            modules::screentime::start(app.handle().clone());
            modules::prayer::start(app.handle().clone());
            modules::eyecare::start(app.handle().clone());
            modules::media::start(app.handle().clone());
            modules::audio::start(app.handle().clone());
            modules::brightness::start(app.handle().clone());
            modules::battery::start(app.handle().clone());
            modules::weather::start(app.handle().clone());
            modules::reminders::start(app.handle().clone());
            modules::clipboard::start(app.handle().clone());
            island::fullscreen::start(app.handle().clone());
            modules::wallpaper::start(app.handle().clone());
            modules::notifications::start(app.handle().clone());
            modules::privacy::start(app.handle().clone());
            modules::connectivity::start(
                app.handle().clone(),
                &app.state::<modules::connectivity::Connectivity>(),
            );
            win.show()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Ikhova Notch gagal dijalankan");
}
