//! Radio online dan podcast untuk pemutar di tab Media.
//! - Radio: direktori Radio Browser (radio-browser.info, gratis, tanpa API key).
//! - Podcast: pencarian iTunes Search API, lalu episode dibaca dari feed RSS podcast.
//!
//! Hanya kata pencarian dan alamat feed yang dikirim. Audionya diputar frontend.

use serde::Serialize;
use serde_json::Value;

use super::net;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Station {
    pub id: String,
    pub name: String,
    pub url: String,
    pub favicon: String,
    pub tags: String,
    pub country: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Podcast {
    pub id: String,
    pub name: String,
    pub author: String,
    pub feed: String,
    pub artwork: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Episode {
    pub title: String,
    pub url: String,
    pub published: String,
    pub duration_ms: u64,
    pub image: String,
}

const RADIO_API: &str = "https://de1.api.radio-browser.info/json/stations";

pub fn parse_stations(body: &str) -> Vec<Station> {
    let list: Vec<Value> = serde_json::from_str(body).unwrap_or_default();
    list.iter()
        .filter_map(|s| {
            let url = s["url_resolved"]
                .as_str()
                .filter(|u| !u.is_empty())
                .or_else(|| s["url"].as_str())?;
            Some(Station {
                id: s["stationuuid"].as_str().unwrap_or(url).to_string(),
                name: s["name"].as_str().unwrap_or("Radio").trim().to_string(),
                url: url.to_string(),
                favicon: s["favicon"].as_str().unwrap_or("").to_string(),
                tags: s["tags"]
                    .as_str()
                    .unwrap_or("")
                    .split(',')
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(", "),
                country: s["country"].as_str().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// Stasiun populer di Indonesia (`query` kosong) atau hasil pencarian nama.
#[tauri::command]
pub async fn radio_search(query: String) -> Result<Vec<Station>, String> {
    let url = if query.trim().is_empty() {
        format!("{RADIO_API}/bycountrycodeexact/ID?limit=40&order=clickcount&reverse=true&hidebroken=true")
    } else {
        format!(
            "{RADIO_API}/search?name={}&limit=40&order=clickcount&reverse=true&hidebroken=true",
            super::weather::encode(query.trim())
        )
    };
    tauri::async_runtime::spawn_blocking(move || net::get_string(&url).map(|b| parse_stations(&b)))
        .await
        .map_err(|e| e.to_string())?
}

pub fn parse_podcasts(body: &str) -> Vec<Podcast> {
    let json: Value = serde_json::from_str(body).unwrap_or_default();
    json["results"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    Some(Podcast {
                        id: p["collectionId"]
                            .as_i64()
                            .map(|i| i.to_string())
                            .unwrap_or_default(),
                        name: p["collectionName"].as_str()?.to_string(),
                        author: p["artistName"].as_str().unwrap_or("").to_string(),
                        feed: p["feedUrl"].as_str()?.to_string(),
                        artwork: p["artworkUrl600"]
                            .as_str()
                            .or_else(|| p["artworkUrl100"].as_str())
                            .unwrap_or("")
                            .to_string(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

#[tauri::command]
pub async fn podcast_search(query: String) -> Result<Vec<Podcast>, String> {
    let q = if query.trim().is_empty() {
        "podcast indonesia".to_string()
    } else {
        query.trim().to_string()
    };
    let url = format!(
        "https://itunes.apple.com/search?media=podcast&country=ID&limit=25&term={}",
        super::weather::encode(&q)
    );
    tauri::async_runtime::spawn_blocking(move || net::get_string(&url).map(|b| parse_podcasts(&b)))
        .await
        .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------- RSS sederhana

/// Isi tag pertama `<name ...>…</name>` (mendukung CDATA dan entitas dasar).
fn tag(block: &str, name: &str) -> Option<String> {
    let open = format!("<{name}");
    let start = block.find(&open)?;
    let after = &block[start + open.len()..];
    // Pastikan bukan tag lain yang berawalan sama (mis. <title> vs <titleX>).
    if !after.starts_with('>') && !after.starts_with(' ') {
        return None;
    }
    let gt = after.find('>')?;
    if after[..gt].ends_with('/') {
        return Some(String::new());
    }
    let body = &after[gt + 1..];
    let end = body.find(&format!("</{name}>"))?;
    Some(clean(&body[..end]))
}

fn attr(block: &str, tag_name: &str, attr_name: &str) -> Option<String> {
    let start = block.find(&format!("<{tag_name}"))?;
    let rest = &block[start..];
    let end = rest.find('>')?;
    let head = &rest[..end];
    let key = format!("{attr_name}=");
    let i = head.find(&key)? + key.len();
    let quote = head[i..].chars().next()?;
    let v = &head[i + 1..];
    Some(clean(&v[..v.find(quote)?]))
}

fn clean(s: &str) -> String {
    let s = s.trim();
    let s = s
        .strip_prefix("<![CDATA[")
        .and_then(|x| x.strip_suffix("]]>"))
        .unwrap_or(s);
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .trim()
        .to_string()
}

/// "01:02:03" / "62:03" / "3723" → ms
pub fn parse_duration(v: &str) -> u64 {
    let parts: Vec<u64> = v.trim().split(':').filter_map(|p| p.parse().ok()).collect();
    let secs = parts.iter().fold(0, |acc, p| acc * 60 + p);
    secs * 1000
}

pub fn parse_feed(xml: &str) -> Vec<Episode> {
    let channel_image = attr(xml, "itunes:image", "href").unwrap_or_default();
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<item") {
        let after = &rest[i..];
        let Some(end) = after.find("</item>") else {
            break;
        };
        let item = &after[..end];
        if let Some(url) = attr(item, "enclosure", "url") {
            out.push(Episode {
                title: tag(item, "title").unwrap_or_else(|| "Episode".into()),
                url,
                published: tag(item, "pubDate")
                    .map(|d| d.chars().take(16).collect())
                    .unwrap_or_default(),
                duration_ms: tag(item, "itunes:duration")
                    .map(|d| parse_duration(&d))
                    .unwrap_or(0),
                image: attr(item, "itunes:image", "href").unwrap_or_else(|| channel_image.clone()),
            });
        }
        rest = &after[end + 7..];
        if out.len() >= 60 {
            break;
        }
    }
    out
}

#[tauri::command]
pub async fn podcast_episodes(feed: String) -> Result<Vec<Episode>, String> {
    if !feed.starts_with("http") {
        return Err("Alamat feed tidak valid".into());
    }
    tauri::async_runtime::spawn_blocking(move || net::get_string(&feed).map(|b| parse_feed(&b)))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rss_items() {
        let xml = r#"<rss><channel><itunes:image href="https://x/c.jpg"/>
            <item><title><![CDATA[Ep 1: Halo & Selamat]]></title><pubDate>Mon, 21 Dec 2026 10:00:00 GMT</pubDate>
            <enclosure url="https://x/1.mp3" type="audio/mpeg"/><itunes:duration>01:02:03</itunes:duration></item>
            <item><title>Ep 2</title><enclosure url='https://x/2.mp3'/><itunes:duration>125</itunes:duration></item>
            </channel></rss>"#;
        let eps = parse_feed(xml);
        assert_eq!(eps.len(), 2);
        assert_eq!(eps[0].title, "Ep 1: Halo & Selamat");
        assert_eq!(eps[0].url, "https://x/1.mp3");
        assert_eq!(eps[0].duration_ms, 3_723_000);
        assert_eq!(eps[0].image, "https://x/c.jpg");
        assert_eq!(eps[1].duration_ms, 125_000);
    }

    #[test]
    fn parses_station_list() {
        let body = r#"[{"stationuuid":"a","name":" Prambors FM ","url":"http://x","url_resolved":"https://y","favicon":"","tags":"pop,top40,jakarta,hits","country":"Indonesia"}]"#;
        let s = parse_stations(body);
        assert_eq!(s[0].name, "Prambors FM");
        assert_eq!(s[0].url, "https://y");
        assert_eq!(s[0].tags, "pop, top40, jakarta");
    }
}
