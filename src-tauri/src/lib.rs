#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    use tauri_plugin_window_state::{Builder, StateFlags};

    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![folder_drop::classify_dropped_paths, folder_drop::list_dropped_folder])
        .plugin(
            Builder::default()
                .with_state_flags(StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED)
                .build(),
        )
        .run(tauri::generate_context!())
        .expect("failed to run the drag-and-drop prototype");
}
mod folder_drop;

