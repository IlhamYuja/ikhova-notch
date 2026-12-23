//! Status baterai lewat event `Windows.System.Power.PowerManager`: tanpa polling.

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Foundation::EventHandler;
use windows::System::Power::{BatteryStatus, PowerManager, PowerSupplyStatus};

pub const EVENT: &str = "battery-update";

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BatteryState {
    /// false di PC desktop tanpa baterai.
    pub present: bool,
    pub percent: i32,
    /// Charger terpasang.
    pub plugged: bool,
    /// Sedang mengisi (bisa false walau `plugged` saat baterai penuh).
    pub charging: bool,
}

pub fn read() -> BatteryState {
    let status = PowerManager::BatteryStatus().unwrap_or(BatteryStatus::NotPresent);
    BatteryState {
        present: status != BatteryStatus::NotPresent,
        percent: PowerManager::RemainingChargePercent().unwrap_or(0),
        plugged: PowerManager::PowerSupplyStatus()
            .map(|s| s != PowerSupplyStatus::NotPresent)
            .unwrap_or(false),
        charging: status == BatteryStatus::Charging,
    }
}

#[tauri::command]
pub fn battery_state() -> BatteryState {
    read()
}

pub fn start(app: AppHandle) {
    let handler = |app: AppHandle| {
        EventHandler::new(move |_, _| {
            let _ = app.emit(EVENT, read());
            Ok(())
        })
    };
    // Event statis: tetap terpasang selama proses berjalan.
    let _ = PowerManager::PowerSupplyStatusChanged(&handler(app.clone()));
    let _ = PowerManager::BatteryStatusChanged(&handler(app.clone()));
    let _ = PowerManager::RemainingChargePercentChanged(&handler(app));
}
