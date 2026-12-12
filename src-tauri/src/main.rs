// Hide the console window on Windows release builds; harmless elsewhere.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use tomecraft_core::imposition::{self, ImpositionOptions, Plan};

/// Plan the signatures for a book of `pages` pages.
#[tauri::command]
fn plan_signatures(pages: usize, options: ImpositionOptions) -> Plan {
    imposition::plan(pages, options)
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![plan_signatures])
        .run(tauri::generate_context!())
        .expect("error while running Tomecraft");
}
