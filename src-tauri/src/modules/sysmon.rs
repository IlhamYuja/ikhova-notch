//! Monitor sistem mini: CPU, RAM, dan kecepatan jaringan.
//! Dibaca hanya saat tab Sistem terbuka (frontend memanggil tiap 1,5 detik).

use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use windows::Win32::Foundation::FILETIME;
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SysStats {
    /// 0–100
    pub cpu: f64,
    pub ram_used: u64,
    pub ram_total: u64,
    /// byte per detik
    pub down: f64,
    pub up: f64,
}

struct Sample {
    idle: u64,
    total: u64,
    rx: u64,
    tx: u64,
    at: Instant,
}

#[derive(Default)]
pub struct SysMon {
    last: Mutex<Option<Sample>>,
}

fn ft(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}

fn cpu_times() -> (u64, u64) {
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
        return (0, 0);
    }
    // Waktu kernel sudah termasuk idle.
    (ft(idle), ft(kernel) + ft(user))
}

fn net_bytes() -> (u64, u64) {
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) }.is_err() || table.is_null() {
        return (0, 0);
    }
    let (mut rx, mut tx) = (0u64, 0u64);
    unsafe {
        let t = &*table;
        let rows = std::slice::from_raw_parts(t.Table.as_ptr(), t.NumEntries as usize);
        for row in rows {
            // Antarmuka fisik yang aktif saja (bukan loopback/virtual filter).
            if row.OperStatus == IfOperStatusUp
                && row.InterfaceAndOperStatusFlags._bitfield & 1 == 1
            {
                rx += row.InOctets;
                tx += row.OutOctets;
            }
        }
        FreeMibTable(table as *const _);
    }
    (rx, tx)
}

/// Persentase CPU dari dua sampel waktu sistem.
pub fn cpu_percent(prev: (u64, u64), now: (u64, u64)) -> f64 {
    let idle = now.0.saturating_sub(prev.0) as f64;
    let total = now.1.saturating_sub(prev.1) as f64;
    if total <= 0.0 {
        return 0.0;
    }
    ((1.0 - idle / total) * 100.0).clamp(0.0, 100.0)
}

#[tauri::command]
pub fn sysmon_stats(state: tauri::State<'_, SysMon>) -> SysStats {
    let (idle, total) = cpu_times();
    let (rx, tx) = net_bytes();
    let now = Instant::now();

    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    let _ = unsafe { GlobalMemoryStatusEx(&mut mem) };

    let mut last = state.last.lock().unwrap_or_else(|e| e.into_inner());
    let (cpu, down, up) = match last.as_ref() {
        Some(p) => {
            let secs = now.duration_since(p.at).as_secs_f64().max(0.001);
            (
                cpu_percent((p.idle, p.total), (idle, total)),
                rx.saturating_sub(p.rx) as f64 / secs,
                tx.saturating_sub(p.tx) as f64 / secs,
            )
        }
        None => (0.0, 0.0, 0.0),
    };
    *last = Some(Sample {
        idle,
        total,
        rx,
        tx,
        at: now,
    });
    SysStats {
        cpu,
        ram_used: mem.ullTotalPhys - mem.ullAvailPhys,
        ram_total: mem.ullTotalPhys,
        down,
        up,
    }
}

#[cfg(test)]
mod tests {
    use super::cpu_percent;

    #[test]
    fn cpu_percent_from_deltas() {
        assert_eq!(cpu_percent((100, 1000), (150, 1100)), 50.0);
        assert_eq!(cpu_percent((100, 1000), (200, 1100)), 0.0);
        assert_eq!(cpu_percent((100, 1000), (100, 1000)), 0.0);
    }
}

/// Tes perangkat (hanya membaca, tanpa dialog): `cargo test --lib phase4 -- --ignored --nocapture`.
#[cfg(test)]
mod phase4 {
    #[test]
    #[ignore = "butuh perangkat asli + internet"]
    fn reads_phase4_sources() {
        println!("privasi: {:?}", crate::modules::privacy::read());
        println!("jaringan: {:?}", crate::modules::connectivity::network());
        println!(
            "izin notifikasi: {}",
            crate::modules::notifications::notifications_status()
        );
        let a = super::cpu_times();
        std::thread::sleep(std::time::Duration::from_millis(500));
        let b = super::cpu_times();
        println!(
            "cpu: {:.1}%  net bytes: {:?}",
            super::cpu_percent(a, b),
            super::net_bytes()
        );
        let body = crate::modules::net::get_string(
            "https://lrclib.net/api/get?track_name=Bohemian%20Rhapsody&artist_name=Queen",
        )
        .unwrap_or_default();
        let lrc = crate::modules::lyrics::synced(&body);
        println!(
            "lirik: {}",
            lrc.map(|l| format!("{} baris", l.lines().count()))
                .unwrap_or("tidak ada".into())
        );
    }
}
