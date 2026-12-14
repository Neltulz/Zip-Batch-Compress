//! Existence marker used by the installer; this does not enforce a single instance.
use windows::{
    core::w,
    Win32::{Foundation::{CloseHandle, HANDLE}, System::Threading::CreateMutexW},
};

pub struct RunningInstance(HANDLE);

impl RunningInstance {
    pub fn mark() -> Result<Self, String> {
        // Every process retains its own handle, including when the name already exists.
        unsafe { CreateMutexW(None, false, w!("Local\\ZipBatchCompress.Running")) }
            .map(Self)
            .map_err(|error| format!("Cannot register the running application with the installer: {error}"))
    }
}

impl Drop for RunningInstance {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
