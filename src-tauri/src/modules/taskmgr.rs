//! Task manager ringkas: aplikasi yang berjalan (digabung per nama exe) dengan
//! pemakaian CPU dan memori, plus "Akhiri tugas".
//!
//! CPU dihitung dari selisih waktu proses antara dua pembacaan berurutan.
//! Proses sistem penting tidak bisa diakhiri dari sini.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE,
};

/// Proses yang tidak boleh diakhiri (Windows bisa crash atau logout).
const PROTECTED: [&str; 15] = [
    "system",
    "registry",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "dwm.exe",
    "fontdrvhost.exe",
    "memory compression",
    "explorer.exe",
    "winisland.exe",
    "ikhova-notch.exe",
];

#[derive(Default)]
pub struct TaskManager {
    /// pid → (waktu CPU total 100ns, saat dibaca)
    last: Mutex<HashMap<u32, (u64, Instant)>>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskInfo {
    pub exe: String,
    pub name: String,
    pub count: usize,
    pub memory: u64,
    /// Persen dari seluruh CPU (0–100).
    pub cpu: f32,
    pub protected: bool,
    /// Path exe (untuk ikon), bila bisa dibaca.
    pub path: Option<String>,
}

fn ft(t: FILETIME) -> u64 {
    ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64
}

fn snapshot() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return out;
        };
        let mut e = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let len = e
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(e.szExeFile.len());
                out.push((
                    e.th32ProcessID,
                    String::from_utf16_lossy(&e.szExeFile[..len]),
                ));
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

pub fn is_protected(exe: &str) -> bool {
    PROTECTED.contains(&exe.to_lowercase().as_str())
}

#[tauri::command]
pub async fn task_list(state: tauri::State<'_, TaskManager>) -> Result<Vec<TaskInfo>, String> {
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1) as f64;
    let now = Instant::now();
    let mut groups: HashMap<String, TaskInfo> = HashMap::new();
    let mut next = HashMap::new();
    let last = state.last.lock().map(|l| l.clone()).unwrap_or_default();
    for (pid, exe) in snapshot() {
        if pid == 0 {
            continue;
        }
        let (mut memory, mut cpu) = (0u64, 0f64);
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
                let mut pmc = PROCESS_MEMORY_COUNTERS_EX {
                    cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
                    ..Default::default()
                };
                if K32GetProcessMemoryInfo(
                    h,
                    &mut pmc as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
                    pmc.cb,
                )
                .as_bool()
                {
                    memory = pmc.PrivateUsage as u64;
                }
                let (mut c, mut x, mut k, mut u) = Default::default();
                if GetProcessTimes(h, &mut c, &mut x, &mut k, &mut u).is_ok() {
                    let total = ft(k) + ft(u);
                    if let Some((prev, at)) = last.get(&pid) {
                        let wall = now.duration_since(*at).as_secs_f64() * 10_000_000.0;
                        if wall > 0.0 {
                            cpu = (total.saturating_sub(*prev) as f64 / wall / cores * 100.0)
                                .min(100.0);
                        }
                    }
                    next.insert(pid, (total, now));
                }
                let _ = CloseHandle(h);
            }
        }
        let key = exe.to_lowercase();
        let entry = groups.entry(key.clone()).or_insert_with(|| TaskInfo {
            name: super::screentime::app_name(&key),
            protected: is_protected(&key),
            exe: exe.clone(),
            count: 0,
            memory: 0,
            cpu: 0.0,
            path: None,
        });
        if entry.path.is_none() {
            entry.path = super::activity::exe_path(pid);
        }
        entry.count += 1;
        entry.memory += memory;
        entry.cpu += cpu as f32;
    }
    if let Ok(mut l) = state.last.lock() {
        *l = next;
    }
    let mut list: Vec<TaskInfo> = groups.into_values().filter(|t| t.memory > 0).collect();
    list.sort_by_key(|t| std::cmp::Reverse(t.memory));
    Ok(list)
}

/// Akhiri semua proses dengan nama exe ini. Mengembalikan jumlah proses yang diakhiri.
#[tauri::command]
pub fn task_end(exe: String) -> Result<usize, String> {
    if is_protected(&exe) {
        return Err("Proses sistem ini tidak bisa diakhiri".into());
    }
    let target = exe.to_lowercase();
    let mut ended = 0;
    for (pid, name) in snapshot() {
        if name.to_lowercase() != target {
            continue;
        }
        unsafe {
            if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
                if TerminateProcess(h, 1).is_ok() {
                    ended += 1;
                }
                let _ = CloseHandle(h);
            }
        }
    }
    if ended == 0 {
        Err("Tidak bisa mengakhiri (mungkin butuh hak administrator)".into())
    } else {
        Ok(ended)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn system_processes_are_protected() {
        assert!(super::is_protected("CSRSS.EXE"));
        assert!(super::is_protected("explorer.exe"));
        assert!(!super::is_protected("chrome.exe"));
    }
}
