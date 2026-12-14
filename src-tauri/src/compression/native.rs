//! Windows file identity, non-overwriting publication, streams, and Shell recycling.
use std::{fs::{self, File, OpenOptions}, mem::size_of, os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle}, path::{Component, Path, PathBuf}};
use windows::{core::PCWSTR, Win32::{Foundation::{FILETIME, HANDLE, ERROR_HANDLE_EOF}, Storage::FileSystem::*}};

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stamp {
    pub volume: u32,
    pub index: u64,
    pub length: u64,
    pub created: u64,
    pub modified: u64,
    pub directory: bool,
}
impl Stamp {
    pub fn identity(&self, other: &Self) -> bool { self.volume == other.volume && self.index == other.index }
}
fn handle(file: &File) -> HANDLE { HANDLE(file.as_raw_handle()) }
fn error(context: &str, path: &Path, error: impl std::fmt::Display) -> String { format!("{context} {}: {error}", path.display()) }
/// Keep the Windows error intact; add guidance only for documented error codes.
pub(super) fn io_error(error: &std::io::Error) -> String {
    use windows::Win32::Foundation::{ERROR_CLOUD_FILE_NETWORK_UNAVAILABLE, ERROR_CLOUD_FILE_NOT_IN_SYNC, ERROR_CLOUD_FILE_PROVIDER_NOT_RUNNING, ERROR_CLOUD_FILE_REQUEST_TIMEOUT, ERROR_FILE_OFFLINE, ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION};
    let code = error.raw_os_error().map(|code| code as u32);
    let advice = if code.is_some_and(|code| code == ERROR_SHARING_VIOLATION.0 || code == ERROR_LOCK_VIOLATION.0) {
        " Wait for the sync provider or other application to release this file, then retry the batch."
    } else if code == Some(ERROR_CLOUD_FILE_PROVIDER_NOT_RUNNING.0) {
        " Start or reconnect the sync provider, make this file available offline, wait for its download to finish, then retry the batch."
    } else if code.is_some_and(|code| [ERROR_CLOUD_FILE_NETWORK_UNAVAILABLE.0, ERROR_CLOUD_FILE_NOT_IN_SYNC.0, ERROR_CLOUD_FILE_REQUEST_TIMEOUT.0, ERROR_FILE_OFFLINE.0].contains(&code)) {
        " Check the network and sync status. In Dropbox or the file's sync provider, make the file available offline and wait for its download to finish before retrying the batch."
    } else { "" };
    format!("{error}{advice}")
}
pub fn wide(path: &Path) -> Vec<u16> { path.as_os_str().encode_wide().chain(Some(0)).collect() }

pub fn checked_path(text: &str) -> Result<PathBuf, String> {
    let path = Path::new(text);
    let separators = text.replace('/', "\\");
    if !path.is_absolute() || text.chars().any(char::is_control) || separators.starts_with("\\\\.\\") || separators.starts_with("\\\\?\\") || path.components().any(|p| matches!(p, Component::ParentDir | Component::CurDir)) {
        return Err("Use an absolute Windows or UNC path without device or parent-directory segments.".into());
    }
    for c in path.components() {
        if let Component::Normal(name) = c {
            let name = name.to_str().ok_or("The path contains invalid Unicode.")?;
            super::model::subfolder(name)?;
        }
    }
    Ok(path.to_owned())
}
pub fn native_path(path: &Path) -> PathBuf {
    // Extended Windows paths require backslashes even when the input uses valid DOS separators.
    let text = path.to_string_lossy().replace('/', "\\");
    if text.starts_with("\\\\?\\") { PathBuf::from(text) }
    else if let Some(rest) = text.strip_prefix("\\\\") { PathBuf::from(format!("\\\\?\\UNC\\{rest}")) }
    else { PathBuf::from(format!("\\\\?\\{text}")) }
}

pub fn stamp(file: &File) -> Result<Stamp, String> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(handle(file), &mut info) }.map_err(|e| format!("Cannot read file identity: {e}"))?;
    fn ft(t: FILETIME) -> u64 { (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime) }
    Ok(Stamp { volume: info.dwVolumeSerialNumber, index: (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow), length: (u64::from(info.nFileSizeHigh) << 32) | u64::from(info.nFileSizeLow), created: ft(info.ftCreationTime), modified: ft(info.ftLastWriteTime), directory: info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0 })
}

