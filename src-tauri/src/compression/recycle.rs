//! Recycle-only Windows Shell handoff of a captured staging pathname. The
//! original pathname is never passed to Shell in the production workflow.
use std::{fs::File, io::{Seek, SeekFrom}, path::PathBuf, sync::{Arc, Mutex, atomic::AtomicBool}};
use windows::{core::{Error, HRESULT, PCWSTR, Ref}, Win32::{Foundation::E_ABORT, System::{Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED}, SystemServices::{SFGAO_FOLDER, SFGAO_STREAM}}, UI::Shell::{FileOperation, IFileOperation, IFileOperationProgressSink, IFileOperationProgressSink_Impl, IShellItem, SHCreateItemFromParsingName, SIGDN_FILESYSPATH, FOFX_EARLYFAILURE, FOFX_RECYCLEONDELETE, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_NO_CONNECTED_ELEMENTS, FOF_SILENT, TSF_DELETE_RECYCLE_IF_POSSIBLE}}};
use super::{native, plan::{self, Entry}, process, recovery::{self, Capture}};

struct Apartment;
impl Apartment {
    fn new() -> Result<Self, String> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok().map_err(|e| format!("Cannot initialize Recycle Bin worker: {e}"))?;
        Ok(Self)
    }
}
impl Drop for Apartment { fn drop(&mut self) { unsafe { CoUninitialize() }; } }

fn item_name(item: &IShellItem, kind: windows::Win32::UI::Shell::SIGDN) -> Result<String, String> {
    let value = unsafe { item.GetDisplayName(kind) }.map_err(|e| format!("Cannot identify Shell item: {e}"))?;
    let text = unsafe { value.to_string() };
    unsafe { CoTaskMemFree(Some(value.0.cast())) };
    text.map_err(|e| format!("Shell item path is invalid: {e}"))
}
fn item_path(item: &IShellItem) -> Result<PathBuf, String> { Ok(PathBuf::from(item_name(item, SIGDN_FILESYSPATH)?)) }

pub struct Receipt {
    pub original: PathBuf,
    pub shell_item: String,
    pub recycled_path: PathBuf,
    pub stamp: native::Stamp,
    pub recovery_id: Option<String>,
}

struct State {
    entry: Entry,
    guard: Option<File>,
    handed_off: bool,
    recycled: bool,
    issue: Option<String>,
    transient_error: bool,
    receipt: Option<Receipt>,
    capture: Option<Capture>,
}
impl State {
    fn recheck(&mut self) -> Result<(), String> {
        let guard = self.guard.as_mut().ok_or("Original lock is unavailable; refusing a repeated Shell action.")?;
        let expected = &self.entry.stamp;
        if native::stamp(guard)? != *expected || native::stamp(&native::inspect(&self.entry.path)?)? != *expected { return Err("Original identity, size, or timestamps changed before the Shell handoff.".into()); }
        guard.seek(SeekFrom::Start(0)).map_err(|e| format!("Cannot rewind original for the final SHA-256 check: {e}"))?;
        let digest = process::hash(guard, expected.length, &AtomicBool::new(false), &|_| {})?;
        if Some(digest) != self.entry.hash { return Err("Original SHA-256 changed before the Shell handoff.".into()); }
        native::streams(&self.entry.path)?;
        if native::stamp(guard)? != *expected || native::stamp(&native::inspect(&self.entry.path)?)? != *expected { return Err("Original changed during the final Recycle Bin checks.".into()); }
        Ok(())
    }
}

