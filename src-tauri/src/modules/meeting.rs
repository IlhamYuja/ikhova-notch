//! Catatan meeting otomatis (speech-to-text) dengan Whisper yang berjalan di laptop.
//!
//! - Mesin: whisper.cpp versi resmi siap pakai (`whisper-server.exe`) dan model
//!   `ggml-small-q5_1`, diunduh sekali dari dalam aplikasi ke folder data aplikasi.
//!   Suara meeting tidak pernah dikirim ke internet; server hanya mendengar di 127.0.0.1.
//! - Sumber suara: suara sistem (peserta Zoom/Meet/Teams, lewat loopback) dan/atau
//!   mikrofon, masing-masing disaring (anti-aliasing) ke 16 kHz mono lalu dicampur.
//! - Teks sementara muncul selagi orang bicara (potongan yang sedang berjalan
//!   ditranskrip ulang kira-kira tiap detik), lalu dikunci saat ada jeda bicara.
//! - Bahasa dikunci (tidak ditebak ulang per potongan), kalimat sebelumnya dikirim
//!   sebagai konteks, dan hasil yang tidak yakin (halusinasi saat bising) dibuang.
//! - Saat berhenti, transkrip disimpan sebagai catatan baru di tab Catatan.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::loopback::Loopback;
use super::{net, store};

pub const TEXT_EVENT: &str = "meeting-text";
pub const PARTIAL_EVENT: &str = "meeting-partial";
pub const STATE_EVENT: &str = "meeting-state";
pub const DOWNLOAD_EVENT: &str = "meeting-download";

const BIN_URL: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";
const MODEL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small-q5_1.bin";
const MODEL_FILE: &str = "ggml-small-q5_1.bin";

const RATE: usize = 16_000;
/// Kunci kalimat setelah jeda bicara 0,6 dtk (min. 1,5 dtk ucapan), paksa di 10 dtk.
const MIN_CHUNK: usize = RATE * 3 / 2;
const MAX_CHUNK: usize = RATE * 10;
const PAUSE: usize = RATE * 6 / 10;
/// Teks sementara: mulai setelah 0,8 dtk ucapan, diperbarui tiap ±0,9 dtk.
const PARTIAL_MIN: usize = RATE * 8 / 10;
const PARTIAL_EVERY: Duration = Duration::from_millis(900);
/// Batas bawah ambang hening (ambang sebenarnya mengikuti kebisingan ruangan).
const SILENCE_RMS: f32 = 0.004;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// Detik sejak rekaman dimulai.
    pub at: u64,
    pub text: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingState {
    pub installed: bool,
    pub downloading: bool,
    pub recording: bool,
    /// ms sejak epoch saat mulai merekam.
    pub started_at: i64,
    pub lines: Vec<Line>,
    pub error: Option<String>,
}

struct Session {
    stop: Arc<AtomicBool>,
    server: Child,
    worker: Option<thread::JoinHandle<()>>,
    started: i64,
}

#[derive(Default)]
pub struct Meeting {
    session: Mutex<Option<Session>>,
    lines: Arc<Mutex<Vec<Line>>>,
    downloading: AtomicBool,
    error: Mutex<Option<String>>,
}

fn base_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("whisper"))
}

fn server_exe(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(base_dir(app)?
        .join("bin")
        .join("Release")
        .join("whisper-server.exe"))
}

fn model_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(base_dir(app)?.join(MODEL_FILE))
}

fn installed(app: &AppHandle) -> bool {
    matches!((server_exe(app), model_path(app)), (Ok(e), Ok(m)) if e.exists() && m.exists())
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn hidden(cmd: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000) // CREATE_NO_WINDOW
}

fn state(app: &AppHandle) -> MeetingState {
    let m = app.state::<Meeting>();
    let (recording, started_at) = m
        .session
        .lock()
        .map(|s| s.as_ref().map(|s| (true, s.started)).unwrap_or((false, 0)))
        .unwrap_or((false, 0));
    MeetingState {
        installed: installed(app),
        downloading: m.downloading.load(Ordering::SeqCst),
        recording,
        started_at,
        lines: m.lines.lock().map(|l| l.clone()).unwrap_or_default(),
        error: m.error.lock().ok().and_then(|e| e.clone()),
    }
}

