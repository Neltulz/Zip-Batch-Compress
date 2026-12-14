//! Adversarial cleanup integration tests; every filesystem mutation belongs to
//! a uniquely created disposable fixture. Real Shell tests require opt-in.
use super::*;
use std::{fs, path::{Path, PathBuf}, sync::atomic::AtomicBool};
use model::{Destination, Options, Settings};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("zipbc-native-test-{}", execute::token()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn path(&self, name: &str) -> PathBuf { self.0.join(name) }
    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path(name);
        fs::write(native::native_path(&path), bytes).unwrap();
        path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        assert_eq!(self.0.parent(), Some(std::env::temp_dir().as_path()));
        assert!(self.0.file_name().unwrap().to_string_lossy().starts_with("zipbc-native-test-"));
        if std::thread::panicking() {
            eprintln!("Preserving disposable QA fixture after failed assertion: {}", self.0.display());
        } else {
            let _ = fs::remove_dir_all(native::native_path(&self.0));
        }
    }
}
fn exe() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/7zip/7z.exe") }
fn item(id: &str, path: &Path, format: &str) -> QueueItem {
    QueueItem { id: id.into(), path: path.to_str().unwrap().into(), settings: Settings {
        compression: "Normal".into(), archive_format: format.into(), parallel: 2,
        original_action: "Recycle Bin".into(), conflict_action: "Rename new".into(),
        related_files: false, compression_options: Options::default(),
        originals_subfolder: Some("_Originals".into()),
        archive_destination: Some(Destination::Subfolder { path: "_Archives".into() }),
    } }
}
fn quiet() -> Status { Arc::new(|_,_,_| {}) }
fn compress(request: QueueItem) -> Verified {
    execute::compress(&exe(), plan::prepare(vec![request]).unwrap().remove(0), &AtomicBool::new(false), quiet()).unwrap()
}
fn capture(verified: &Verified, index: &Path) -> recovery::Capture {
    let entry = verified.plan.entries.iter().find(|entry| !entry.stamp.directory).unwrap();
    recovery::capture_at(entry, native::open(&entry.path, true, false).unwrap(), verified, index)
        .unwrap_or_else(|issue| panic!("{}", issue.message))
}
fn restore_times(path: &Path, stamp: &native::Stamp) {
    native::set_times(&native::open(path, false, true).unwrap(), stamp).unwrap();
}

#[test]
fn qa_same_size_and_times_changed_bytes_never_replace_the_verified_manifest() {
    for format in ["7z", "zip"] {
        let f = Fixture::new();
        let source = f.file("bytes.txt", b"original");
        let verified = compress(item(format, &source, format));
        let expected = verified.plan.entries[0].clone();
        fs::write(&source, b"modified").unwrap();
        restore_times(&source, &expected.stamp);
        assert_eq!(native::path_stamp(&source).unwrap(), expected.stamp);
        let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
        assert_eq!(prepared[0].verified.plan.entries[0].hash, expected.hash);
        assert!(cleanup::perform(&mut prepared[0], None, &quiet()).is_err());
        assert_eq!(prepared[0].outcomes.len(), 1);
        assert_eq!(prepared[0].outcomes[0].state, "retained");
        assert!(prepared[0].outcomes[0].message.contains("SHA-256 changed"));
        assert_eq!(fs::read(&source).unwrap(), b"modified");
        assert!(prepared[0].recycled_receipts.is_empty());
    }
}

#[test]
fn qa_file_replaced_with_nonempty_directory_retains_every_replacement_byte() {
    let f = Fixture::new();
    let source = f.file("replaced.txt", b"verified original");
    let verified = compress(item("replacement", &source, "7z"));
    let retained = f.path("retained-original.txt");
    fs::rename(&source, &retained).unwrap();
    fs::create_dir(&source).unwrap();
    let unarchived = source.join("new.txt");
    fs::write(&unarchived, b"unarchived replacement content").unwrap();
    let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
    assert!(cleanup::perform(&mut prepared[0], None, &quiet()).is_err());
    assert_eq!(prepared[0].outcomes[0].state, "retained");
    assert!(prepared[0].recycled_receipts.is_empty());
    assert_eq!(fs::read(retained).unwrap(), b"verified original");
    assert_eq!(fs::read(unarchived).unwrap(), b"unarchived replacement content");
}