#[windows::core::implement(IFileOperationProgressSink)]
struct Sink { state: Arc<Mutex<State>> }
fn aborted() -> windows::core::Result<()> { Err(Error::from_hresult(E_ABORT)) }

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn StartOperations(&self) -> windows::core::Result<()> { Ok(()) }
    fn FinishOperations(&self, _: HRESULT) -> windows::core::Result<()> { Ok(()) }
    fn PreDeleteItem(&self, flags: u32, item: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let result = (|| {
            if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 { return Err("Windows Shell cannot recycle this item; a permanent deletion was refused.".into()); }
            let item = item.as_ref().ok_or("Shell omitted the original item.")?;
            let attributes = unsafe { item.GetAttributes(SFGAO_FOLDER | SFGAO_STREAM) }.map_err(|e| format!("Cannot confirm Shell source type: {e}"))?;
            // ZIP files can be both FOLDER and STREAM in the Shell namespace.
            // The native identity/type check below still rejects a directory.
            if attributes.0 & (SFGAO_FOLDER.0 | SFGAO_STREAM.0) == SFGAO_FOLDER.0 { return Err("Shell requested a folder; recycling unverified children was refused.".into()); }
            let actual = item_path(item)?;
            if plan::key(&actual) != plan::key(&state.entry.path) { return Err("Shell requested an unexpected source; action refused.".into()); }
            if state.handed_off { return Err("A repeated Shell action was refused.".into()); }
            state.guard = Some(native::open_recycle_check(&state.entry.path)?);
            state.recheck()?;
            // Shell requires this reader to close. The owned staging namespace
            // is guarded, and durable intent was recorded before planning began.
            state.guard.take();
            state.handed_off = true;
            Ok(())
        })();
        match result { Ok(()) => Ok(()), Err(issue) => { state.issue = Some(issue); aborted() } }
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<'_, IShellItem>, result: HRESULT, recycled: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.transient_error = sharing_error(result);
        let checked = (|| {
            result.ok().map_err(|e| format!("Windows Shell recycle failed: {e}"))?;
            if !state.handed_off { return Err("Shell returned a recycle receipt without an authorized handoff; review the original manually.".into()); }
            let recycled = recycled.as_ref().ok_or("Shell did not return a Recycle Bin item; the original's location is uncertain.")?;
            let path = item_path(recycled)?;
            let actual = native::stamp(&native::inspect(&path)?)?;
            if actual != state.entry.stamp { return Err("Recycled item identity or metadata differs from the verified original; review the original path and Recycle Bin manually.".into()); }
            let shell_item = item_name(recycled, windows::Win32::UI::Shell::SIGDN_DESKTOPABSOLUTEPARSING)?;
            let recovery_id = state.capture.as_ref().map(|capture| capture.id.clone());
            if let Some(capture) = state.capture.as_mut() {
                // Persist the exact callback receipt immediately. If this fails,
                // report an uncertain outcome and never replay the Shell action.
                capture.recycled(recovery::ShellReceipt { shell_item: shell_item.clone(), recycled_path: path.clone(), stamp: actual.clone() })?;
            }
            state.recycled = true;
            state.receipt = Some(Receipt { original: state.entry.path.clone(), shell_item, recycled_path: path, stamp: actual, recovery_id });
            Ok(())
        })();
        match checked { Ok(()) => Ok(()), Err(issue) => { state.issue = Some(issue); aborted() } }
    }
    fn PreRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { aborted() }
    fn PostRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> { aborted() }
    fn PreMoveItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { aborted() }
    fn PostMoveItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> { aborted() }
    fn PreCopyItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { aborted() }
    fn PostCopyItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> { aborted() }
    fn PreNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> { aborted() }
    fn PostNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> { aborted() }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows::core::Result<()> { Ok(()) }
    fn ResetTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn PauseTimer(&self) -> windows::core::Result<()> { Ok(()) }
    fn ResumeTimer(&self) -> windows::core::Result<()> { Ok(()) }
}

fn sharing_error(result: HRESULT) -> bool {
    result == HRESULT::from_win32(32) || result == HRESULT::from_win32(33)
        || result == windows::Win32::UI::Shell::COPYENGINE_E_SHARING_VIOLATION_SRC
        || result == windows::Win32::UI::Shell::COPYENGINE_E_SHARING_VIOLATION_DEST
}
fn retry_allowed(state: &State, result: &windows::core::Result<bool>, attempt: usize) -> bool {
    attempt < 2 && !state.handed_off && !state.recycled && state.guard.is_some()
        && (state.transient_error || result.as_ref().err().is_some_and(|error| sharing_error(error.code())))
}

fn attempt(source_path: &std::path::Path, sink: &IFileOperationProgressSink) -> windows::core::Result<bool> {
    let operation: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER) }?;
    let flags = FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE | FOF_NOERRORUI | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NO_CONNECTED_ELEMENTS;
    unsafe { operation.SetOperationFlags(flags) }?;
    let source_text = native::wide(source_path);
    let source: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(source_text.as_ptr()), None) }?;
    unsafe { operation.DeleteItem(&source, sink) }?;
    let result = unsafe { operation.PerformOperations() };
    let aborted = unsafe { operation.GetAnyOperationsAborted() };
    result?;
    Ok(aborted?.as_bool())
}

