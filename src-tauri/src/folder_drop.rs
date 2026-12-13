use std::fs;
use std::path::{Component, Path, PathBuf};

const MAX_ENTRIES: usize = 100_000;

fn metadata(path: &Path) -> Result<fs::Metadata, String> {
    fs::symlink_metadata(path).map_err(|error| format!("Cannot read {}: {error}", path.display()))
}

fn is_directory_link(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() { return true; }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.is_dir() && metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    { false }
}

fn checked_absolute(path: &str) -> Result<&Path, String> {
    let path = Path::new(path);
    if !path.is_absolute() || path.components().any(|part| matches!(part, Component::ParentDir)) {
        return Err("Dropped paths must be absolute and cannot contain parent-directory segments.".into());
    }
    Ok(path)
}

#[tauri::command]
pub async fn classify_dropped_paths(paths: Vec<String>) -> Result<Vec<(String, bool)>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if paths.len() > MAX_ENTRIES { return Err("Too many dropped items.".into()); }
        paths.into_iter().map(|item| {
            let path = checked_absolute(&item)?;
            let info = metadata(path)?;
            if is_directory_link(&info) { return Err(format!("Links and folder shortcuts cannot be scanned: {}", path.display())); }
            Ok((item, info.is_dir()))
        }).collect()
    }).await.map_err(|error| format!("Could not inspect dropped items: {error}"))?
}

#[tauri::command]
pub async fn list_dropped_folder(path: String, recursive: bool) -> Result<(Vec<String>, usize), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = checked_absolute(&path)?;
        let info = metadata(root)?;
        if !info.is_dir() || is_directory_link(&info) { return Err("The selected folder is unavailable or is a link.".into()); }
        let mut pending = vec![PathBuf::from(root)];
        let mut results = Vec::new();
        let mut skipped_links = 0;
        let mut visited = 0;
        while let Some(directory) = pending.pop() {
            let info = metadata(&directory)?;
            if !info.is_dir() || is_directory_link(&info) { return Err(format!("Folder changed while scanning: {}", directory.display())); }
            let mut entries = Vec::new();
            for entry in fs::read_dir(&directory).map_err(|error| format!("Cannot read {}: {error}", directory.display()))? {
                visited += 1;
                if visited > MAX_ENTRIES { return Err("Folder contains too many items to add at once.".into()); }
                entries.push(entry.map_err(|error| format!("Cannot read folder entry: {error}"))?.path());
            }
            entries.sort();
            for entry in entries {
                let info = metadata(&entry)?;
                if is_directory_link(&info) { skipped_links += 1; continue; }
                if recursive && info.is_dir() { pending.push(entry); continue; }
                if info.is_file() || (!recursive && info.is_dir()) {
                    results.push(entry.to_str().ok_or("A path cannot be represented as text.")?.to_owned());
                }
            }
        }
        Ok((results, skipped_links))
    }).await.map_err(|error| format!("Could not scan folder: {error}"))?
}