fn publish(app: &AppHandle) {
    let _ = app.emit(STATE_EVENT, state(app));
}

#[tauri::command]
pub fn meeting_state(app: AppHandle) -> MeetingState {
    state(&app)
}

// ---------------------------------------------------------------- unduh mesin + model

#[tauri::command]
pub async fn meeting_install(app: AppHandle) -> Result<(), String> {
    let m = app.state::<Meeting>();
    if m.downloading.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    if let Ok(mut e) = m.error.lock() {
        *e = None;
    }
    publish(&app);
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || install(&handle))
        .await
        .map_err(|e| e.to_string())?;
    let m = app.state::<Meeting>();
    m.downloading.store(false, Ordering::SeqCst);
    if let Err(e) = &result {
        if let Ok(mut slot) = m.error.lock() {
            *slot = Some(e.clone());
        }
    }
    publish(&app);
    result
}

fn install(app: &AppHandle) -> Result<(), String> {
    let dir = base_dir(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let emit = |stage: &str, done: u64, total: Option<u64>| {
        let _ = app.emit(
            DOWNLOAD_EVENT,
            serde_json::json!({ "stage": stage, "done": done, "total": total }),
        );
    };
    if !server_exe(app)?.exists() {
        let zip = dir.join("whisper-bin.zip");
        net::download(BIN_URL, &zip, |d, t| emit("mesin", d, t))?;
        let out = dir.join("bin");
        let script = format!(
            "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
            zip.to_string_lossy().replace('\'', "''"),
            out.to_string_lossy().replace('\'', "''")
        );
        let ok = hidden(Command::new("powershell").args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            &script,
        ]))
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
        let _ = std::fs::remove_file(&zip);
        if !ok || !server_exe(app)?.exists() {
            return Err("Gagal membuka paket Whisper".into());
        }
    }
    let model = model_path(app)?;
    if !model.exists() {
        net::download(MODEL_URL, &model, |d, t| emit("model", d, t))?;
    }
    Ok(())
}

// ---------------------------------------------------------------- audio → teks

/// Penurun laju 48 kHz → 16 kHz dengan filter low-pass FIR (potong ±7 kHz).
/// Rata-rata 3 sampel (cara lama) membiarkan frekuensi tinggi "terlipat" menjadi
/// desis yang membuat Whisper salah dengar. Menyimpan sisa sampel antar-paket.
pub struct Decimator {
    taps: Vec<f32>,
    hist: VecDeque<f32>,
    phase: usize,
}

impl Default for Decimator {
    fn default() -> Self {
        const N: usize = 47;
        let fc = 7_000.0 / 48_000.0;
        let mid = (N - 1) as f32 / 2.0;
        let mut taps: Vec<f32> = (0..N)
            .map(|i| {
                let x = i as f32 - mid;
                let sinc = if x == 0.0 {
                    2.0 * fc
                } else {
                    (2.0 * std::f32::consts::PI * fc * x).sin() / (std::f32::consts::PI * x)
                };
                let w =
                    0.54 - 0.46 * (2.0 * std::f32::consts::PI * i as f32 / (N - 1) as f32).cos();
                sinc * w
            })
            .collect();
        let sum: f32 = taps.iter().sum();
        taps.iter_mut().for_each(|t| *t /= sum);
        Self {
            hist: VecDeque::from(vec![0.0; N]),
            taps,
            phase: 0,
        }
    }
}

impl Decimator {
    /// PCM 16-bit stereo 48 kHz → mono 16 kHz.
    pub fn push(&mut self, pcm: &[u8]) -> Vec<f32> {
        let mut out = Vec::with_capacity(pcm.len() / 12 + 1);
        for f in pcm.chunks_exact(4) {
            let l = i16::from_le_bytes([f[0], f[1]]) as f32;
            let r = i16::from_le_bytes([f[2], f[3]]) as f32;
            self.hist.pop_front();
            self.hist.push_back((l + r) / 2.0 / 32768.0);
            self.phase = (self.phase + 1) % 3;
            if self.phase == 0 {
                out.push(self.hist.iter().zip(&self.taps).map(|(a, b)| a * b).sum());
            }
        }
        out
    }
}