fn shell_recycle(entry: Entry, guard: File, capture: Option<Capture>) -> Result<Receipt, String> {
    let _apartment = Apartment::new()?;
    let state = Arc::new(Mutex::new(State { entry, guard: Some(guard), handed_off: false, recycled: false, issue: None, transient_error: false, receipt: None, capture }));
    let source_path = state.lock().unwrap_or_else(|e| e.into_inner()).entry.path.clone();
    let sink: IFileOperationProgressSink = Sink { state: state.clone() }.into();
    for index in 0..3 {
        {
            let mut current = state.lock().unwrap_or_else(|e| e.into_inner());
            current.recheck()?;
            current.issue = None; current.transient_error = false;
            // Shell computes its destination before PreDeleteItem; retaining
            // the restrictive cleanup handle through that planning phase can
            // itself cause a destination sharing violation. Reacquire a brief
            // compatible reader and repeat every check in PreDeleteItem.
            if let Some(capture) = current.capture.as_mut() { capture.begin_handoff()?; }
            current.guard.take();
        }
        let result = attempt(&source_path, &sink);
        let mut current = state.lock().unwrap_or_else(|e| e.into_inner());
        // Positive success codes are valid. Only the actual PostDeleteItem receipt
        // and identity check establish success; source disappearance is insufficient.
        if current.recycled { return current.receipt.take().ok_or_else(|| "Shell receipt is unavailable; inspect the Recycle Bin manually.".into()); }
        if !current.handed_off && current.guard.is_none() && (current.transient_error || result.as_ref().err().is_some_and(|error| sharing_error(error.code()))) {
            current.guard = Some(native::open(&source_path, true, false)?);
            current.recheck()?;
        }
        if retry_allowed(&current, &result, index) {
            // A fresh restrictive guard was reacquired after the failed plan.
            // Recheck after this bounded delay and again in PreDelete.
            drop(current);
            std::thread::sleep(std::time::Duration::from_millis(400));
            continue;
        }
        let issue = current.issue.clone().unwrap_or_else(|| match result {
            Err(e) => format!("Windows Shell recycle failed: {e}"),
            Ok(true) => "Windows Shell cancelled or skipped this original.".into(),
            Ok(false) => "Windows Shell returned no confirmed Recycle Bin outcome.".into(),
        });
        if let Some(capture) = current.capture.as_mut() {
            let recovery = format!("{issue} Recovery {} remains at {}. Automatic Shell retry is disabled.", capture.id, capture.recovery_directory.display());
            if let Err(journal_issue) = capture.failed(&recovery) { return Err(format!("{recovery} {journal_issue}")); }
            return Err(recovery);
        }
        return if current.handed_off { Err(format!("{issue} Shell handoff began; inspect this original path and the Recycle Bin manually. Automatic retry is disabled.")) }
        else { Err(format!("{issue} No recycle was authorized for this original.")) };
    }
    Err("Recycle Bin retry limit reached; original retained.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    struct Fixture { root: PathBuf, source: PathBuf }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("zipbc-native-test-{}", super::super::execute::token()));
            std::fs::create_dir(&root).unwrap();
            let source = root.join("recycle-gate.txt"); std::fs::write(&source, b"verified payload").unwrap();
            Self { root, source }
        }
        fn state(&self) -> State {
            let guard = native::open(&self.source, true, false).unwrap();
            State { entry: Entry { path: self.source.clone(), name: "recycle-gate.txt".into(), stamp: native::stamp(&guard).unwrap(), hash: Some(Sha256::digest(b"verified payload").into()) }, guard: Some(guard), handed_off: false, recycled: false, issue: None, transient_error: false, receipt: None, capture: None }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert_eq!(self.root.parent(), Some(std::env::temp_dir().as_path()));
            assert!(self.root.file_name().unwrap().to_string_lossy().starts_with("zipbc-native-test-"));
            let _ = std::fs::remove_dir_all(native::native_path(&self.root));
        }
    }
    #[test]
    fn transient_retry_is_bounded_and_forbidden_after_handoff() {
        let fixture = Fixture::new(); let mut state = fixture.state();
        let sharing = Err(Error::from_hresult(HRESULT::from_win32(32)));
        assert!(retry_allowed(&state, &sharing, 0)); assert!(retry_allowed(&state, &sharing, 1)); assert!(!retry_allowed(&state, &sharing, 2));
        assert!(!retry_allowed(&state, &Err(Error::from_hresult(E_ABORT)), 0));
        assert!(!retry_allowed(&state, &Ok(true), 0));
        state.handed_off = true; assert!(!retry_allowed(&state, &sharing, 0));
        state.handed_off = false; state.guard.take(); assert!(!retry_allowed(&state, &sharing, 0));
    }
    #[test]
    fn shell_permanent_delete_plan_is_vetoed_without_releasing_guard() {
        let fixture = Fixture::new(); let state = Arc::new(Mutex::new(fixture.state()));
        let sink: IFileOperationProgressSink = Sink { state: state.clone() }.into();
        assert!(unsafe { sink.PreDeleteItem(0, None) }.is_err());
        let current = state.lock().unwrap();
        assert!(current.guard.is_some()); assert!(!current.handed_off);
        assert!(current.issue.as_ref().unwrap().contains("permanent deletion was refused"));
    }
    #[test]
    fn shell_folder_plan_is_vetoed_before_handoff() {
        let fixture = Fixture::new(); let mut initial = fixture.state();
        initial.guard.take();
        std::fs::rename(&fixture.source, fixture.root.join("verified-original.txt")).unwrap();
        std::fs::create_dir(&fixture.source).unwrap();
        let unarchived = fixture.source.join("unarchived.txt"); std::fs::write(&unarchived, b"retain this new child").unwrap();
        let _apartment = Apartment::new().unwrap();
        let text = native::wide(&fixture.source);
        let source: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(text.as_ptr()), None) }.unwrap();
        let state = Arc::new(Mutex::new(initial));
        let sink: IFileOperationProgressSink = Sink { state: state.clone() }.into();
        // Invoke only our veto callback, never a Shell delete operation.
        assert!(unsafe { sink.PreDeleteItem(TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32, &source) }.is_err());
        let current = state.lock().unwrap();
        assert!(!current.handed_off); assert!(!current.recycled);
        assert!(current.issue.as_ref().unwrap().contains("Shell requested a folder"));
        assert_eq!(std::fs::read(unarchived).unwrap(), b"retain this new child");
    }
    #[test]
    fn repeated_hash_rewinds_and_retry_recheck_rejects_new_stream() {
        use std::{io::Write, os::windows::fs::OpenOptionsExt};
        let fixture = Fixture::new(); let mut state = fixture.state();
        state.recheck().unwrap(); state.recheck().unwrap();
        let stream = PathBuf::from(format!("{}:not-archived", fixture.source.display()));
        let mut writer = std::fs::OpenOptions::new().create(true).write(true).share_mode(7).open(native::native_path(&stream)).unwrap();
        writer.write_all(b"keep this data").unwrap(); drop(writer);
        state.guard.take();
        let times = native::open(&fixture.source, true, true).unwrap();
        native::set_times(&times, &state.entry.stamp).unwrap(); drop(times);
        state.guard = Some(native::open(&fixture.source, true, false).unwrap());
        assert!(state.recheck().unwrap_err().contains("Unarchived alternate data stream"));
        assert!(!state.handed_off);
    }
    #[test]
    fn replaced_identity_and_same_times_altered_content_fail_recheck() {
        use std::os::windows::fs::OpenOptionsExt;
        let fixture = Fixture::new(); let mut state = fixture.state();
        state.guard.take();
        let times = { let file = std::fs::File::open(&fixture.source).unwrap(); let metadata = file.metadata().unwrap(); std::fs::FileTimes::new().set_modified(metadata.modified().unwrap()) };
        std::fs::write(&fixture.source, b"modified payload").unwrap();
        let writer = std::fs::OpenOptions::new().write(true).open(&fixture.source).unwrap(); writer.set_times(times).unwrap(); drop(writer);
        state.guard = Some(native::open(&fixture.source, true, false).unwrap());
        assert!(state.recheck().unwrap_err().contains("SHA-256 changed"));
        state.guard.take();
        std::fs::rename(&fixture.source, fixture.root.join("previous.txt")).unwrap();
        std::fs::write(&fixture.source, b"verified payload").unwrap();
        state.guard = Some(std::fs::OpenOptions::new().read(true).share_mode(1).open(&fixture.source).unwrap());
        assert!(state.recheck().unwrap_err().contains("identity"));
    }

    #[test]
    fn file_replaced_by_nonempty_folder_is_rejected_before_handoff() {
        let fixture = Fixture::new(); let mut state = fixture.state();
        state.guard.take();
        let original = fixture.root.join("verified-original.txt");
        std::fs::rename(&fixture.source, &original).unwrap();
        std::fs::create_dir(&fixture.source).unwrap();
        let unarchived = fixture.source.join("unarchived.txt");
        std::fs::write(&unarchived, b"must never be recycled with a replacement folder").unwrap();
        state.guard = Some(native::open_recycle_check(&fixture.source).unwrap());
        assert!(state.recheck().unwrap_err().contains("identity"));
        assert!(!state.handed_off); assert!(!state.recycled);
        assert_eq!(std::fs::read(original).unwrap(), b"verified payload");
        assert_eq!(std::fs::read(unarchived).unwrap(), b"must never be recycled with a replacement folder");
    }
}