#[test]
fn qa_interruption_after_capture_is_reconciled_without_shell_replay() {
    let f = Fixture::new();
    let source = f.file("restart.txt", b"durable staged recovery");
    let verified = compress(item("restart", &source, "7z"));
    let index = f.path("recovery-index");
    let mut captured = capture(&verified, &index);
    let id = captured.id.clone();
    let staging = captured.entry.path.clone();
    captured.begin_handoff().unwrap();
    drop(captured);
    assert!(!source.exists());
    assert_eq!(fs::read(&staging).unwrap(), b"durable staged recovery");
    let first = recovery::reconcile_at(&index, &id).unwrap();
    let second = recovery::reconcile_at(&index, &id).unwrap();
    assert_eq!(first.state, "staged");
    assert!(first.can_restore);
    assert_eq!(second.state, first.state);
    assert_eq!(second.staging_path, first.staging_path);
    assert!(first.shell_item.is_none());
    let restored = recovery::restore_at(&index, &id).unwrap();
    assert_eq!(restored.state, "restored");
    assert_eq!(fs::read(&source).unwrap(), b"durable staged recovery");
    assert!(!staging.exists());
}

#[test]
fn qa_restore_collision_preserves_staged_original_and_replacement_directory() {
    let f = Fixture::new();
    let source = f.file("collision.txt", b"captured verified bytes");
    let verified = compress(item("collision", &source, "7z"));
    let index = f.path("recovery-index");
    let captured = capture(&verified, &index);
    let id = captured.id.clone();
    let staging = captured.entry.path.clone();
    drop(captured);
    fs::create_dir(&source).unwrap();
    fs::write(source.join("new.txt"), b"replacement must survive restore").unwrap();
    let record = recovery::reconcile_at(&index, &id).unwrap();
    assert!(!record.can_restore);
    let issue = recovery::restore_at(&index, &id).err().unwrap();
    assert!(issue.contains("already exists"), "{issue}");
    assert_eq!(fs::read(&staging).unwrap(), b"captured verified bytes");
    assert_eq!(fs::read(source.join("new.txt")).unwrap(), b"replacement must survive restore");
}

#[test]
fn qa_same_size_and_times_staging_corruption_blocks_restore() {
    let f = Fixture::new();
    let source = f.file("stage-hash.txt", b"original");
    let verified = compress(item("stage-hash", &source, "7z"));
    let index = f.path("recovery-index");
    let captured = capture(&verified, &index);
    let id = captured.id.clone();
    let staging = captured.entry.path.clone();
    let stamp = captured.entry.stamp.clone();
    drop(captured);
    fs::write(&staging, b"modified").unwrap();
    restore_times(&staging, &stamp);
    assert_eq!(native::path_stamp(&staging).unwrap(), stamp);
    let issue = recovery::restore_at(&index, &id).err().unwrap();
    assert!(issue.contains("SHA-256 changed"), "{issue}");
    assert!(!source.exists());
    assert_eq!(fs::read(&staging).unwrap(), b"modified");
}

#[test]
#[ignore = "Owned helper process; invoked only by qa_terminated_capture_worker_recovers_from_durable_journal"]
fn qa_capture_crash_helper() {
    use std::io::Write;
    let root = PathBuf::from(std::env::var_os("ZIPBC_RECOVERY_CRASH_FIXTURE").expect("Crash helper requires its parent's disposable fixture"));
    assert_eq!(root.parent(), Some(std::env::temp_dir().as_path()));
    assert!(root.file_name().unwrap().to_string_lossy().starts_with("zipbc-native-test-"));
    assert_eq!(fs::read(root.join("qa-owner-marker")).unwrap(), b"owned-crash-fixture-v1");
    let source = root.join("crash-recovery.txt");
    let verified = compress(item("crash-helper", &source, "7z"));
    let mut captured = capture(&verified, &root.join("recovery-index"));
    captured.begin_handoff().unwrap();
    let mut ready = fs::OpenOptions::new().write(true).create_new(true).open(root.join("crash-ready-id")).unwrap();
    ready.write_all(captured.id.as_bytes()).unwrap();
    ready.sync_all().unwrap();
    // Parent terminates this exact child handle while Capture still holds its
    // journal, operation lock, staging identity and guarded directories. No
    // destructor can turn the crash into a graceful rollback.
    loop { std::thread::park(); }
}

