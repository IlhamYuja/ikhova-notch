//! Media player lewat Windows SMTC (System Media Transport Controls).
//!
//! Satu API ini membaca sesi media dari Spotify, browser (YouTube, dll.),
//! VLC, Windows Media Player, dan pemutar lain yang terdaftar ke Windows.
//! Berbasis event: tidak ada polling. Setiap perubahan lagu, status putar,
//! atau posisi dikirim ke frontend sebagai event `media-update`.

use std::sync::{Arc, Mutex};
use std::thread;

use base64::Engine;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Media::MediaPlaybackAutoRepeatMode;
use windows::Storage::Streams::{Buffer, DataReader, InputStreamOptions};

pub const EVENT: &str = "media-update";

/// Batas ukuran cover yang dikirim ke frontend (cover Spotify biasanya 30–120 KB).
const MAX_COVER_BYTES: u64 = 1_500_000;

#[derive(Clone, Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaState {
    pub has_session: bool,
    /// Sesi milik Ikhova Notch sendiri (pemutar musik lokal di WebView2).
    pub own: bool,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Nama aplikasi yang ramah dibaca, mis. "Spotify", "Chrome".
    pub app: String,
    pub playing: bool,
    pub position_ms: i64,
    pub duration_ms: i64,
    /// Data URL gambar cover, atau `None` bila tidak ada.
    pub cover: Option<String>,
    /// Aplikasi mengizinkan posisi lagu digeser (YouTube, Spotify, dll.).
    pub can_seek: bool,
    /// Aplikasi mendukung mode ulang lewat Windows.
    pub can_repeat: bool,
    /// "off", "one", atau "all".
    pub repeat: String,
}

/// Status media terakhir + manajer SMTC, disimpan di state Tauri.
#[derive(Default)]
pub struct Media {
    last: Mutex<MediaState>,
    manager: Mutex<Option<SessionManager>>,
    /// Sesi yang sedang dipantau + token event-nya, untuk dilepas saat sesi berganti.
    watched: Mutex<Option<(Session, [i64; 3])>>,
    /// Cover lagu terakhir, agar gambar tidak dibaca ulang tiap event.
    cover_cache: Mutex<Option<CoverEntry>>,
}

/// (judul, artis) → data URL cover.
type CoverEntry = ((String, String), Option<String>);

#[tauri::command]
pub fn media_state(media: tauri::State<'_, Arc<Media>>) -> MediaState {
    media.last.lock().map(|s| s.clone()).unwrap_or_default()
}

/// Geser posisi lagu di aplikasi lain (ms).
#[tauri::command]
pub fn media_seek(media: tauri::State<'_, Arc<Media>>, position_ms: i64) -> Result<(), String> {
    let session = current_session(&media).ok_or("Tidak ada media yang diputar")?;
    let ok = session
        .TryChangePlaybackPositionAsync(position_ms.max(0) * 10_000)
        .and_then(|op| op.join())
        .map_err(|e| e.message())?;
    if ok {
        Ok(())
    } else {
        Err("Aplikasi ini tidak mengizinkan posisi digeser".into())
    }
}

/// Mode ulang di aplikasi lain: "off", "one", "all".
#[tauri::command]
pub fn media_set_repeat(media: tauri::State<'_, Arc<Media>>, mode: String) -> Result<(), String> {
    let session = current_session(&media).ok_or("Tidak ada media yang diputar")?;
    let mode = match mode.as_str() {
        "one" => MediaPlaybackAutoRepeatMode::Track,
        "all" => MediaPlaybackAutoRepeatMode::List,
        _ => MediaPlaybackAutoRepeatMode::None,
    };
    let ok = session
        .TryChangeAutoRepeatModeAsync(mode)
        .and_then(|op| op.join())
        .map_err(|e| e.message())?;
    if ok {
        Ok(())
    } else {
        Err("Aplikasi ini tidak mendukung mode ulang".into())
    }
}

fn current_session(media: &Media) -> Option<Session> {
    media
        .manager
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.GetCurrentSession().ok()))
}

#[tauri::command]
pub fn media_control(media: tauri::State<'_, Arc<Media>>, action: String) -> Result<(), String> {
    let session = media
        .manager
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.GetCurrentSession().ok()))
        .ok_or("Tidak ada media yang diputar")?;
    let op = match action.as_str() {
        "toggle" => session.TryTogglePlayPauseAsync(),
        "next" => session.TrySkipNextAsync(),
        "previous" => session.TrySkipPreviousAsync(),
        other => return Err(format!("Aksi tidak dikenal: {other}")),
    };
    op.and_then(|o| o.join())
        .map(|_| ())
        .map_err(|e| e.message())
}

