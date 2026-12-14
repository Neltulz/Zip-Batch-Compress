use sha2::{Digest, Sha256};
use std::{io::Read, path::Path, sync::{Arc, atomic::{AtomicBool, Ordering}}, thread, time::Duration};

pub type Progress = Arc<dyn Fn(u8) + Send + Sync>;
pub fn cancelled(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Acquire) { Err("Cancelled; originals retained.".into()) } else { Ok(()) }
}
pub fn hash(reader: &mut impl Read, length: u64, cancel: &AtomicBool, progress: &dyn Fn(u8)) -> Result<[u8;32], String> {
    let mut digest = Sha256::new(); let mut buffer = vec![0u8; 1024 * 1024]; let mut read = 0u64;
    loop {
        cancelled(cancel)?;
        let n = reader.read(&mut buffer).map_err(|e| format!("Cannot read content for SHA-256: {}", super::native::io_error(&e)))?;
        if n == 0 { break; }
        read = read.checked_add(n as u64).ok_or("Content is too large.")?;
        if read > length { return Err("Unexpected extracted/source byte count; original retained.".into()); }
        digest.update(&buffer[..n]);
        if length > 0 { progress(((read as f64 / length as f64 * 100.0) as u8).min(99)); }
    }
    if read != length { return Err(format!("Unexpected byte count: expected {length}, received {read}; original retained.")); }
    progress(100);
    Ok(digest.finalize().into())
}
pub enum Output { Text(String), Hash([u8;32]) }

pub fn run(exe: &Path, directory: &Path, args: &[String], extracted_length: Option<u64>, cancel: &AtomicBool, progress: Progress) -> Result<Output, String> {
    cancelled(cancel)?;
    let mut working = super::working_directory::WorkingDirectory::new(directory)?;
    let mut child = super::child_process::ChildProcess::spawn(exe, &working.path, args).map_err(|e| format!("Cannot start protected bundled 7-Zip: {e}"))?;
    let mut stdout = child.stdout.take().ok_or("7-Zip output pipe is unavailable.")?;
    let mut stderr = child.stderr.take().ok_or("7-Zip error pipe is unavailable.")?;
    let reader_failed = AtomicBool::new(false);
    let result = thread::scope(|scope| {
        let reader_failed_ref = &reader_failed;
        let out_progress = progress.clone();
        let output = scope.spawn(move || {
            let result = if let Some(length) = extracted_length { hash(&mut stdout, length, cancel, out_progress.as_ref()).map(Output::Hash) }
            else {
                let mut bytes = Vec::new();
                (&mut stdout).take(128 * 1024 * 1024 + 1).read_to_end(&mut bytes).map_err(|e| format!("Cannot read 7-Zip output: {e}")).and_then(|_| {
                    if bytes.len() > 128 * 1024 * 1024 { Err("7-Zip listing exceeds the safety limit.".into()) }
                    else { String::from_utf8(bytes).map(Output::Text).map_err(|_| "7-Zip returned invalid UTF-8 entry names.".into()) }
                })
            };
            if result.is_err() { reader_failed_ref.store(true, Ordering::Release); }
            result
        });
        let errors = scope.spawn(move || {
            let mut bytes = Vec::new(); let mut buf = [0u8; 4096]; let mut tail = String::new();
            loop {
                let n = stderr.read(&mut buf).map_err(|e| format!("Cannot read 7-Zip errors: {e}"))?;
                if n == 0 { break; }
                bytes.extend_from_slice(&buf[..n]);
                if bytes.len() > 65536 { bytes.drain(..bytes.len() - 65536); }
                tail.push_str(&String::from_utf8_lossy(&buf[..n]));
                for part in tail.split('%').take(tail.matches('%').count()) {
                    let digits: String = part.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect();
                    if let Ok(percent) = digits.parse::<u8>() { if percent <= 100 { progress(percent); } }
                }
                tail = tail.rsplit('%').next().unwrap_or("").chars().rev().take(128).collect::<String>().chars().rev().collect();
            }
            Ok::<String, String>(String::from_utf8_lossy(&bytes).into_owned())
        });
        let status = loop {
            if cancel.load(Ordering::Acquire) || reader_failed.load(Ordering::Acquire) { let _ = child.kill(); }
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => thread::sleep(Duration::from_millis(50)),
                Err(e) => { let _ = child.kill(); break Err(format!("Cannot wait for 7-Zip: {e}")); }
            }
        };
        let output = output.join().map_err(|_| "7-Zip output reader failed.".to_owned())?;
        let errors = errors.join().map_err(|_| "7-Zip error reader failed.".to_owned())??;
        cancelled(cancel)?;
        let status = status?;
        if !status.success() { return Err(format!("7-Zip failed (exit {}): {}", status.code().map(|v| v.to_string()).unwrap_or_else(|| "unknown".into()), errors.trim())); }
        let matched_directory = errors.lines().any(|line| line.trim() == "Folders: 1");
        // Archive paths also appear in this output and may contain status text.
        let no_selection = errors.lines().any(|line| line.trim() == "No files to process");
        let zero_files = errors.lines().any(|line| line.trim() == "Files: 0");
        if extracted_length.is_some() && (no_selection || (zero_files && !matched_directory)) { return Err("Archive extraction did not select the exact expected entry; originals retained.".into()); }
        output
    });
    // Waited child/readers no longer use the alias before it is removed.
    working.close()?;
    result
}
