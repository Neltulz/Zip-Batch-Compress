#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri_plugin_window_state::{Builder, StateFlags};

    let _running_instance = running_instance::RunningInstance::mark()
        .expect("failed to register the running application");

    tauri::Builder::default()
        .manage(compression::CompressionState::default())
        .invoke_handler(tauri::generate_handler![folder_drop::classify_dropped_paths, folder_drop::list_dropped_folder, compression::start_queue, compression::stop_queue, compression::get_queue_run, compression::get_recovery_records, compression::open_recovery, compression::restore_recovery, compression::review_originals, compression::cleanup_originals, compression::invalidate_queue_run])
        .plugin(
            Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .run(tauri::generate_context!())
        .expect("failed to run Zip Batch Compress");
}
mod folder_drop;
mod compression;
mod running_instance;