/// Mulai memantau media di thread tersendiri.
pub fn start(app: AppHandle) {
    thread::spawn(move || {
        if let Err(e) = init(&app) {
            eprintln!("[media] SMTC tidak tersedia: {}", e.message());
        }
    });
}

fn init(app: &AppHandle) -> windows::core::Result<()> {
    let media = app.state::<Arc<Media>>().inner().clone();
    let manager = SessionManager::RequestAsync()?.join()?;

    let handle = app.clone();
    manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        watch_current(&handle);
        Ok(())
    }))?;

    if let Ok(mut slot) = media.manager.lock() {
        *slot = Some(manager);
    }
    watch_current(app);
    Ok(())
}

/// Pasang event pada sesi aktif (dan lepas dari sesi sebelumnya), lalu kirim status.
fn watch_current(app: &AppHandle) {
    let media = app.state::<Arc<Media>>().inner().clone();
    let current = media
        .manager
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.GetCurrentSession().ok()));

    if let Ok(mut watched) = media.watched.lock() {
        if let Some((old, tokens)) = watched.take() {
            let _ = old.RemoveMediaPropertiesChanged(tokens[0]);
            let _ = old.RemovePlaybackInfoChanged(tokens[1]);
            let _ = old.RemoveTimelinePropertiesChanged(tokens[2]);
        }
        if let Some(session) = current {
            let h1 = app.clone();
            let h2 = app.clone();
            let h3 = app.clone();
            let tokens = (
                session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    // Info lagu berubah: cover juga bisa berubah untuk judul yang sama
                    // (Chrome mengirim logonya dulu, thumbnail YouTube menyusul).
                    refresh_cover(&h1);
                    Ok(())
                })),
                session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                    publish(&h2);
                    Ok(())
                })),
                session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                    publish(&h3);
                    Ok(())
                })),
            );
            if let (Ok(a), Ok(b), Ok(c)) = tokens {
                *watched = Some((session, [a, b, c]));
            }
        }
    }
    publish(app);
}

/// Buang cover tersimpan lalu baca ulang, sekarang dan sekali lagi 1,5 detik kemudian.
fn refresh_cover(app: &AppHandle) {
    let media = app.state::<Arc<Media>>().inner().clone();
    if let Ok(mut c) = media.cover_cache.lock() {
        *c = None;
    }
    publish(app);
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        if let Ok(mut c) = handle.state::<Arc<Media>>().cover_cache.lock() {
            *c = None;
        }
        publish(&handle);
    });
}

/// Baca status sesi aktif dan kirim ke frontend bila berubah.
fn publish(app: &AppHandle) {
    let media = app.state::<Arc<Media>>().inner().clone();
    let session = media
        .manager
        .lock()
        .ok()
        .and_then(|m| m.as_ref().and_then(|m| m.GetCurrentSession().ok()));

    let state = match session {
        Some(s) => read_session(&media, &s).unwrap_or_default(),
        None => MediaState::default(),
    };

    let changed = match media.last.lock() {
        Ok(mut last) if *last != state => {
            *last = state.clone();
            true
        }
        _ => false,
    };
    if changed {
        let _ = app.emit(EVENT, state);
    }
}