/// Satu kali pakai (untuk tes): stereo 48 kHz → mono 16 kHz.
#[cfg(test)]
pub fn downsample(pcm: &[u8]) -> Vec<f32> {
    Decimator::default().push(pcm)
}

/// Naikkan potongan yang pelan (mikrofon jauh/sensitivitas rendah) hingga puncak ±0,7,
/// maksimal 8×. Whisper jauh lebih akurat pada suara yang cukup keras.
pub fn normalize(samples: &[f32]) -> Vec<f32> {
    let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    let gain = if peak > 0.0 {
        (0.7 / peak).clamp(1.0, 8.0)
    } else {
        1.0
    };
    samples
        .iter()
        .map(|v| (v * gain).clamp(-1.0, 1.0))
        .collect()
}

/// Ambang hening yang menyesuaikan kebisingan ruangan.
struct NoiseFloor(f32);

impl NoiseFloor {
    fn feed(&mut self, window_rms: f32) {
        if window_rms < self.0 {
            self.0 = window_rms;
        } else {
            self.0 += (window_rms - self.0) * 0.01;
        }
    }
    fn threshold(&self) -> f32 {
        (self.0 * 3.0).clamp(SILENCE_RMS, 0.03)
    }
}

pub fn rms(s: &[f32]) -> f32 {
    if s.is_empty() {
        return 0.0;
    }
    (s.iter().map(|v| v * v).sum::<f32>() / s.len() as f32).sqrt()
}

pub fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&(RATE as u32).to_le_bytes());
    out.extend_from_slice(&((RATE * 2) as u32).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    out
}

/// Kalimat yang sering "dikarang" Whisper saat audio hening atau bising.
const HALLUCINATIONS: [&str; 10] = [
    "terima kasih telah menonton",
    "terima kasih sudah menonton",
    "jangan lupa like",
    "subtitle by",
    "subtitles by",
    "thanks for watching",
    "thank you for watching",
    "please subscribe",
    "amara.org",
    "and i'm going to be back",
];

/// Buang keluaran Whisper yang bukan ucapan: "[BLANK_AUDIO]", "(musik)", dsb.
pub fn clean_text(text: &str) -> Option<String> {
    let t = text.trim();
    let noise = (t.starts_with('[') && t.ends_with(']'))
        || (t.starts_with('(') && t.ends_with(')'))
        || (t.starts_with('*') && t.ends_with('*'));
    let lower = t.to_lowercase();
    let made_up = HALLUCINATIONS.iter().any(|h| lower.contains(h));
    if t.is_empty() || noise || made_up || t.chars().all(|c| !c.is_alphanumeric()) {
        None
    } else {
        Some(t.to_string())
    }
}

/// Konteks audio Whisper sesuai panjang potongan (50 per detik): potongan pendek
/// jauh lebih cepat diproses daripada jendela penuh 30 dtk.
fn audio_ctx(samples: usize) -> usize {
    let ctx = samples * 50 / RATE + 64;
    ctx.div_ceil(64).saturating_mul(64).min(1500)
}

struct Heard {
    text: String,
    language: Option<String>,
}

/// Kirim satu potongan ke Whisper. Segmen yang hampir pasti bukan ucapan
/// (peluang hening tinggi dan keyakinan rendah) dibuang.
fn transcribe(url: &str, piece: &[f32], language: &str, prompt: &str) -> Result<Heard, String> {
    let ctx = audio_ctx(piece.len()).to_string();
    let fields = [
        ("response_format", "verbose_json"),
        ("temperature", "0.0"),
        ("language", language),
        ("audio_ctx", ctx.as_str()),
        ("prompt", prompt),
    ];
    let body = net::post_multipart(
        url,
        &fields,
        "file",
        "potongan.wav",
        &wav(&normalize(piece)),
    )?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let text = match v["segments"].as_array() {
        Some(segs) => segs
            .iter()
            .filter(|s| {
                let lp = s["avg_logprob"].as_f64().unwrap_or(0.0);
                let ns = s["no_speech_prob"].as_f64().unwrap_or(0.0);
                lp > -1.1 && !(ns > 0.6 && lp < -0.6)
            })
            .filter_map(|s| s["text"].as_str())
            .collect::<Vec<_>>()
            .join(""),
        None => v["text"].as_str().unwrap_or_default().to_string(),
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(Heard {
        text,
        language: v["language"].as_str().map(str::to_string),
    })
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(18_765)
}

fn wait_ready(port: u16) -> bool {
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(40) {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return true;
        }
        thread::sleep(Duration::from_millis(300));
    }
    false
}