pub fn captured(mut capture: Capture) -> Result<Receipt, String> {
    // IFileOperation requires a dedicated STA. Keep captured namespace guards
    // and its durable journal alive until all COM objects have been released.
    let entry = capture.entry.clone();
    let guard = capture.guard.take().ok_or("Captured source lock is unavailable; no Shell operation was attempted.")?;
    std::thread::Builder::new().name("zipbc-recycle".into()).spawn(move || shell_recycle(entry, guard, Some(capture)))
        .map_err(|e| format!("Cannot start Recycle Bin worker; captured file remains in recovery: {e}"))?.join()
        .map_err(|_| "Recycle Bin worker stopped unexpectedly. Durable recovery evidence was retained; automatic Shell retry is disabled.".to_owned())?
}

#[cfg(test)]
pub fn restore_owned_fixture(receipt: Receipt, fixture: &std::path::Path) -> Result<(), String> {
    use windows::Win32::UI::Shell::FOF_RENAMEONCOLLISION;
    use std::io::Write;
    if fixture.parent() != Some(std::env::temp_dir().as_path()) || !fixture.file_name().is_some_and(|name| name.to_string_lossy().starts_with("zipbc-native-test-"))
        || !plan::nested(&receipt.original, fixture) {
        return Err("Restore is restricted to an exact receipt from this suite's own temporary fixture.".into());
    }
    if native::exists(&receipt.original)? { return Err("Owned fixture restore destination already exists.".into()); }
    if native::stamp(&native::inspect(&receipt.recycled_path)?)? != receipt.stamp { return Err("Owned Recycle Bin receipt identity changed.".into()); }
    // Persist exact owned receipts before a test restore. A failed assertion or
    // worker must not lose the only address for its own disposable Bin entry.
    let journal = std::env::temp_dir().join(format!("zipbc-recycle-receipt-{}.tsv", super::execute::token()));
    let mut journal_file = std::fs::OpenOptions::new().write(true).create_new(true).open(&journal).map_err(|e| e.to_string())?;
    writeln!(journal_file, "original\trecycled\tshell_item\n{}\t{}\t{}", receipt.original.display(), receipt.recycled_path.display(), receipt.shell_item).map_err(|e| e.to_string())?;
    journal_file.sync_all().map_err(|e| e.to_string())?;
    eprintln!("Owned disposable recycle receipt: {}", journal.display());
    let expected = receipt.stamp.clone(); let original = receipt.original.clone();
    std::thread::spawn(move || -> Result<(), String> {
        let _apartment = Apartment::new()?;
        let operation: IFileOperation = unsafe { CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER) }.map_err(|e| e.to_string())?;
        unsafe { operation.SetOperationFlags(FOFX_EARLYFAILURE | FOF_NOERRORUI | FOF_NOCONFIRMATION | FOF_SILENT | FOF_RENAMEONCOLLISION | FOF_NO_CONNECTED_ELEMENTS) }.map_err(|e| e.to_string())?;
        let source_text: Vec<u16> = receipt.shell_item.encode_utf16().chain(Some(0)).collect();
        let source: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(source_text.as_ptr()), None) }.map_err(|e| e.to_string())?;
        let parent_text = native::wide(receipt.original.parent().ok_or("Owned restore parent missing.")?);
        let parent: IShellItem = unsafe { SHCreateItemFromParsingName(PCWSTR(parent_text.as_ptr()), None) }.map_err(|e| e.to_string())?;
        let name = native::wide(std::path::Path::new(receipt.original.file_name().ok_or("Owned restore name missing.")?));
        unsafe { operation.MoveItem(&source, &parent, PCWSTR(name.as_ptr()), None) }.map_err(|e| e.to_string())?;
        unsafe { operation.PerformOperations() }.map_err(|e| e.to_string())?;
        if unsafe { operation.GetAnyOperationsAborted() }.map_err(|e| e.to_string())?.as_bool() { return Err("Owned fixture restore was cancelled.".into()); }
        Ok(())
    }).join().map_err(|_| "Owned fixture restore worker stopped.".to_owned())??;
    if native::stamp(&native::inspect(&original)?)? != expected { return Err("Owned fixture did not restore to its exact original path and identity.".into()); }
    drop(journal_file);
    std::fs::remove_file(&journal).map_err(|e| format!("Owned fixture restored, but its receipt journal remains at {}: {e}", journal.display()))?;
    Ok(())
}
