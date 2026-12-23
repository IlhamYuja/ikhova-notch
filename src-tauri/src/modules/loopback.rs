//! Suara sistem untuk rekam layar: WASAPI loopback pada perangkat output default.
//!
//! Windows mengonversi sendiri ke PCM 16-bit stereo 48 kHz (`AUTOCONVERTPCM`), format
//! yang diharapkan encoder. Saat tidak ada suara, loopback berhenti mengirim paket;
//! celahnya diisi hening agar audio tetap sejajar dengan video.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::{
    eCapture, eRender, EDataFlow, IAudioCaptureClient, IAudioClient, AUDCLNT_BUFFERFLAGS_SILENT,
    AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, WAVEFORMATEX, WAVE_FORMAT_PCM,
};
use windows::Win32::System::Com::CLSCTX_ALL;

pub const SAMPLE_RATE: u32 = 48_000;
pub const CHANNELS: u32 = 2;
pub const BITS: u32 = 16;
const BLOCK: usize = (CHANNELS * BITS / 8) as usize;

pub type Sink = Box<dyn FnMut(&[u8]) + Send>;

pub struct Loopback {
    stop: Arc<AtomicBool>,
    go: Option<mpsc::Sender<Sink>>,
    thread: Option<JoinHandle<()>>,
}

impl Loopback {
    /// Siapkan klien loopback (belum merekam). Gagal bila tidak ada perangkat output.
    pub fn prepare() -> Result<Self, String> {
        Self::prepare_flow(eRender)
    }

    /// Mikrofon default (untuk catatan meeting), format sama: PCM 16-bit stereo 48 kHz.
    pub fn prepare_mic() -> Result<Self, String> {
        Self::prepare_flow(eCapture)
    }

    fn prepare_flow(flow: EDataFlow) -> Result<Self, String> {
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
        let (go_tx, go_rx) = mpsc::channel::<Sink>();
        let flag = stop.clone();
        let thread = thread::spawn(move || {
            super::audio::com_init();
            let opened = open(flow).map_err(|e| e.message());
            let (client, capture) = match opened {
                Ok(pair) => {
                    let _ = ready_tx.send(Ok(()));
                    pair
                }
                Err(e) => {
                    let _ = ready_tx.send(Err(e));
                    return;
                }
            };
            // Tunggu encoder siap; dibatalkan bila Loopback dibuang sebelum `run`.
            let Ok(sink) = go_rx.recv() else { return };
            let _ = pump(&client, &capture, sink, &flag);
            let _ = unsafe { client.Stop() };
        });
        match ready_rx.recv_timeout(Duration::from_secs(3)) {
            Ok(Ok(())) => Ok(Self {
                stop,
                go: Some(go_tx),
                thread: Some(thread),
            }),
            Ok(Err(e)) => Err(e),
            Err(_) => Err("Perangkat audio tidak merespons".into()),
        }
    }

    /// Mulai merekam; `sink` menerima PCM 16-bit stereo 48 kHz.
    pub fn run(&mut self, sink: Sink) {
        if let Some(go) = self.go.take() {
            let _ = go.send(sink);
        }
    }

    pub fn stop(mut self) {
        self.finish();
    }

    fn finish(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.go.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for Loopback {
    fn drop(&mut self) {
        self.finish();
    }
}

fn open(flow: EDataFlow) -> windows_core::Result<(IAudioClient, IAudioCaptureClient)> {
    unsafe {
        let device = super::audio::default_device(flow)?;
        // Loopback hanya untuk perangkat output; mikrofon direkam biasa.
        let loopback = if flow == eRender {
            AUDCLNT_STREAMFLAGS_LOOPBACK
        } else {
            0
        };
        let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: CHANNELS as u16,
            nSamplesPerSec: SAMPLE_RATE,
            nAvgBytesPerSec: SAMPLE_RATE * BLOCK as u32,
            nBlockAlign: BLOCK as u16,
            wBitsPerSample: BITS as u16,
            cbSize: 0,
        };
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            loopback | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            2_000_000, // buffer 200 ms
            0,
            &format,
            None,
        )?;
        let capture: IAudioCaptureClient = client.GetService()?;
        Ok((client, capture))
    }
}

fn pump(
    client: &IAudioClient,
    capture: &IAudioCaptureClient,
    mut sink: Sink,
    stop: &AtomicBool,
) -> windows_core::Result<()> {
    unsafe { client.Start()? };
    let started = Instant::now();
    let mut sent: u64 = 0; // frame yang sudah dikirim
    let mut chunk: Vec<u8> = Vec::with_capacity(SAMPLE_RATE as usize / 10 * BLOCK);
    while !stop.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(10));
        chunk.clear();
        loop {
            let packet = unsafe { capture.GetNextPacketSize()? };
            if packet == 0 {
                break;
            }
            let mut data = std::ptr::null_mut();
            let mut frames = 0u32;
            let mut flags = 0u32;
            unsafe { capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)? };
            let bytes = frames as usize * BLOCK;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                chunk.resize(chunk.len() + bytes, 0);
            } else {
                chunk.extend_from_slice(unsafe { std::slice::from_raw_parts(data, bytes) });
            }
            unsafe { capture.ReleaseBuffer(frames)? };
        }
        sent += (chunk.len() / BLOCK) as u64;
        // Isi celah hening bila tertinggal lebih dari 250 ms dari jam dinding (perangkat
        // Bluetooth mengirim audio bergelombang; ambang kecil memotong-motong ucapan).
        let expected = (started.elapsed().as_secs_f64() * SAMPLE_RATE as f64) as u64;
        let lag = expected.saturating_sub(sent);
        if lag > SAMPLE_RATE as u64 / 4 {
            chunk.resize(chunk.len() + lag as usize * BLOCK, 0);
            sent += lag;
        }
        if !chunk.is_empty() {
            sink(&chunk);
        }
    }
    Ok(())
}

/// Tes perangkat: `cargo test --lib loopback -- --ignored --nocapture`.
#[cfg(test)]
mod device {
    use super::*;
    use std::sync::Mutex;

    #[test]
    #[ignore = "butuh perangkat audio"]
    fn captures_one_second() {
        let total = Arc::new(Mutex::new(0usize));
        let t = total.clone();
        let mut lb = Loopback::prepare().expect("loopback");
        lb.run(Box::new(move |b| *t.lock().unwrap() += b.len()));
        thread::sleep(Duration::from_millis(1000));
        lb.stop();
        let bytes = *total.lock().unwrap();
        println!("loopback: {bytes} byte dalam 1 detik (target ±192000)");
        assert!(bytes > 150_000, "audio terlalu sedikit: {bytes}");
    }
}
