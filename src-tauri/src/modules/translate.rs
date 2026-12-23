//! Terjemahan gratis tanpa kunci API:
//! 1. Google Translate lewat endpoint publik yang dipakai ekstensi Chrome
//!    (`clients5.google.com`, client=dict-chrome-ex) — tidak resmi, bisa berubah;
//!    endpoint `translate.googleapis.com` menolak koneksi TLS bawaan Windows (429);
//! 2. bila gagal, MyMemory (api.mymemory.translated.net), API gratis resmi tanpa kunci.
//!
//! Hanya teks yang diterjemahkan yang dikirim.

use serde::Serialize;
use serde_json::Value;

use super::net;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Translation {
    pub text: String,
    /// Bahasa sumber yang terdeteksi (mis. "en"), bila diketahui.
    pub source: String,
    pub engine: String,
}

/// Potong teks panjang per kalimat agar alamat permintaan tidak terlalu panjang.
pub fn split(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for part in text.split_inclusive(['.', '!', '?', '\n']) {
        if cur.len() + part.len() > max && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        if part.len() > max {
            // Kalimat sangat panjang: potong per kata.
            for word in part.split_inclusive(' ') {
                if cur.len() + word.len() > max && !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
                cur.push_str(word);
            }
        } else {
            cur.push_str(part);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// Jawaban Google: [[["terjemahan","asli",...],...], null, "en", ...]
pub fn parse_google(body: &str) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(body).ok()?;
    let text: String = v[0]
        .as_array()?
        .iter()
        .filter_map(|s| s[0].as_str())
        .collect();
    let src = v[2].as_str().unwrap_or("").to_string();
    (!text.is_empty()).then_some((text, src))
}

/// Jawaban endpoint ekstensi Chrome: [["terjemahan","en"]] atau ["terjemahan"].
pub fn parse_chrome_ext(body: &str) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(body).ok()?;
    let first = &v[0];
    let (text, src) = match first {
        Value::Array(a) => (
            a.first()?.as_str()?.to_string(),
            a.get(1).and_then(|s| s.as_str()).unwrap_or("").to_string(),
        ),
        Value::String(t) => (t.clone(), String::new()),
        _ => return None,
    };
    (!text.is_empty()).then_some((text, src))
}

fn google(text: &str, from: &str, to: &str) -> Option<(String, String)> {
    let q = super::weather::encode(text);
    let (sl, tl) = (super::weather::encode(from), super::weather::encode(to));
    let ext = format!(
        "https://clients5.google.com/translate_a/t?client=dict-chrome-ex&sl={sl}&tl={tl}&q={q}"
    );
    if let Some(r) = net::get_string(&ext)
        .ok()
        .and_then(|b| parse_chrome_ext(&b))
    {
        return Some(r);
    }
    let gtx = format!(
        "https://translate.googleapis.com/translate_a/single?client=gtx&sl={sl}&tl={tl}&dt=t&q={q}"
    );
    parse_google(&net::get_string(&gtx).ok()?)
}

fn mymemory(text: &str, from: &str, to: &str) -> Option<String> {
    let from = if from == "auto" { "autodetect" } else { from };
    let url = format!(
        "https://api.mymemory.translated.net/get?q={}&langpair={}|{}",
        super::weather::encode(text),
        super::weather::encode(from),
        super::weather::encode(to)
    );
    let v: Value = serde_json::from_str(&net::get_string(&url).ok()?).ok()?;
    v["responseData"]["translatedText"]
        .as_str()
        .map(str::to_string)
        .filter(|t| !t.is_empty())
}

pub fn translate_blocking(text: &str, from: &str, to: &str) -> Result<Translation, String> {
    let parts = split(text, 1500);
    let mut out = String::new();
    let mut source = String::new();
    let mut engine = "Google";
    for part in &parts {
        if let Some((t, src)) = google(part, from, to) {
            out.push_str(&t);
            if source.is_empty() {
                source = src;
            }
        } else if let Some(t) = mymemory(part, from, to) {
            engine = "MyMemory";
            out.push_str(&t);
            out.push(' ');
        } else {
            return Err("Layanan terjemahan tidak bisa dihubungi".into());
        }
    }
    Ok(Translation {
        text: out.trim().to_string(),
        source,
        engine: engine.into(),
    })
}

#[tauri::command]
pub async fn translate_text(
    text: String,
    from: Option<String>,
    to: String,
) -> Result<Translation, String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Ok(Translation {
            text: String::new(),
            source: String::new(),
            engine: String::new(),
        });
    }
    let from = from.unwrap_or_else(|| "auto".into());
    tauri::async_runtime::spawn_blocking(move || translate_blocking(&text, &from, &to))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_google_and_splits() {
        let body = r#"[[["Halo dunia. ","Hello world. ",null,null,1],["Apa kabar?","How are you?",null,null,1]],null,"en"]"#;
        assert_eq!(
            parse_google(body),
            Some(("Halo dunia. Apa kabar?".into(), "en".into()))
        );
        assert_eq!(
            parse_chrome_ext(r#"[["Selamat pagi","en"]]"#),
            Some(("Selamat pagi".into(), "en".into()))
        );
        assert_eq!(
            parse_chrome_ext(r#"["Selamat pagi"]"#),
            Some(("Selamat pagi".into(), String::new()))
        );
        let parts = split("Satu. Dua. Tiga.", 8);
        assert_eq!(parts, vec!["Satu.", " Dua.", " Tiga."]);
    }
}

/// Tes jaringan: `cargo test --lib translate::live -- --ignored --nocapture`.
#[cfg(test)]
mod live {
    #[test]
    #[ignore = "butuh internet"]
    fn translates_english_to_indonesian() {
        let t = super::translate_blocking(
            "Good morning, everyone. Let's start the meeting.",
            "auto",
            "id",
        )
        .unwrap();
        println!("{} ({} via {})", t.text, t.source, t.engine);
        assert!(!t.text.is_empty());
    }
}