pub fn check_reparse(file: &File) -> Result<(), String> {
    let mut info = FILE_ATTRIBUTE_TAG_INFO::default();
    unsafe { GetFileInformationByHandleEx(handle(file), FileAttributeTagInfo, (&mut info as *mut FILE_ATTRIBUTE_TAG_INFO).cast(), size_of::<FILE_ATTRIBUTE_TAG_INFO>() as u32) }.map_err(|e| format!("Cannot identify reparse point: {e}"))?;
    // Only the documented family of cloud placeholder tags is permitted.
    let cloud = info.ReparseTag & 0xffff0fff == 0x9000001a;
    if info.FileAttributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 && !cloud { return Err(format!("Unsupported link/reparse tag 0x{:08X}; original retained.", info.ReparseTag)); }
    Ok(())
}

pub fn open(path: &Path, cleanup: bool, writable_times: bool) -> Result<File, String> {
    // Moves and publication use this exact handle. Deny competing renames and
    // deletions across their identity checks. Recycling has its separately
    // confirmed Shell handoff and final compatible-reader check.
    open_locked(path, cleanup, writable_times)
}

/// Own the archive rename while excluding other delete/rename handles.
pub fn open_publication(path: &Path) -> Result<File, String> {
    open_locked(path, true, true)
}

/// Brief final Shell callback check: exclude content writers while allowing
/// Shell's already-planned rename handle. Close before the callback returns.
pub fn open_recycle_check(path: &Path) -> Result<File, String> {
    open_locked_sharing(path, false, false, FILE_SHARE_READ.0 | FILE_SHARE_DELETE.0)
}

fn open_locked(path: &Path, cleanup: bool, writable_times: bool) -> Result<File, String> {
    open_locked_sharing(path, cleanup, writable_times, FILE_SHARE_READ.0)
}

fn open_locked_sharing(path: &Path, cleanup: bool, writable_times: bool, sharing: u32) -> Result<File, String> {
    let mut options = OpenOptions::new();
    let directory = fs::symlink_metadata(native_path(path)).map_err(|e| error("Cannot inspect", path, io_error(&e)))?.is_dir();
    let mut access = if directory { FILE_READ_ATTRIBUTES.0 } else { 0x80000000 };
    if cleanup { access |= DELETE.0; }
    if writable_times { access |= FILE_WRITE_ATTRIBUTES.0; }
    options.access_mode(access).share_mode(sharing).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0 | FILE_FLAG_BACKUP_SEMANTICS.0);
    let mut attempts = 0;
    let file = loop {
        match options.open(native_path(path)) {
            Ok(file) => break file,
            Err(e) if matches!(e.raw_os_error(), Some(32 | 33)) && attempts < 4 => { attempts += 1; std::thread::sleep(std::time::Duration::from_millis(400)); }
            Err(e) => return Err(error("Cannot lock after at most 5 attempts", path, io_error(&e))),
        }
    };
    check_reparse(&file)?;
    Ok(file)
}

/// FlushFileBuffers requires GENERIC_WRITE. Keep this guard through cleanup so
/// no content writer or rename can cross the final archive flush.
pub fn open_archive_flush_guard(path: &Path) -> Result<File, String> {
    let file = OpenOptions::new().read(true).write(true)
        .share_mode(FILE_SHARE_READ.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(native_path(path)).map_err(|e| error("Cannot lock archive for flushing; all originals retained:", path, e))?;
    check_reparse(&file)?;
    Ok(file)
}

/// Retain this exact archive path while an existing flush guard excludes writers.
/// Sharing WRITE is required to coexist with that guard; denying DELETE protects
/// this link name even when the flush handle was opened through another alias.
pub fn open_archive_alias_guard(path: &Path, flush: &File) -> Result<File, String> {
    let file = OpenOptions::new().read(true)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(native_path(path)).map_err(|e| error("Cannot retain archive path after flushing; all originals retained:", path, e))?;
    check_reparse(&file)?;
    if stamp(&file)? != stamp(flush)? { return Err("Shared archive path changed while acquiring its flush lock; all originals retained.".into()); }
    Ok(file)
}

pub fn path_stamp(path: &Path) -> Result<Stamp, String> { stamp(&open(path, false, false)?) }
pub fn inspect(path: &Path) -> Result<File, String> {
    let file = OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES.0).share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0 | FILE_FLAG_BACKUP_SEMANTICS.0).open(native_path(path)).map_err(|e| error("Cannot inspect", path, e))?;
    check_reparse(&file)?;
    Ok(file)
}
pub fn check_ancestors(path: &Path) -> Result<(), String> {
    for parent in path.ancestors().skip(1) {
        if parent.as_os_str().is_empty() { continue; }
        let file = open(parent, false, false)?;
        if !stamp(&file)?.directory { return Err(format!("Path parent is not a directory: {}", parent.display())); }
    }
    Ok(())
}

