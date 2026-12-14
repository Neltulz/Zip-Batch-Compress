use std::{fs::{self, File, OpenOptions}, io::Write, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc}, time::{SystemTime, UNIX_EPOCH}};
use super::{native::{self, Stamp}, plan::{self, Plan}, process::{self, Progress}, verify};

pub type Status = Arc<dyn Fn(&str, Option<u8>, &str) + Send + Sync>;
#[derive(Clone)]
pub struct Verified { pub plan: Plan, pub archive: PathBuf, pub archive_stamp: Stamp, pub original_bytes: u64, pub reused: bool }

static SERIAL: AtomicU64 = AtomicU64::new(0);
pub fn token() -> String {
    format!("{}-{:x}-{:x}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos(), SERIAL.fetch_add(1, Ordering::Relaxed))
}
pub struct Temporary {
    pub directory: PathBuf,
    identity: Stamp,
    pub list: PathBuf,
    pub archive: PathBuf,
    list_identity: Option<Stamp>,
    archive_identity: Option<Stamp>,
}
impl Temporary {
    pub fn create(parent: &Path, extension: &str) -> Result<Self, String> {
        let directory = parent.join(format!("._zipbc_{}", token()));
        fs::create_dir(native::native_path(&directory)).map_err(|e| format!("Cannot create unique temporary folder: {e}"))?;
        let identity = native::path_stamp(&directory)?;
        Ok(Self { list: directory.join("sources.txt"), archive: directory.join(format!("archive.partial.{extension}")), directory, identity, list_identity: None, archive_identity: None })
    }
    pub fn remember_list(&mut self) -> Result<(), String> { self.list_identity = Some(native::path_stamp(&self.list)?); Ok(()) }
    pub fn remember_archive(&mut self) -> Result<(), String> { self.archive_identity = Some(native::path_stamp(&self.archive)?); Ok(()) }
}
impl Drop for Temporary {
    fn drop(&mut self) {
        if native::path_stamp(&self.directory).map(|s| s.identity(&self.identity)).unwrap_or(false) {
            // Never recursively remove an operation folder: unexpected contents are retained.
            for (path, expected) in [(&self.list, &self.list_identity), (&self.archive, &self.archive_identity)] {
                if let Some(expected) = expected {
                    if let Ok(guard) = native::open(path, true, false) {
                        if native::stamp(&guard).map(|s| s.identity(expected)).unwrap_or(false) { let _ = native::delete_handle(&guard); }
                    }
                }
            }
            let _ = fs::remove_dir(native::native_path(&self.directory));
        }
    }
}

pub fn lock_and_hash(plan: &mut Plan, cleanup: bool, cancel: &AtomicBool, status: &Status) -> Result<Vec<Option<File>>, String> {
    plan::unchanged_cancellable(plan, cancel)?;
    let file_count = plan.entries.iter().filter(|e| !e.stamp.directory).count();
    let mut files = Vec::with_capacity(plan.entries.len()); let mut index = 0;
    for entry in &mut plan.entries {
        process::cancelled(cancel)?;
        let mut guard = native::open(&entry.path, cleanup, false)?;
        if native::stamp(&guard)? != entry.stamp { return Err(format!("Source changed before locking: {}", entry.path.display())); }
        native::streams(&entry.path)?;
        if !entry.stamp.directory {
            status("hashing", Some(((index * 100) / file_count.max(1)) as u8), "Computing source SHA-256");
            let actual = process::hash(&mut guard, entry.stamp.length, cancel, &|_| {})?;
            if entry.hash.is_some_and(|expected| expected != actual) { return Err(format!("Source SHA-256 changed: {}; originals retained.", entry.path.display())); }
            entry.hash = Some(actual); index += 1;
        }
        if native::stamp(&guard)? != entry.stamp { return Err("Source changed while hashing.".into()); }
        files.push(Some(guard));
    }
    plan::unchanged_cancellable(plan, cancel)?;
    Ok(files)
}

fn lock_verified_archive(path: &Path, expected: &Stamp, digest: [u8; 32], publication: bool, cancel: &AtomicBool) -> Result<File, String> {
    let mut guard = if publication { native::open_publication(path)? } else { native::open(path, false, true)? };
    if native::stamp(&guard)? != *expected { return Err("Archive changed after verification; originals retained.".into()); }
    if process::hash(&mut guard, expected.length, cancel, &|_| {})? != digest {
        return Err("Archive content changed after verification; originals retained.".into());
    }
    if native::stamp(&guard)? != *expected { return Err("Archive changed during publication locking; originals retained.".into()); }
    Ok(guard)
}

pub fn compress(exe: &Path, mut plan: Plan, cancel: &AtomicBool, status: Status) -> Result<Verified, String> {
    process::cancelled(cancel)?;
    let output_directory = plan.archive.parent().ok_or("Archive has no parent directory.")?.to_owned();
    // Custom destinations must already exist; only configured one-level subfolders are created.
    if matches!(plan.item.settings.archive_destination, Some(super::model::Destination::Subfolder { .. })) { native::ensure_directory(&output_directory)?; }
    native::check_ancestors(&plan.archive)?;
    if !native::path_stamp(&output_directory)?.directory { return Err("Archive destination is not a directory.".into()); }
    let conflict = plan.item.settings.conflict_action.clone();
    let existing = native::exists(&plan.archive)?;
    let reused = existing && conflict == "Verify and reuse existing";
    if existing && conflict == "Skip" { return Err("Skipped: an archive already exists; originals retained.".into()); }
    let _source_locks = lock_and_hash(&mut plan, false, cancel, &status)?;
    let original_bytes = plan.entries.iter().filter(|e| !e.stamp.directory).try_fold(0u64, |sum,e| sum.checked_add(e.stamp.length).ok_or("Source size overflow."))?;
    let source_stamp = plan.entries.iter().find(|e| e.path == plan.roots[0]).ok_or("Primary source identity is unavailable.")?.stamp.clone();
    let verify_status = status.clone();
    let progress: Progress = Arc::new(move |p| verify_status("verifying", Some(p), "Verifying archive entries and extracted SHA-256"));
    let (archive, archive_guard) = if reused {
        status("verifying", Some(0), "Verifying existing archive before reuse");
        let expected = native::path_stamp(&plan.archive)?;
        if plan.entries.iter().any(|e| e.stamp.identity(&expected)) { return Err("Archive and source have the same file identity.".into()); }
        let (checked, digest) = verify::archive_with_digest(exe, &plan.parent, &plan.archive, &plan.entries, cancel, progress)?;
        if checked != expected { return Err("Existing archive changed before verification.".into()); }
        let guard = lock_verified_archive(&plan.archive, &checked, digest, false, cancel)?;
        (plan.archive.clone(), guard)
    } else {
        let mut temporary = Temporary::create(&output_directory, &plan.item.settings.archive_format)?;
        let mut list = OpenOptions::new().write(true).create_new(true).open(native::native_path(&temporary.list)).map_err(|e| format!("Cannot create source list: {e}"))?;
        for root in &plan.roots {
            let name = root.file_name().and_then(|s| s.to_str()).ok_or("Invalid filename text.")?;
            writeln!(list, ".\\{name}").map_err(|e| format!("Cannot write source list: {e}"))?;
        }
        list.sync_all().map_err(|e| format!("Cannot flush source list: {e}"))?;
        drop(list);
        temporary.remember_list()?;
        let mut args = vec!["a".into()]; args.extend(plan.item.settings.arguments()?);
        args.extend(["-sccUTF-8".into(), "-scsUTF-8".into(), "-bso0".into(), "-bse2".into(), "-bsp2".into(), "-spd".into(), format!("-i@{}", native::native_path(&temporary.list).display()), "--".into(), native::native_path(&temporary.archive).to_string_lossy().into_owned()]);
        status("compressing", Some(0), "Compressing to a unique temporary archive");
        let compression_status = status.clone();
        process::run(exe, &plan.parent, &args, None, cancel, Arc::new(move |p| compression_status("compressing", Some(p), "Compressing"))).map_err(|e| format!("{e} Any interrupted partial archive is retained at {} for manual review; it is never used for cleanup.", temporary.archive.display()))?;
        temporary.remember_archive()?;
        status("verifying", Some(0), "Verifying temporary archive");
        let (checked, digest) = verify::archive_with_digest(exe, &plan.parent, &temporary.archive, &plan.entries, cancel, progress)?;
        plan::unchanged_cancellable(&plan, cancel)?;
        process::cancelled(cancel)?;
        status("publishing", Some(99), "Publishing verified archive without overwriting");
        let guard = lock_verified_archive(&temporary.archive, &checked, digest, true, cancel)?;
        native::set_times(&guard, &source_stamp)?;
        let mut destination = plan.archive.clone();
        let mut published = false;
        for index in 0..10_000 {
            process::cancelled(cancel)?;
            if index > 0 {
                if conflict != "Rename new" { break; }
                let name = plan.archive.file_stem().and_then(|s| s.to_str()).ok_or("Invalid archive filename.")?;
                destination = output_directory.join(format!("{name} ({index}).{}", plan.item.settings.archive_format));
            }
            if native::exists(&destination)? { continue; }
            match native::rename_handle(&guard, &destination) {
                Ok(()) => { published = true; break; },
                Err(_) if native::exists(&destination)? && conflict == "Rename new" => continue,
                Err(e) => return Err(e),
            }
        }
        if !published { return Err("Archive destination conflicts; verified temporary archive was not published. Originals retained.".into()); }
        let checked = native::set_times(&guard, &source_stamp)?;
        let published_stamp = native::stamp(&native::inspect(&destination)?)?;
        if checked != published_stamp { return Err("Published archive identity changed.".into()); }
        (destination, guard)
    };
    plan::unchanged_cancellable(&plan, cancel)?;
    let archive_stamp = native::set_times(&archive_guard, &source_stamp)?;
    for (entry, guard) in plan.entries.iter().zip(&_source_locks) {
        if native::stamp(guard.as_ref().ok_or("Source guard missing.")?)? != entry.stamp { return Err("Source changed during compression or verification.".into()); }
    }
    status("verified", Some(100), "Archive entries and extracted SHA-256 verified");
    Ok(Verified { plan, archive, archive_stamp, original_bytes, reused })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    struct Fixture(PathBuf);
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert_eq!(self.0.parent().unwrap(), std::env::temp_dir());
            assert!(self.0.file_name().unwrap().to_string_lossy().starts_with("zipbc-publication-test-"));
            let _ = fs::remove_dir_all(native::native_path(&self.0));
        }
    }

    #[test]
    fn creation_and_reuse_handoffs_reject_changed_content_with_matching_metadata() {
        let fixture = Fixture(std::env::temp_dir().join(format!("zipbc-publication-test-{}", token())));
        fs::create_dir(&fixture.0).unwrap();
        let path = fixture.0.join("verified.7z");
        for publication in [false, true] {
            fs::write(&path, b"verified compressed bytes").unwrap();
            let expected = native::path_stamp(&path).unwrap();
            let digest = Sha256::digest(b"verified compressed bytes").into();
            fs::write(&path, b"modified compressed bytes").unwrap();
            native::set_times(&native::open(&path, false, true).unwrap(), &expected).unwrap();
            assert_eq!(native::path_stamp(&path).unwrap(), expected);
            let error = lock_verified_archive(&path, &expected, digest, publication, &AtomicBool::new(false)).err().unwrap();
            assert!(error.contains("Archive content changed after verification"));
            assert_eq!(fs::read(&path).unwrap(), b"modified compressed bytes");
        }
    }
}