/// `source`: "both" | "system" | "mic"; `language`: "auto" | "id" | "en" | ...
#[tauri::command]
pub async fn meeting_start(app: AppHandle, source: String, language: String) -> Result<(), String> {
    if !installed(&app) {
        return Err("Mesin catatan meeting belum diunduh".into());
    }
    if app
        .state::<Meeting>()
        .session
        .lock()
        .map(|s| s.is_some())
        .unwrap_or(false)
    {
        return Ok(());
    }
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || start(&handle, &source, &language))
        .await
        .map_err(|e| e.to_string())??;
    publish(&app);
    Ok(())
}

fn start(app: &AppHandle, source: &str, language: &str) -> Result<(), String> {
    let lang: String = language
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(5)
        .collect();
    let lang = if lang.is_empty() {
        "auto".to_string()
    } else {
        lang
    };
    let port = free_port();
    let threads = (std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        / 2)
    .clamp(4, 8);
    let exe = server_exe(app)?;
    let mut server = hidden(
        Command::new(&exe)
            .current_dir(exe.parent().unwrap_or(Path::new(".")))
            .arg("-m")
            .arg(model_path(app)?)
            // Mode cepat: pencarian serakah, tanpa fallback suhu, token non-ucapan
            // ditekan. Konteks audio diatur per potongan (lihat `audio_ctx`).
            .args([
                "-l",
                &lang,
                "-t",
                &threads.to_string(),
                "-bo",
                "1",
                "-nf",
                "-sns",
            ])
            .args(["--host", "127.0.0.1", "--port", &port.to_string()]),
    )
    .spawn()
    .map_err(|e| format!("Gagal menjalankan Whisper: {e}"))?;
    if !wait_ready(port) {
        let _ = server.kill();
        return Err("Whisper tidak siap".into());
    }

    // Sumber suara: masing-masing mengisi antrean 16 kHz mono sendiri.
    let sys_q: Arc<Mutex<VecDeque<f32>>> = Arc::default();
    let mic_q: Arc<Mutex<VecDeque<f32>>> = Arc::default();
    let mut captures = Vec::new();
    if source != "mic" {
        let mut lb = Loopback::prepare()?;
        let q = sys_q.clone();
        let mut dec = Decimator::default();
        lb.run(Box::new(move |pcm| {
            let out = dec.push(pcm);
            if let Ok(mut q) = q.lock() {
                q.extend(out);
            }
        }));
        captures.push(lb);
    }
    if source != "system" {
        match Loopback::prepare_mic() {
            Ok(mut lb) => {
                let q = mic_q.clone();
                let mut dec = Decimator::default();
                lb.run(Box::new(move |pcm| {
                    let out = dec.push(pcm);
                    if let Ok(mut q) = q.lock() {
                        q.extend(out);
                    }
                }));
                captures.push(lb);
            }
            Err(e) if source == "mic" => {
                let _ = server.kill();
                return Err(format!("Mikrofon tidak tersedia: {e}"));
            }
            Err(_) => {}
        }
    }
    let use_sys = source != "mic";
    let use_mic = source != "system" && captures.len() > usize::from(use_sys);

    let meeting = app.state::<Meeting>();
    if let Ok(mut l) = meeting.lines.lock() {
        l.clear();
    }
    if let Ok(mut e) = meeting.error.lock() {
        *e = None;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let lines = meeting.lines.clone();
    let (flag, handle) = (stop.clone(), app.clone());
    let begun = Instant::now();
    let worker = thread::spawn(move || {
        let url = format!("http://127.0.0.1:{port}/inference");
        // "auto": tebak sekali dari kalimat pertama yang cukup panjang, lalu kunci,
        // supaya potongan pendek tidak ditebak sebagai bahasa lain (Melayu, Spanyol…).
        let mut language = lang;
        let mut chunk: Vec<f32> = Vec::new();
        let mut chunk_start = 0u64;
        let mut finishing = false;
        let mut floor = NoiseFloor(0.01);
        let mut voiced = false;
        let mut last_partial = Instant::now();
        let mut partial_len = 0usize;
        let mut shown_partial = false;
        let context = |lines: &Mutex<Vec<Line>>| -> String {
            let l = lines
                .lock()
                .map(|l| {
                    l.iter()
                        .rev()
                        .take(2)
                        .rev()
                        .map(|l| l.text.clone())
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .unwrap_or_default();
            let chars: Vec<char> = l.chars().collect();
            chars[chars.len().saturating_sub(200)..].iter().collect()
        };
        loop {
            thread::sleep(Duration::from_millis(100));
            if flag.load(Ordering::SeqCst) {
                finishing = true;
            }
            // Campur dua sumber sepanjang data yang tersedia di keduanya.
            let mixed: Vec<f32> = {
                let mut s = sys_q.lock().unwrap();
                let mut m = mic_q.lock().unwrap();
                let n = match (use_sys, use_mic) {
                    (true, true) => s.len().min(m.len()),
                    (true, false) => s.len(),
                    _ => m.len(),
                };
                (0..n)
                    .map(|_| {
                        let a = if use_sys {
                            s.pop_front().unwrap_or(0.0)
                        } else {
                            0.0
                        };
                        let b = if use_mic {
                            m.pop_front().unwrap_or(0.0)
                        } else {
                            0.0
                        };
                        (a + b).clamp(-1.0, 1.0)
                    })
                    .collect()
            };
            for w in mixed.chunks(RATE / 10) {
                let level = rms(w);
                floor.feed(level);
                if level >= floor.threshold() {
                    voiced = true;
                }
            }
            if chunk.is_empty() {
                chunk_start = begun.elapsed().as_secs();
            }
            chunk.extend(mixed);
            // Belum ada ucapan: buang sunyi agar potongan berikutnya mulai tepat saat bicara.
            if !voiced && !finishing {
                let keep = RATE / 2;
                if chunk.len() > keep {
                    chunk.drain(..chunk.len() - keep);
                    chunk_start = begun.elapsed().as_secs();
                }
                continue;
            }
            let thr = floor.threshold();
            let tail_quiet = chunk.len() > PAUSE && rms(&chunk[chunk.len() - PAUSE..]) < thr;
            let ready = chunk.len() >= MAX_CHUNK
                || (chunk.len() >= MIN_CHUNK && tail_quiet)
                || (finishing && !chunk.is_empty());
            if ready {
                let piece = std::mem::take(&mut chunk);
                voiced = false;
                partial_len = 0;
                if rms(&piece) >= thr * 0.8 {
                    match transcribe(&url, &piece, &language, &context(&lines)) {
                        Ok(heard) => {
                            if language == "auto" && piece.len() >= RATE * 3 {
                                if let Some(l) = heard.language.filter(|l| !l.is_empty()) {
                                    language = l;
                                }
                            }
                            if let Some(text) = clean_text(&heard.text) {
                                let line = Line {
                                    at: chunk_start,
                                    text,
                                };
                                if let Ok(mut l) = lines.lock() {
                                    l.push(line.clone());
                                }
                                let _ = handle.emit(TEXT_EVENT, line);
                            }
                        }
                        Err(e) => eprintln!("[meeting] whisper: {e}"),
                    }
                }
                if shown_partial {
                    shown_partial = false;
                    let _ = handle.emit(PARTIAL_EVENT, serde_json::Value::Null);
                }
            } else if !finishing
                && chunk.len() >= PARTIAL_MIN
                && chunk.len() >= partial_len + RATE / 2
                && last_partial.elapsed() >= PARTIAL_EVERY
            {
                // Teks sementara dari potongan yang sedang berjalan.
                last_partial = Instant::now();
                partial_len = chunk.len();
                if let Ok(heard) = transcribe(&url, &chunk, &language, &context(&lines)) {
                    if let Some(text) = clean_text(&heard.text) {
                        shown_partial = true;
                        let _ = handle.emit(
                            PARTIAL_EVENT,
                            Line {
                                at: chunk_start,
                                text,
                            },
                        );
                    }
                }
            }
            if finishing && chunk.is_empty() {
                break;
            }
        }
        drop(captures);
    });
    if let Ok(mut slot) = meeting.session.lock() {
        *slot = Some(Session {
            stop,
            server,
            worker: Some(worker),
            started: now_ms(),
        });
    }
    Ok(())
}

/// Hentikan, selesaikan potongan terakhir, lalu simpan transkrip ke Catatan.
/// Mengembalikan id catatan (atau `None` bila tidak ada teks).
#[tauri::command]
pub async fn meeting_stop(app: AppHandle) -> Result<Option<String>, String> {
    let session = app
        .state::<Meeting>()
        .session
        .lock()
        .map_err(|e| e.to_string())?
        .take();
    let Some(mut session) = session else {
        return Ok(None);
    };
    publish(&app);
    let handle = app.clone();
    let id = tauri::async_runtime::spawn_blocking(move || {
        session.stop.store(true, Ordering::SeqCst);
        if let Some(w) = session.worker.take() {
            let _ = w.join();
        }
        let _ = session.server.kill();
        let _ = session.server.wait();
        save_note(&handle, session.started)
    })
    .await
    .map_err(|e| e.to_string())?;
    publish(&app);
    Ok(id)
}

fn clock(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn save_note(app: &AppHandle, started: i64) -> Option<String> {
    let lines = app.state::<Meeting>().lines.lock().ok()?.clone();
    if lines.is_empty() {
        return None;
    }
    let secs = started / 1000 + super::capture::local_offset_secs();
    let (y, m, d) = super::capture::civil_from_days(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    let title = format!(
        "Meeting {d:02}/{m:02}/{y} {:02}.{:02}",
        rem / 3600,
        (rem % 3600) / 60
    );
    let body = lines
        .iter()
        .map(|l| format!("[{}] {}", clock(l.at), l.text))
        .collect::<Vec<_>>()
        .join("\n");
    let id = format!("meeting-{started}");
    let mut notes: Vec<serde_json::Value> = store::read(app, "notes")
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    notes.insert(0, serde_json::json!({ "id": id, "title": title, "body": body, "pinned": false, "updated": now_ms() }));
    store::write(app, "notes", &serde_json::Value::Array(notes)).ok()?;
    Some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_helpers() {
        // Nada 1 kHz lolos, nada 12 kHz (di atas Nyquist 16 kHz) diredam.
        let tone = |hz: f32| -> Vec<u8> {
            let mut pcm = Vec::new();
            for i in 0..4800 {
                let v = ((2.0 * std::f32::consts::PI * hz * i as f32 / 48_000.0).sin() * 16384.0)
                    as i16;
                pcm.extend_from_slice(&v.to_le_bytes());
                pcm.extend_from_slice(&v.to_le_bytes());
            }
            pcm
        };
        let low = downsample(&tone(1000.0));
        let high = downsample(&tone(12_000.0));
        assert_eq!(low.len(), 1600);
        assert!(rms(&low[100..]) > 0.3, "1 kHz: {}", rms(&low[100..]));
        assert!(rms(&high[100..]) < 0.02, "12 kHz: {}", rms(&high[100..]));
        // Paket terpotong tetap menghasilkan jumlah sampel yang sama.
        let mut d = Decimator::default();
        let pcm = tone(1000.0);
        let split = d.push(&pcm[..4 * 1001]).len() + d.push(&pcm[4 * 1001..]).len();
        assert_eq!(split, 1600);
        assert_eq!(&wav(&low)[0..4], b"RIFF");
        assert_eq!(wav(&low[..2]).len(), 44 + 4);
        let quiet = normalize(&[0.05, -0.1]);
        assert!((quiet[1] + 0.7).abs() < 0.01);
        assert_eq!(normalize(&[0.001])[0], 0.008);
        assert_eq!(audio_ctx(RATE * 4), 320);
        assert_eq!(audio_ctx(RATE * 60), 1500);
        assert!(rms(&[0.0; 10]) < SILENCE_RMS);
        assert_eq!(clean_text(" [BLANK_AUDIO] "), None);
        assert_eq!(clean_text("(musik)"), None);
        assert_eq!(clean_text("Terima kasih telah menonton!"), None);
        assert_eq!(
            clean_text(" Selamat pagi semua. ").as_deref(),
            Some("Selamat pagi semua.")
        );
    }
}

/// Tes perangkat: `cargo test --lib meeting::device -- --ignored --nocapture`
/// (butuh mesin & model di folder data aplikasi dan file uji di %TEMP%\winisland-stt.wav).
#[cfg(test)]
mod device {
    #[test]
    #[ignore = "butuh model Whisper"]
    fn transcribes_wav_via_server() {
        let base = std::path::PathBuf::from(std::env::var("APPDATA").unwrap())
            .join("dev.winisland.app")
            .join("whisper");
        let exe = base.join("bin").join("Release").join("whisper-server.exe");
        let port = super::free_port();
        let mut server = super::hidden(
            std::process::Command::new(&exe)
                .current_dir(exe.parent().unwrap())
                .arg("-m")
                .arg(base.join(super::MODEL_FILE))
                .args([
                    "-l",
                    "auto",
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                ]),
        )
        .spawn()
        .unwrap();
        assert!(super::wait_ready(port));
        let wav = std::fs::read(std::env::temp_dir().join("winisland-stt.wav")).unwrap();
        let body = super::net::post_multipart(
            &format!("http://127.0.0.1:{port}/inference"),
            &[("response_format", "json")],
            "file",
            "a.wav",
            &wav,
        );
        let _ = server.kill();
        let _ = server.wait();
        println!("hasil: {body:?}");
        assert!(body.unwrap().to_lowercase().contains("report"));
    }
}

/// Tes ujung-ke-ujung: WAV 48 kHz stereo → saring → transkrip. `cargo test --lib meeting::e2e -- --ignored --nocapture`
/// (butuh en48.wav di %WINISLAND_STT_DIR%).
#[cfg(test)]
mod e2e {
    use super::*;

    #[test]
    #[ignore = "butuh model Whisper"]
    fn loopback_to_text() {
        let dir = std::env::var("WINISLAND_STT_DIR").unwrap();
        let base = std::path::PathBuf::from(std::env::var("APPDATA").unwrap())
            .join("dev.winisland.app")
            .join("whisper");
        let exe = base.join("bin").join("Release").join("whisper-server.exe");
        let port = free_port();
        let mut server = hidden(
            Command::new(&exe)
                .current_dir(exe.parent().unwrap())
                .arg("-m")
                .arg(base.join(MODEL_FILE))
                .args([
                    "-l",
                    "en",
                    "-t",
                    "8",
                    "-bo",
                    "1",
                    "-nf",
                    "-sns",
                    "--host",
                    "127.0.0.1",
                    "--port",
                    &port.to_string(),
                ]),
        )
        .spawn()
        .unwrap();
        assert!(wait_ready(port));
        // WAV 16-bit stereo 48 kHz (format sama dengan loopback), dikirim per paket 10 ms.
        let file = std::fs::read(std::path::Path::new(&dir).join("en48.wav")).unwrap();
        let mut dec = Decimator::default();
        let mut audio = Vec::new();
        for pkt in file[44..].chunks(1920) {
            audio.extend(dec.push(pkt));
        }
        let url = format!("http://127.0.0.1:{port}/inference");
        println!(
            "audio {:.1} dtk, rms {:.4}",
            audio.len() as f32 / RATE as f32,
            rms(&audio)
        );
        for (i, part) in audio.chunks(RATE * 6).enumerate() {
            let t = Instant::now();
            let h = transcribe(&url, part, "en", "").unwrap();
            println!("[{i}] {} ms: {}", t.elapsed().as_millis(), h.text);
        }
        let t = Instant::now();
        let h = transcribe(&url, &audio[..audio.len().min(MAX_CHUNK)], "en", "").unwrap();
        println!("[12 dtk] {} ms: {}", t.elapsed().as_millis(), h.text);
        let _ = server.kill();
        let _ = server.wait();
    }
}
