//! Pencarian cepat ala Spotlight: aplikasi (pintasan Start Menu), lalu file dan folder
//! di folder pribadi (Desktop, Dokumen, Unduhan, Gambar, Musik, Video).
//!
//! Indeks nama file dibangun di latar belakang saat start dan diperbarui tiap 15 menit.
//! Hanya nama dan path yang disimpan, di memori; isi file tidak dibaca.

use std::path::{Path, PathBuf};
use std::sync::RwLock;
use std::thread;
use std::time::Duration;

use serde::Serialize;
use tauri::{AppHandle, Manager};

const MAX_ENTRIES: usize = 150_000;
const MAX_DEPTH: usize = 7;
const SKIP_DIRS: [&str; 8] = [
    "node_modules",
    ".git",
    "appdata",
    "$recycle.bin",
    "target",
    ".cache",
    "__pycache__",
    ".venv",
];

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    App,
    Folder,
    File,
}

/// Satu item indeks. Nama tampilan adalah potongan dari `path` (tidak disalin) agar
/// indeks ratusan ribu file tetap hemat memori.
#[derive(Clone, Debug)]
struct Entry {
    lower: Box<str>,
    path: Box<str>,
    /// Rentang byte nama tampilan di dalam `path`.
    name: (u32, u32),
    kind: Kind,
}

impl Entry {
    fn name(&self) -> &str {
        &self.path[self.name.0 as usize..self.name.1 as usize]
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub kind: Kind,
    /// Folder induk, untuk ditampilkan di bawah nama.
    pub parent: String,
}

#[derive(Default)]
pub struct SearchIndex {
    entries: RwLock<Vec<Entry>>,
}

fn add(out: &mut Vec<Entry>, path: &Path, kind: Kind) {
    let full = path.to_string_lossy();
    let start = full.rfind(['\\', '/']).map(|i| i + 1).unwrap_or(0);
    // "Spotify.lnk" → "Spotify"
    let end = if kind == Kind::App {
        full.rfind('.').filter(|&i| i > start).unwrap_or(full.len())
    } else {
        full.len()
    };
    if start >= end {
        return;
    }
    out.push(Entry {
        lower: full[start..end].to_lowercase().into_boxed_str(),
        name: (start as u32, end as u32),
        path: full.into_owned().into_boxed_str(),
        kind,
    });
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<Entry>, apps: bool) {
    if depth > MAX_DEPTH || out.len() >= MAX_ENTRIES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let path = e.path();
        let Ok(ft) = e.file_type() else { continue };
        let lower = e.file_name().to_string_lossy().to_lowercase();
        if ft.is_dir() {
            if lower.starts_with('.') || SKIP_DIRS.contains(&lower.as_str()) {
                continue;
            }
            if !apps {
                add(out, &path, Kind::Folder);
            }
            walk(&path, depth + 1, out, apps);
        } else if apps {
            if (lower.ends_with(".lnk") || lower.ends_with(".url")) && !lower.contains("uninstall")
            {
                add(out, &path, Kind::App);
            }
        } else if !lower.starts_with('~') && !lower.ends_with(".tmp") && !lower.ends_with(".lnk") {
            add(out, &path, Kind::File);
        }
    }
}

fn build(app: &AppHandle) -> Vec<Entry> {
    let mut out = Vec::new();
    let start_menus = [
        std::env::var("ProgramData")
            .ok()
            .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs")),
        std::env::var("APPDATA")
            .ok()
            .map(|p| PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs")),
    ];
    for dir in start_menus.into_iter().flatten() {
        walk(&dir, 0, &mut out, true);
    }
    // Pintasan yang sama bisa ada di dua Start Menu.
    let mut seen = std::collections::HashSet::new();
    out.retain(|e| e.kind != Kind::App || seen.insert(e.lower.to_string()));

    let p = app.path();
    for dir in [
        p.desktop_dir(),
        p.document_dir(),
        p.download_dir(),
        p.picture_dir(),
        p.audio_dir(),
        p.video_dir(),
    ]
    .into_iter()
    .flatten()
    {
        add(&mut out, &dir, Kind::Folder);
        walk(&dir, 0, &mut out, false);
    }
    out.shrink_to_fit();
    out
}

pub fn start(app: AppHandle) {
    thread::spawn(move || loop {
        let entries = build(&app);
        if let Ok(mut slot) = app.state::<SearchIndex>().entries.write() {
            *slot = entries;
        }
        thread::sleep(Duration::from_secs(15 * 60));
    });
}

/// Skor kecocokan (lebih besar = lebih relevan), `None` bila tidak cocok.
pub fn score(name_lower: &str, terms: &[&str], kind: Kind) -> Option<i32> {
    let mut total = 0;
    for t in terms {
        let pos = name_lower.find(t)?;
        total += if pos == 0 {
            100
        } else if name_lower[..pos].ends_with([' ', '-', '_', '.', '(']) {
            60
        } else {
            20
        };
    }
    total += match kind {
        Kind::App => 80,
        Kind::Folder => 15,
        Kind::File => 0,
    };
    // Nama yang lebih pendek (lebih mirip kata yang diketik) diutamakan.
    total -= (name_lower.chars().count() as i32 / 4).min(30);
    Some(total)
}

#[tauri::command]
pub fn search_query(state: tauri::State<'_, SearchIndex>, query: String) -> Vec<Hit> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let terms: Vec<&str> = q.split_whitespace().collect();
    let Ok(entries) = state.entries.read() else {
        return Vec::new();
    };
    let mut hits: Vec<(i32, &Entry)> = entries
        .iter()
        .filter_map(|e| score(&e.lower, &terms, e.kind).map(|s| (s, e)))
        .collect();
    hits.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.lower.len().cmp(&b.1.lower.len()))
    });
    hits.into_iter()
        .take(30)
        .map(|(_, e)| Hit {
            name: e.name().to_string(),
            parent: Path::new(&*e.path)
                .parent()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: e.path.to_string(),
            kind: e.kind,
        })
        .collect()
}

#[tauri::command]
pub fn search_ready(state: tauri::State<'_, SearchIndex>) -> usize {
    state.entries.read().map(|e| e.len()).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{score, Kind};

    #[test]
    fn prefix_and_apps_rank_higher() {
        let app = score("spotify", &["spo"], Kind::App).unwrap();
        let file = score("laporan spotify.pdf", &["spo"], Kind::File).unwrap();
        let mid = score("despot.txt", &["spo"], Kind::File).unwrap();
        assert!(app > file && file > mid);
        assert_eq!(score("catatan.txt", &["xyz"], Kind::File), None);
        assert!(score("laporan keuangan 2026.xlsx", &["lap", "2026"], Kind::File).is_some());
    }
}
