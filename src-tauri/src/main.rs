// Sembunyikan jendela konsol di build rilis.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    ikhova_notch_lib::run();
}
