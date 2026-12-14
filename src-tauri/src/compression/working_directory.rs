//! Own a temporary drive alias only when CreateProcess cannot accept a long cwd.
use std::{fs::File, path::{Path, PathBuf}, sync::Mutex};
use windows::{core::PCWSTR, Win32::{Foundation::{GetLastError, ERROR_FILE_NOT_FOUND}, Storage::FileSystem::*}};
use super::native;

static ALLOCATION: Mutex<()> = Mutex::new(());
pub struct WorkingDirectory { pub path: PathBuf, mapping: Option<(Vec<u16>, Vec<u16>)>, _guard: File }
impl WorkingDirectory {
    pub fn new(directory: &Path) -> Result<Self, String> {
        let guard = native::open(directory, false, false)?;
        let expected = native::stamp(&guard)?;
        if directory.as_os_str().len() < 240 { return Ok(Self { path: directory.to_owned(), mapping: None, _guard: guard }); }
        let _allocation = ALLOCATION.lock().unwrap_or_else(|e| e.into_inner());
        let drives = unsafe { GetLogicalDrives() };
        if drives == 0 { return Err("Cannot inspect available drive letters for a long path. Originals retained.".into()); }
        for letter in (b'D'..=b'Z').rev() {
            if drives & (1 << (letter - b'A')) != 0 { continue; }
            let device = native::wide(Path::new(&format!("{}:", letter as char)));
            let mut target_buffer = vec![0u16; 32768];
            let count = unsafe { QueryDosDeviceW(PCWSTR(device.as_ptr()), Some(&mut target_buffer)) };
            if count != 0 || unsafe { GetLastError() } != ERROR_FILE_NOT_FOUND { continue; }
            let text = directory.to_str().ok_or("Invalid long-path text.")?.replace('/', "\\");
            let raw = if let Some(rest) = text.strip_prefix("\\\\") { format!("\\??\\UNC\\{rest}") } else { format!("\\??\\{text}") };
            let target = native::wide(Path::new(&raw));
            unsafe { DefineDosDeviceW(DDD_RAW_TARGET_PATH | DDD_NO_BROADCAST_SYSTEM, PCWSTR(device.as_ptr()), PCWSTR(target.as_ptr())) }.map_err(|e| format!("Cannot map long working directory: {e}"))?;
            let mapping = Self { path: PathBuf::from(format!("{}:\\", letter as char)), mapping: Some((device, target)), _guard: guard };
            let actual = native::stamp(&native::inspect(&mapping.path)?)?;
            if !actual.identity(&expected) { return Err("Temporary drive alias did not match its source directory; originals retained.".into()); }
            return Ok(mapping);
        }
        Err("No free drive letter is available for a long working directory. Originals retained.".into())
    }
    pub fn close(&mut self) -> Result<(), String> {
        if let Some((device, target)) = &self.mapping {
            unsafe { DefineDosDeviceW(DDD_RAW_TARGET_PATH | DDD_REMOVE_DEFINITION | DDD_EXACT_MATCH_ON_REMOVE | DDD_NO_BROADCAST_SYSTEM, PCWSTR(device.as_ptr()), PCWSTR(target.as_ptr())) }.map_err(|e| format!("Could not remove this operation's temporary drive alias: {e}"))?;
            self.mapping = None;
        }
        Ok(())
    }
}
impl Drop for WorkingDirectory { fn drop(&mut self) { let _ = self.close(); } }
