//! Lirik tersinkron dari LRCLIB (https://lrclib.net, gratis, tanpa API key).
//! Hanya judul/artis/album/durasi lagu yang dikirim. Hasil di-cache di memori.

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::Value;

use super::net;

#[derive(Default)]
pub struct Lyrics {
    cache: Mutex<HashMap<String, Option<String>>>,
}

/// Lirik dalam format LRC ("[01:23.45] baris"), atau `None` bila tidak ada.
///
/// Urutan pencarian:
/// 1. judul/artis apa adanya (cocok untuk Spotify dan lagu lokal bertag rapi);
/// 2. judul/artis yang dibersihkan (YouTube, SoundCloud: "Artis - Judul (Official Video)",
///    channel "ArtisVEVO" / "Artis - Topic");
/// 3. pencarian bebas LRCLIB, dipilih yang durasinya paling dekat.
#[tauri::command]
pub async fn lyrics_get(
    state: tauri::State<'_, Lyrics>,
    title: String,
    artist: String,
    album: String,
    duration_ms: i64,
) -> Result<Option<String>, String> {
    let key = format!("{title}\u{1}{artist}");
    if let Some(hit) = state.cache.lock().ok().and_then(|c| c.get(&key).cloned()) {
        return Ok(hit);
    }
    let found =
        tauri::async_runtime::spawn_blocking(move || find(&title, &artist, &album, duration_ms))
            .await
            .map_err(|e| e.to_string())?;
    if let Ok(mut c) = state.cache.lock() {
        if c.len() > 200 {
            c.clear();
        }
        c.insert(key, found.clone());
    }
    Ok(found)
}

fn find(title: &str, artist: &str, album: &str, duration_ms: i64) -> Option<String> {
    let secs = (duration_ms > 0).then_some(duration_ms / 1000);
    let mut tried = Vec::new();
    for (i, (a, t)) in candidates(title, artist).into_iter().enumerate() {
        if t.is_empty() || tried.contains(&(a.clone(), t.clone())) {
            continue;
        }
        let mut url = format!(
            "https://lrclib.net/api/get?track_name={}&artist_name={}",
            super::weather::encode(&t),
            super::weather::encode(&a)
        );
        // Album hanya berguna untuk metadata asli; durasi selalu membantu.
        if i == 0 && !album.is_empty() {
            url.push_str(&format!("&album_name={}", super::weather::encode(album)));
        }
        if let Some(d) = secs {
            url.push_str(&format!("&duration={d}"));
        }
        // 404 = tidak ditemukan: bukan galat bagi pengguna.
        if let Some(lrc) = net::get_string(&url).ok().and_then(|b| synced(&b)) {
            return Some(lrc);
        }
        tried.push((a, t));
    }
    // Pencarian bebas dengan judul yang sudah dibersihkan.
    let (a, t) = tried.last().cloned().unwrap_or_default();
    let q = format!("{a} {t}");
    let url = format!(
        "https://lrclib.net/api/search?q={}",
        super::weather::encode(q.trim())
    );
    net::get_string(&url)
        .ok()
        .and_then(|b| best_match(&b, secs))
}

/// Pasangan (artis, judul) yang dicoba berurutan.
pub fn candidates(title: &str, artist: &str) -> Vec<(String, String)> {
    let mut out = vec![(artist.trim().to_string(), title.trim().to_string())];
    let cleaned_title = clean_title(title);
    let cleaned_artist = clean_artist(artist);
    if let Some((a, t)) = split_artist_title(&cleaned_title) {
        out.push((a, t));
    }
    out.push((cleaned_artist, cleaned_title));
    out
}

/// "Artis - Judul" / "Artis – Judul" → (artis, judul).
pub fn split_artist_title(title: &str) -> Option<(String, String)> {
    for sep in [" - ", " – ", " — ", " | "] {
        if let Some((a, t)) = title.split_once(sep) {
            let (a, t) = (clean_artist(a), t.trim().to_string());
            if !a.is_empty() && !t.is_empty() {
                return Some((a, t));
            }
        }
    }
    None
}

/// Buang tambahan khas YouTube/SoundCloud: "(Official Video)", "[Lyrics]", "ft. X", "#tag", dll.
pub fn clean_title(title: &str) -> String {
    let mut s = String::new();
    let mut depth = 0i32;
    for c in title.chars() {
        match c {
            '(' | '[' | '【' | '{' => depth += 1,
            ')' | ']' | '】' | '}' => depth = (depth - 1).max(0),
            _ if depth == 0 => s.push(c),
            _ => {}
        }
    }
    // Potong mulai dari penanda tambahan.
    let lower = s.to_lowercase();
    let mut cut = s.len();
    for marker in [
        " ft.",
        " ft ",
        " feat.",
        " feat ",
        " featuring ",
        " #",
        " | official",
        " official video",
        " official audio",
        " lyrics",
        " lirik",
        " (",
        "  ",
    ] {
        if let Some(i) = lower.find(marker) {
            cut = cut.min(i);
        }
    }
    // Cari pada indeks karakter yang aman (to_lowercase bisa mengubah panjang byte).
    let mut out = if lower.len() == s.len() {
        s[..cut].to_string()
    } else {
        s.clone()
    };
    out = out.replace(['"', '“', '”'], "");
    let trimmed = out
        .trim()
        .trim_end_matches(['-', '–', '|', ' '])
        .trim()
        .to_string();
    if trimmed.is_empty() {
        title.trim().to_string()
    } else {
        trimmed
    }
}