pub fn streams(path: &Path) -> Result<(), String> {
    let text = wide(&native_path(path));
    let mut data = WIN32_FIND_STREAM_DATA::default();
    let found = unsafe { FindFirstStreamW(PCWSTR(text.as_ptr()), FindStreamInfoStandard, (&mut data as *mut WIN32_FIND_STREAM_DATA).cast(), Some(0)) };
    let find = match found {
        Ok(h) => h,
        Err(e) if e.code() == windows::core::HRESULT::from_win32(ERROR_HANDLE_EOF.0) => return Ok(()),
        Err(e) => return Err(error("Cannot enumerate alternate streams on", path, e)),
    };
    struct Search(HANDLE);
    impl Drop for Search { fn drop(&mut self) { let _ = unsafe { FindClose(self.0) }; } }
    let _search = Search(find);
    loop {
        let count = data.cStreamName.iter().position(|c| *c == 0).unwrap_or(data.cStreamName.len());
        let name = String::from_utf16_lossy(&data.cStreamName[..count]);
        if !name.eq_ignore_ascii_case("::$DATA") && !name.eq_ignore_ascii_case(":com.dropbox.attrs:$DATA") {
            return Err(format!("Unarchived alternate data stream {name} on {}; original retained.", path.display()));
        }
        match unsafe { FindNextStreamW(find, (&mut data as *mut WIN32_FIND_STREAM_DATA).cast()) } {
            Ok(()) => {},
            Err(e) if e.code() == windows::core::HRESULT::from_win32(ERROR_HANDLE_EOF.0) => break,
            Err(e) => return Err(error("Cannot finish stream enumeration on", path, e)),
        }
    }
    Ok(())
}

pub fn set_times(file: &File, source: &Stamp) -> Result<Stamp, String> {
    fn ft(value: u64) -> FILETIME { FILETIME { dwLowDateTime: value as u32, dwHighDateTime: (value >> 32) as u32 } }
    let before = stamp(file)?;
    unsafe { SetFileTime(handle(file), Some(&ft(source.created)), None, Some(&ft(source.modified))) }.map_err(|e| format!("Cannot preserve creation/modification timestamps: {e}"))?;
    let after = stamp(file)?;
    if !before.identity(&after) || before.length != after.length || after.created != source.created || after.modified != source.modified { return Err("Archive timestamps or identity did not match.".into()); }
    Ok(after)
}

/// Rename the exact open file, on the same volume, with ReplaceIfExists=false.
pub fn rename_handle(file: &File, destination: &Path) -> Result<(), String> {
    let name = wide(&native_path(destination));
    let bytes = size_of::<FILE_RENAME_INFO>() + name.len() * 2;
    let mut storage = vec![0u64; bytes.div_ceil(8)];
    let info = storage.as_mut_ptr().cast::<FILE_RENAME_INFO>();
    unsafe {
        (*info).Anonymous.ReplaceIfExists = false.into();
        (*info).RootDirectory = HANDLE::default();
        (*info).FileNameLength = ((name.len() - 1) * 2) as u32;
        std::ptr::copy_nonoverlapping(name.as_ptr(), std::ptr::addr_of_mut!((*info).FileName).cast::<u16>(), name.len());
        SetFileInformationByHandle(handle(file), FileRenameInfo, info.cast(), bytes as u32)
    }.map_err(|e| error("Cannot move without overwriting", destination, e))
}

pub fn delete_handle(file: &File) -> Result<(), String> {
    let info = FILE_DISPOSITION_INFO { DeleteFile: true.into() };
    unsafe { SetFileInformationByHandle(handle(file), FileDispositionInfo, (&info as *const FILE_DISPOSITION_INFO).cast(), size_of::<FILE_DISPOSITION_INFO>() as u32) }.map_err(|e| format!("Permanent deletion failed: {e}"))
}

pub fn exists(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(native_path(path)) { Ok(_) => Ok(true), Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false), Err(e) => Err(error("Cannot inspect", path, e)) }
}
pub fn ensure_directory(path: &Path) -> Result<(), String> {
    check_ancestors(path)?;
    match fs::create_dir(native_path(path)) { Ok(()) => {}, Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}, Err(e) => return Err(error("Cannot create folder", path, e)) }
    if !path_stamp(path)?.directory { return Err(format!("Destination is not a folder: {}", path.display())); }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn known_cloud_and_lock_guidance_keeps_raw_windows_error_and_leaves_unknown_errors_unchanged() {
        for code in [32, 33, 362, 377, 388, 426, 4350] {
            let error = std::io::Error::from_raw_os_error(code);
            let message = super::io_error(&error);
            assert!(message.starts_with(&error.to_string()));
            assert!(message.contains("retry"), "{message}");
        }
        let unknown = std::io::Error::from_raw_os_error(5);
        assert_eq!(super::io_error(&unknown), unknown.to_string());
    }
}