fn read_session(media: &Media, session: &Session) -> windows::core::Result<MediaState> {
    let props = session.TryGetMediaPropertiesAsync()?.join()?;
    let title = props.Title()?.to_string_lossy();
    let artist = props.Artist()?.to_string_lossy();
    let album = props.AlbumTitle()?.to_string_lossy();
    let info = session.GetPlaybackInfo().ok();
    let playing = info
        .as_ref()
        .and_then(|i| i.PlaybackStatus().ok())
        .map(|s| s == PlaybackStatus::Playing)
        .unwrap_or(false);
    let controls = info.as_ref().and_then(|i| i.Controls().ok());
    let can_seek = controls
        .as_ref()
        .and_then(|c| c.IsPlaybackPositionEnabled().ok())
        .unwrap_or(false);
    let can_repeat = controls
        .as_ref()
        .and_then(|c| c.IsRepeatEnabled().ok())
        .unwrap_or(false);
    let repeat = info
        .as_ref()
        .and_then(|i| i.AutoRepeatMode().ok())
        .and_then(|m| m.Value().ok())
        .map(|m| match m {
            MediaPlaybackAutoRepeatMode::Track => "one",
            MediaPlaybackAutoRepeatMode::List => "all",
            _ => "off",
        })
        .unwrap_or("off")
        .to_string();
    let (position_ms, duration_ms) = session
        .GetTimelineProperties()
        .map(|t| {
            let pos = t.Position().map(|p| p.duration / 10_000).unwrap_or(0);
            let end = t.EndTime().map(|p| p.duration / 10_000).unwrap_or(0);
            (pos, end)
        })
        .unwrap_or((0, 0));
    let app_id = session.SourceAppUserModelId()?.to_string_lossy();

    let key = (title.clone(), artist.clone());
    let cached = media.cover_cache.lock().ok().and_then(|c| {
        c.as_ref()
            .filter(|(k, _)| *k == key)
            .map(|(_, v)| v.clone())
    });
    let cover = match cached {
        Some(c) => c,
        None => {
            let c = read_cover(&props).ok().flatten();
            // Spotify kadang mengirim judul dulu, cover menyusul: jangan cache "tidak ada".
            if c.is_some() {
                if let Ok(mut slot) = media.cover_cache.lock() {
                    *slot = Some((key, c.clone()));
                }
            }
            c
        }
    };

    Ok(MediaState {
        has_session: true,
        can_seek,
        can_repeat,
        repeat,
        own: is_own_app(&app_id),
        title,
        artist,
        album,
        app: friendly_app_name(&app_id),
        playing,
        position_ms,
        duration_ms,
        cover,
    })
}

fn read_cover(
    props: &windows::Media::Control::GlobalSystemMediaTransportControlsSessionMediaProperties,
) -> windows::core::Result<Option<String>> {
    let Ok(thumb) = props.Thumbnail() else {
        return Ok(None);
    };
    let stream = thumb.OpenReadAsync()?.join()?;
    let size = stream.Size()?;
    if size == 0 || size > MAX_COVER_BYTES {
        return Ok(None);
    }
    let mime = stream.ContentType()?.to_string_lossy();
    let buffer = Buffer::Create(size as u32)?;
    let filled = stream
        .ReadAsync(&buffer, size as u32, InputStreamOptions::None)?
        .join()?;
    let reader = DataReader::FromBuffer(&filled)?;
    let mut bytes = vec![0u8; reader.UnconsumedBufferLength()? as usize];
    reader.ReadBytes(&mut bytes)?;
    let mime = if mime.starts_with("image/") {
        mime
    } else {
        "image/jpeg".into()
    };
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(Some(format!("data:{mime};base64,{b64}")))
}

/// "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify" → "Spotify", "chrome.exe" → "Chrome".
/// Sesi SMTC dari WebView2 milik Ikhova Notch (pemutar lokal), agar tidak tampil dobel.
pub fn is_own_app(app_id: &str) -> bool {
    let lower = app_id.to_lowercase();
    lower.contains("winisland") || lower.contains("ikhova") || lower.contains("msedgewebview2")
}

pub fn friendly_app_name(app_id: &str) -> String {
    let lower = app_id.to_lowercase();
    let known = [
        ("spotify", "Spotify"),
        ("chrome", "Chrome"),
        ("msedge", "Edge"),
        ("firefox", "Firefox"),
        ("opera", "Opera"),
        ("brave", "Brave"),
        ("vlc", "VLC"),
        ("zunemusic", "Media Player"),
        ("zunevideo", "Film & TV"),
        ("applemusic", "Apple Music"),
        ("youtube", "YouTube Music"),
    ];
    if let Some((_, name)) = known.iter().find(|(k, _)| lower.contains(k)) {
        return (*name).to_string();
    }
    let tail = app_id.rsplit('!').next().unwrap_or(app_id);
    let tail = tail.trim_end_matches(".exe").trim_end_matches(".EXE");
    let mut chars = tail.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::friendly_app_name;

    #[test]
    fn app_names_are_friendly() {
        assert_eq!(
            friendly_app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
        assert_eq!(friendly_app_name("Spotify.exe"), "Spotify");
        assert_eq!(friendly_app_name("chrome.exe"), "Chrome");
        assert_eq!(friendly_app_name("MSEdge"), "Edge");
        assert_eq!(
            friendly_app_name("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"),
            "Media Player"
        );
        assert_eq!(friendly_app_name("foobar2000.exe"), "Foobar2000");
        assert_eq!(friendly_app_name(""), "");
    }
}