/// "The1975VEVO" → "The 1975", "Hindia - Topic" → "Hindia", "TaylorSwiftVEVO" → "Taylor Swift".
pub fn clean_artist(artist: &str) -> String {
    let mut a = artist.trim().to_string();
    for suffix in [
        " - Topic",
        "VEVO",
        "Vevo",
        " Official",
        "Official",
        " Music",
    ] {
        if a.len() > suffix.len() && a.ends_with(suffix) {
            a.truncate(a.len() - suffix.len());
            a = a.trim().to_string();
        }
    }
    // Pisahkan kata yang digabung: "TaylorSwift" → "Taylor Swift", "The1975" → "The 1975".
    let chars: Vec<char> = a.chars().collect();
    if !a.contains(' ') && chars.len() > 3 {
        let mut out = String::new();
        for (i, &c) in chars.iter().enumerate() {
            if i > 0 {
                let p = chars[i - 1];
                let split = (p.is_lowercase() && c.is_uppercase())
                    || (p.is_alphabetic() && c.is_ascii_digit())
                    || (p.is_ascii_digit() && c.is_alphabetic());
                if split {
                    out.push(' ');
                }
            }
            out.push(c);
        }
        a = out;
    }
    a
}

/// Dari hasil `api/search`: lirik bertimestamp dengan durasi terdekat (≤ 10 detik bila durasi diketahui).
pub fn best_match(body: &str, secs: Option<i64>) -> Option<String> {
    let list: Vec<Value> = serde_json::from_str(body).ok()?;
    list.iter()
        .filter_map(|v| {
            let lrc = v["syncedLyrics"]
                .as_str()
                .filter(|s| !s.trim().is_empty())?;
            let diff = match (secs, v["duration"].as_f64()) {
                (Some(want), Some(got)) => (got - want as f64).abs(),
                _ => 0.0,
            };
            (secs.is_none() || diff <= 10.0).then_some((diff, lrc))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, l)| l.to_string())
}

pub fn synced(body: &str) -> Option<String> {
    let json: Value = serde_json::from_str(body).ok()?;
    json["syncedLyrics"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_youtube_titles() {
        assert_eq!(
            clean_title("The 1975 - About You (Official)"),
            "The 1975 - About You"
        );
        assert_eq!(
            clean_title("Hindia - Evaluasi [Official Lyric Video]"),
            "Hindia - Evaluasi"
        );
        assert_eq!(clean_title("Lagu Bagus ft. Penyanyi Lain"), "Lagu Bagus");
        assert_eq!(clean_title("Judul #music #viral"), "Judul");
        assert_eq!(clean_title("(Intro)"), "(Intro)");
    }

    #[test]
    fn cleans_channel_names() {
        assert_eq!(clean_artist("The1975VEVO"), "The 1975");
        assert_eq!(clean_artist("TaylorSwiftVEVO"), "Taylor Swift");
        assert_eq!(clean_artist("Hindia - Topic"), "Hindia");
        assert_eq!(clean_artist("Feby Putri"), "Feby Putri");
    }

    #[test]
    fn candidates_prefer_split_title() {
        let c = candidates("The 1975 - About You (Official)", "The1975VEVO");
        assert_eq!(
            c[0],
            (
                "The1975VEVO".into(),
                "The 1975 - About You (Official)".into()
            )
        );
        assert_eq!(c[1], ("The 1975".into(), "About You".into()));
    }

    #[test]
    fn best_match_uses_closest_duration() {
        let body = r#"[{"duration":200,"syncedLyrics":"[00:01.00] a"},{"duration":327,"syncedLyrics":"[00:01.00] b"},{"duration":326,"syncedLyrics":null}]"#;
        assert_eq!(best_match(body, Some(326)).as_deref(), Some("[00:01.00] b"));
        assert_eq!(best_match(body, Some(100)), None);
    }

    #[test]
    fn reads_synced_lyrics_only() {
        assert_eq!(
            synced(r#"{"syncedLyrics":"[00:01.00] halo","plainLyrics":"halo"}"#).as_deref(),
            Some("[00:01.00] halo")
        );
        assert_eq!(
            synced(r#"{"syncedLyrics":null,"plainLyrics":"halo"}"#),
            None
        );
        assert_eq!(synced("bukan json"), None);
    }
}

/// Tes jaringan: `cargo test --lib lyrics::live -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    #[test]
    #[ignore = "butuh internet"]
    fn finds_youtube_style_metadata() {
        let lrc = super::find(
            "The 1975 - About You (Official)",
            "The1975VEVO",
            "",
            326_000,
        );
        println!(
            "ketemu: {}",
            lrc.as_ref().map(|l| l.lines().count()).unwrap_or(0)
        );
        assert!(lrc.is_some());
    }
}
