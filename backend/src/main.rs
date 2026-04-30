// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod command;
mod exporter;
mod xml_parser;
mod yaml_dict;

use slate_lib::DbState;
use std::sync::Mutex;

fn main() {
    tauri::Builder::default()
        // Managed state: open SQLite connection
        .manage(DbState(Mutex::new(None)))
        // Initialize Tauri plugins
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_log::Builder::new().build())
        // Register command handlers
        .invoke_handler(tauri::generate_handler![
            command::get_app_version,
            command::open_workspace,
            command::close_workspace,
            command::import_directory,
            command::get_items,
            command::update_item,
            command::get_raw_xml,
            command::export_translations,
            command::load_yaml_dict,
            command::save_yaml_dict,
            command::resolve_workspace_path,
            command::get_available_langs,
            command::load_lang_to_workspace,
            command::get_file_list,
            command::resolve_xui_en_dir,
        ])
        .setup(|app| {
            slate_lib::init_logging(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
