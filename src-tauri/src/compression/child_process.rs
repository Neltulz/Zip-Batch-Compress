//! Direct Windows process launch with atomic job assignment and scoped pipes.
//! Closing the parent's last job handle also stops 7-Zip after a process crash.
use std::{ffi::OsStr, fs::File, mem::size_of, os::windows::{ffi::OsStrExt, io::{AsRawHandle, FromRawHandle, OwnedHandle}, process::ExitStatusExt}, path::Path, process::ExitStatus};
use windows::{core::{w, PCWSTR, PWSTR}, Win32::{
    Foundation::{HANDLE, HANDLE_FLAGS, HANDLE_FLAG_INHERIT, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Security::SECURITY_ATTRIBUTES,
    Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
    System::{JobObjects::*, Pipes::CreatePipe, Threading::*},
}};

fn raw(handle: &OwnedHandle) -> HANDLE { HANDLE(handle.as_raw_handle()) }
unsafe fn owned(handle: HANDLE) -> OwnedHandle { OwnedHandle::from_raw_handle(handle.0) }
fn wide(value: &OsStr) -> Result<Vec<u16>, String> {
    let mut result: Vec<u16> = value.encode_wide().collect();
    if result.contains(&0) { return Err("A native process path or argument contains a NUL character.".into()); }
    result.push(0); Ok(result)
}

// Always quote each argument using the Windows C runtime's backslash rules.
fn argument(command: &mut Vec<u16>, value: &OsStr) -> Result<(), String> {
    command.push(b'"' as u16);
    let mut slashes = 0;
    for unit in value.encode_wide() {
        if unit == 0 { return Err("A native process argument contains a NUL character.".into()); }
        if unit == b'\\' as u16 { slashes += 1; continue; }
        command.extend(std::iter::repeat_n(b'\\' as u16, slashes * if unit == b'"' as u16 { 2 } else { 1 }));
        if unit == b'"' as u16 { command.push(b'\\' as u16); }
        command.push(unit); slashes = 0;
    }
    command.extend(std::iter::repeat_n(b'\\' as u16, slashes * 2));
    command.push(b'"' as u16); Ok(())
}

struct Attributes { pointer: LPPROC_THREAD_ATTRIBUTE_LIST, _storage: Vec<usize> }
impl Attributes {
    fn new() -> Result<Self, String> {
        let mut length = 0;
        unsafe { let _ = InitializeProcThreadAttributeList(None, 2, None, &mut length); }
        if length == 0 { return Err("Cannot size native process attributes.".into()); }
        let mut storage = vec![0usize; length.div_ceil(size_of::<usize>())];
        let pointer = LPPROC_THREAD_ATTRIBUTE_LIST(storage.as_mut_ptr().cast());
        unsafe { InitializeProcThreadAttributeList(Some(pointer), 2, None, &mut length) }.map_err(|e| e.to_string())?;
        Ok(Self { pointer, _storage: storage })
    }
    fn set(&mut self, key: u32, handles: &[HANDLE]) -> Result<(), String> {
        unsafe { UpdateProcThreadAttribute(self.pointer, 0, key as usize, Some(handles.as_ptr().cast()), std::mem::size_of_val(handles), None, None) }.map_err(|e| e.to_string())
    }
}
impl Drop for Attributes { fn drop(&mut self) { unsafe { DeleteProcThreadAttributeList(self.pointer); } } }

fn pipe(security: &SECURITY_ATTRIBUTES) -> Result<(File, OwnedHandle), String> {
    let mut read = HANDLE::default(); let mut write = HANDLE::default();
    unsafe { CreatePipe(&mut read, &mut write, Some(security), 0) }.map_err(|e| e.to_string())?;
    let read = unsafe { owned(read) }; let write = unsafe { owned(write) };
    unsafe { windows::Win32::Foundation::SetHandleInformation(raw(&read), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)) }.map_err(|e| e.to_string())?;
    Ok((File::from(read), write))
}

