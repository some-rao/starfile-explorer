#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Thin process bootstrap. All application code lives in the library crate
//! (`src/lib.rs`) so it can be tested and reused independently.

fn main() -> eframe::Result<()> {
    starfile::run()
}