#[test]
fn qa_terminated_capture_worker_recovers_from_durable_journal() {
    use std::{os::windows::process::CommandExt, process::{Command, Stdio}, time::{Duration, Instant}};
    let f = Fixture::new();
    let source = f.file("crash-recovery.txt", b"survives exact worker termination");
    f.file("qa-owner-marker", b"owned-crash-fixture-v1");
    let ready = f.path("crash-ready-id");
    let mut worker = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "compression::qa_tests::qa_capture_crash_helper", "--ignored", "--nocapture"])
        .env("ZIPBC_RECOVERY_CRASH_FIXTURE", &f.0)
        .stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(0x08000000)
        .spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !ready.is_file() {
        if let Some(status) = worker.try_wait().unwrap() {
            let output = worker.wait_with_output().unwrap();
            panic!("Owned capture helper exited before its durable checkpoint ({status}): {}", String::from_utf8_lossy(&output.stderr));
        }
        if Instant::now() >= deadline {
            let _ = worker.kill();
            let output = worker.wait_with_output().unwrap();
            panic!("Owned capture helper did not reach its checkpoint: {}", String::from_utf8_lossy(&output.stderr));
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    worker.kill().unwrap();
    let stopped = worker.wait_with_output().unwrap();
    assert!(!stopped.status.success());
    let id = fs::read_to_string(&ready).unwrap();
    assert!(!source.exists());
    let index = f.path("recovery-index");
    let record = recovery::reconcile_at(&index, &id).unwrap();
    assert_eq!(record.state, "staged");
    assert!(record.can_restore);
    assert!(record.shell_item.is_none());
    assert_eq!(fs::read(&record.staging_path).unwrap(), b"survives exact worker termination");
    let journal = fs::read_to_string(Path::new(&record.recovery_directory).join("events.jsonl")).unwrap();
    assert!(journal.contains("handoff-intent"));
    assert!(!journal.contains("\"state\":\"recycled\""));
    let restored = recovery::restore_at(&index, &id).unwrap();
    assert_eq!(restored.state, "restored");
    assert_eq!(fs::read(&source).unwrap(), b"survives exact worker termination");
    assert!(!Path::new(&record.staging_path).exists());
}

#[test]
#[ignore = "Explicit opt-in: real Shell recycling of this test's own files and exact-receipt restore only"]
fn qa_owned_folder_partial_cleanup_restores_only_exact_receipts() {
    use std::os::windows::fs::OpenOptionsExt;
    for format in ["7z", "zip"] {
        let f = Fixture::new();
        let index = f.path("recovery-index");
        let _index = recovery::test_index(&index);
        let folder = f.path("folder ü [1]");
        fs::create_dir(&folder).unwrap();
        fs::create_dir(folder.join("empty-shell")).unwrap();
        let good = folder.join("good.txt");
        let nested = folder.join("empty-shell/nested.txt");
        let changed = folder.join("changed.txt");
        let locked = folder.join("locked.txt");
        let streamed = folder.join("streamed.txt");
        for path in [&good, &nested, &changed, &locked, &streamed] { fs::write(path, b"original").unwrap(); }
        let verified = compress(item(format, &folder, format));
        let changed_stamp = verified.plan.entries.iter().find(|entry| entry.path == changed).unwrap().stamp.clone();
        let streamed_stamp = verified.plan.entries.iter().find(|entry| entry.path == streamed).unwrap().stamp.clone();
        fs::write(&changed, b"modified").unwrap();
        restore_times(&changed, &changed_stamp);
        let unknown_stream = PathBuf::from(format!("{}:not-archived", streamed.display()));
        fs::write(native::native_path(&unknown_stream), b"preserve stream bytes").unwrap();
        restore_times(&streamed, &streamed_stamp);
        let added = folder.join("added-after-verification.txt");
        fs::write(&added, b"new unarchived content").unwrap();
        let locked_guard = fs::OpenOptions::new().read(true).share_mode(0).open(&locked).unwrap();
        let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
        let result = cleanup::perform(&mut prepared[0], None, &quiet());
        let receipts = std::mem::take(&mut prepared[0].recycled_receipts);
        let outcomes = prepared[0].outcomes.clone();
        let no_retry = cleanup::perform(&mut prepared[0], None, &quiet()).err().unwrap();
        drop(prepared);
        drop(locked_guard);
        // Always restore every successful handoff before asserting the expected
        // outcome so a failed expectation cannot strand a disposable Bin item.
        let observed_absent = !good.exists() && !nested.exists();
        let receipt_count = receipts.len();
        let mut restore_issues = Vec::new();
        for receipt in receipts {
            let id = receipt.recovery_id.clone().unwrap();
            let staging = receipt.original.clone();
            if let Err(issue) = recycle::restore_owned_fixture(receipt, &f.0) { restore_issues.push(issue); continue; }
            if !staging.is_file() { restore_issues.push("Shell restore omitted the captured staging path".into()); continue; }
            if let Err(issue) = recovery::restore_at(&index, &id) { restore_issues.push(issue); }
        }
        assert!(restore_issues.is_empty(), "{restore_issues:?}");
        assert_eq!(receipt_count, 2, "{}", result.as_ref().err().cloned().unwrap_or_default());
        assert!(observed_absent);
        let issue = result.err().expect("partial cleanup must have an explicit partial result");
        assert!(issue.contains("2 recycled, 4 retained, 0 failed, 0 recovery needed"), "{issue}");
        assert!(no_retry.contains("already consumed"));
        assert_eq!(outcomes.iter().filter(|outcome| outcome.state == "recycled").count(), 2);
        assert_eq!(outcomes.iter().filter(|outcome| outcome.state == "retained").count(), 4);
        assert!(outcomes.iter().any(|outcome| outcome.path == changed.to_string_lossy() && outcome.message.contains("SHA-256 changed")));
        assert!(outcomes.iter().any(|outcome| outcome.path == streamed.to_string_lossy() && outcome.message.contains("alternate data stream")));
        assert!(folder.is_dir() && folder.join("empty-shell").is_dir());
        assert_eq!(fs::read(&good).unwrap(), b"original");
        assert_eq!(fs::read(&nested).unwrap(), b"original");
        assert_eq!(fs::read(&changed).unwrap(), b"modified");
        assert_eq!(fs::read(&locked).unwrap(), b"original");
        assert_eq!(fs::read(&added).unwrap(), b"new unarchived content");
        assert_eq!(fs::read(native::native_path(&unknown_stream)).unwrap(), b"preserve stream bytes");
    }
}

#[test]
#[ignore = "Explicit opt-in: real Shell recycling of this test's captured file and exact-receipt restore only"]
fn qa_owned_capture_recycles_verified_identity_without_touching_new_original() {
    let f = Fixture::new();
    let source = f.file("replacement-after-capture.txt", b"verified captured file");
    let verified = compress(item("after-capture", &source, "7z"));
    let index = f.path("recovery-index");
    let captured = capture(&verified, &index);
    let id = captured.id.clone();
    fs::create_dir(&source).unwrap();
    let added = source.join("unarchived.txt");
    fs::write(&added, b"new original pathname content").unwrap();
    let receipt = recycle::captured(captured).unwrap();
    recycle::restore_owned_fixture(receipt, &f.0).unwrap();
    let record = recovery::reconcile_at(&index, &id).unwrap();
    assert!(!record.can_restore);
    assert!(recovery::restore_at(&index, &id).is_err());
    assert_eq!(fs::read(&added).unwrap(), b"new original pathname content");
    assert_eq!(fs::read(PathBuf::from(record.staging_path)).unwrap(), b"verified captured file");
}

#[test]
fn qa_shared_manifest_reservation_protects_multiple_captures_and_rejects_unlisted_members() {
    let f = Fixture::new();
    let primary = f.file("cached.upk", b"verified primary");
    f.file("cached.ini", b"verified companion");
    let mut request = item("manifest-cache", &primary, "7z"); request.settings.related_files = true;
    let verified = compress(request);
    let index = f.path("recovery-index");
    let _index = recovery::test_index(&index);
    let manifest = recovery::prepare_manifest(&verified).unwrap();
    let unlisted = f.file("unlisted.txt", b"unarchived source");
    let mut unexpected = verified.plan.entries[0].clone(); unexpected.path = unlisted.clone();
    let rejected = recovery::capture_prepared(&unexpected, native::open(&unlisted, true, false).unwrap(), &verified, &manifest).err().unwrap();
    assert!(rejected.message.contains("outside the verified archive manifest"));
    let captures = verified.plan.entries.iter().map(|entry| recovery::capture_prepared(entry, native::open(&entry.path, true, false).unwrap(), &verified, &manifest).unwrap_or_else(|issue| panic!("{}", issue.message))).collect::<Vec<_>>();
    let ids = captures.iter().map(|capture| capture.id.clone()).collect::<Vec<_>>();
    let manifests = fs::read_dir(&index).unwrap().filter_map(|entry| entry.ok()).filter(|entry| entry.file_name().to_string_lossy().starts_with("manifest-")).collect::<Vec<_>>();
    assert_eq!(manifests.len(), 1);
    assert!(fs::OpenOptions::new().write(true).open(manifests[0].path()).is_err(), "the cached manifest must stay write-excluding");
    drop(captures); drop(manifest);
    let records = recovery::get_recovery_records().unwrap();
    assert_eq!(records.len(), 2); assert!(records.iter().all(|record| record.can_restore));
    let manifest_path = manifests[0].path();
    let saved = fs::read(&manifest_path).unwrap();
    fs::write(&manifest_path, b"corrupted immutable manifest").unwrap();
    let records = recovery::get_recovery_records().unwrap();
    assert_eq!(records.len(), 2); assert!(records.iter().all(|record| !record.can_restore && record.message.contains("SHA-256 reference")));
    fs::write(&manifest_path, saved).unwrap();
    for id in ids { assert_eq!(recovery::restore_at(&index, &id).unwrap().state, "restored"); }
    assert_eq!(fs::read(&primary).unwrap(), b"verified primary");
    assert_eq!(fs::read(f.path("cached.ini")).unwrap(), b"verified companion");
    assert_eq!(fs::read(&unlisted).unwrap(), b"unarchived source");
}