pub struct ChildProcess {
    process: OwnedHandle,
    // Never inherited by the child: the parent's death must close the last handle.
    _job: OwnedHandle,
    pub stdout: Option<File>,
    pub stderr: Option<File>,
}
impl ChildProcess {
    pub fn spawn(exe: &Path, directory: &Path, args: &[String]) -> Result<Self, String> {
        let executable = wide(exe.as_os_str())?; let directory = wide(directory.as_os_str())?;
        let mut command = Vec::new(); argument(&mut command, exe.as_os_str())?;
        for arg in args { command.push(b' ' as u16); argument(&mut command, OsStr::new(arg))?; }
        command.push(0);
        if command.len() > 32767 { return Err("7-Zip command line exceeds the Windows process limit.".into()); }
        let job = unsafe { CreateJobObjectW(None, PCWSTR::null()).map(|handle| owned(handle)) }.map_err(|e| e.to_string())?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        unsafe { SetInformationJobObject(raw(&job), JobObjectExtendedLimitInformation, &limits as *const _ as *const _, size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32) }.map_err(|e| e.to_string())?;
        let security = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, bInheritHandle: true.into(), lpSecurityDescriptor: std::ptr::null_mut() };
        let input = unsafe { CreateFileW(w!("NUL"), 0x80000000, FILE_SHARE_READ | FILE_SHARE_WRITE, Some(&security), OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, None).map(|handle| owned(handle)) }.map_err(|e| e.to_string())?;
        let (stdout, out_write) = pipe(&security)?; let (stderr, err_write) = pipe(&security)?;
        let jobs = [raw(&job)]; let inherited = [raw(&input), raw(&out_write), raw(&err_write)];
        let mut attributes = Attributes::new()?;
        attributes.set(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &inherited)?;
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = raw(&input); startup.StartupInfo.hStdOutput = raw(&out_write); startup.StartupInfo.hStdError = raw(&err_write);
        startup.lpAttributeList = attributes.pointer;
        let mut info = PROCESS_INFORMATION::default();
        // Windows assigns the job before running any child code. Failure does not
        // launch an unprotected fallback process, including under restrictive jobs.
        unsafe { CreateProcessW(PCWSTR(executable.as_ptr()), Some(PWSTR(command.as_mut_ptr())), None, None, true, CREATE_NO_WINDOW | EXTENDED_STARTUPINFO_PRESENT, None, PCWSTR(directory.as_ptr()), &startup.StartupInfo, &mut info) }.map_err(|e| e.to_string())?;
        let process = unsafe { owned(info.hProcess) }; let _thread = unsafe { owned(info.hThread) };
        Ok(Self { process, _job: job, stdout: Some(stdout), stderr: Some(stderr) })
    }
    pub fn try_wait(&self) -> Result<Option<ExitStatus>, String> {
        match unsafe { WaitForSingleObject(raw(&self.process), 0) } {
            WAIT_TIMEOUT => Ok(None),
            WAIT_OBJECT_0 => { let mut code = 0; unsafe { GetExitCodeProcess(raw(&self.process), &mut code) }.map_err(|e| e.to_string())?; Ok(Some(ExitStatus::from_raw(code))) },
            _ => Err(format!("Cannot wait for native process: {}", std::io::Error::last_os_error())),
        }
    }
    pub fn kill(&self) -> Result<(), String> { unsafe { TerminateJobObject(raw(&self._job), 1) }.map_err(|e| e.to_string()) }
    fn wait(&self) { unsafe { WaitForSingleObject(raw(&self.process), INFINITE); } }
}
impl Drop for ChildProcess {
    fn drop(&mut self) { if self.try_wait().ok().flatten().is_none() { let _ = self.kill(); } self.wait(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{os::windows::process::CommandExt, process::{Child, Command, Stdio}, sync::atomic::{AtomicU64, Ordering}, thread, time::{Duration, Instant}};
    #[test]
    fn quotes_windows_arguments_and_rejects_nul() {
        for (input, expected) in [("", "\"\""), ("plain", "\"plain\""), ("space path\\", "\"space path\\\\\""), ("a\\\"b", "\"a\\\\\\\"b\"")] {
            let mut command = Vec::new(); argument(&mut command, OsStr::new(input)).unwrap();
            assert_eq!(String::from_utf16(&command).unwrap(), expected);
        }
        assert!(argument(&mut Vec::new(), OsStr::new("bad\0argument")).is_err());
    }

    fn benchmark(directory: &Path) -> ChildProcess {
        ChildProcess::spawn(&Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/7zip/7z.exe"), directory, &["b".into(), "-mmt1".into(), "-md10".into()]).unwrap()
    }
    #[test]
    #[ignore = "helper invoked only by crash_terminates_only_owned_children"]
    fn crash_helper() {
        let Some(directory) = std::env::var_os("ZIPBC_CRASH_FIXTURE") else { return; };
        let directory = Path::new(&directory);
        let child = benchmark(directory);
        let id = unsafe { GetProcessId(raw(&child.process)) };
        std::fs::write(directory.join("child.pid"), id.to_string()).unwrap();
        // Keep all handles live until the parent test terminates this process.
        thread::sleep(Duration::from_secs(60));
        drop(child);
    }
    struct Helper(Child);
    impl Drop for Helper { fn drop(&mut self) { let _ = self.0.kill(); let _ = self.0.wait(); } }
    #[test]
    fn crash_terminates_only_owned_children() {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let directory = std::env::temp_dir().join(format!("zipbc-job-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir(&directory).unwrap();
        let result = std::panic::catch_unwind(|| {
            let unrelated = benchmark(&directory);
            let mut helper = Helper(Command::new(std::env::current_exe().unwrap())
                .args(["--ignored", "--exact", "compression::child_process::tests::crash_helper"])
                .env("ZIPBC_CRASH_FIXTURE", &directory)
                .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
                .creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap());
            let deadline = Instant::now() + Duration::from_secs(15);
            let marker = directory.join("child.pid");
            let id = loop {
                if let Ok(text) = std::fs::read_to_string(&marker) { if let Ok(id) = text.parse::<u32>() { break id; } }
                assert!(Instant::now() < deadline, "crash helper did not start its 7-Zip process");
                assert!(helper.0.try_wait().unwrap().is_none(), "crash helper exited early");
                thread::sleep(Duration::from_millis(25));
            };
            let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, id).map(|handle| owned(handle)) }.unwrap();
            assert_eq!(unsafe { WaitForSingleObject(raw(&handle), 0) }, WAIT_TIMEOUT);
            helper.0.kill().unwrap(); helper.0.wait().unwrap();
            assert_eq!(unsafe { WaitForSingleObject(raw(&handle), 10000) }, WAIT_OBJECT_0, "7-Zip survived the parent's forced termination");
            assert!(unrelated.try_wait().unwrap().is_none(), "another operation's child was stopped");
        });
        assert_eq!(directory.parent(), Some(std::env::temp_dir().as_path()));
        assert!(directory.file_name().unwrap().to_string_lossy().starts_with("zipbc-job-test-"));
        std::fs::remove_dir_all(&directory).unwrap();
        if let Err(panic) = result { std::panic::resume_unwind(panic); }
    }
}
