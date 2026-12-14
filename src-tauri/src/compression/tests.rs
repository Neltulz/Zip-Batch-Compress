use super::*;
use std::{fs, path::{Path, PathBuf}, sync::atomic::AtomicBool};
use model::{Destination, Options, Settings};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!("zipbc-native-test-{}", execute::token()));
        fs::create_dir(&root).unwrap(); Self(root)
    }
    fn path(&self, name: &str) -> PathBuf { self.0.join(name) }
    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.path(name); fs::write(native::native_path(&path), bytes).unwrap(); path
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let parent = self.0.parent().unwrap();
        assert_eq!(parent, std::env::temp_dir());
        assert!(self.0.file_name().unwrap().to_string_lossy().starts_with("zipbc-native-test-"));
        if std::thread::panicking() {
            eprintln!("Preserving disposable native fixture after failed assertion: {}", self.0.display());
            return;
        }
        // This unique, explicitly disposable fixture is the only recursive deletion in tests.
        let _ = fs::remove_dir_all(native::native_path(&self.0));
    }
}
fn exe() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/7zip/7z.exe") }
fn item(id: &str, path: &Path, action: &str, format: &str) -> QueueItem {
    QueueItem { id: id.into(), path: path.to_str().unwrap().into(), settings: Settings {
        compression: "Normal".into(), archive_format: format.into(), parallel: 2, original_action: action.into(), conflict_action: "Rename new".into(), related_files: false, compression_options: Options::default(), originals_subfolder: Some("_Originals".into()), archive_destination: Some(Destination::Subfolder { path: "_Archives".into() }),
    } }
}
fn quiet() -> Status { Arc::new(|_,_,_| {}) }
fn compress(item: QueueItem) -> Verified {
    execute::compress(&exe(), plan::prepare(vec![item]).unwrap().remove(0), &AtomicBool::new(false), quiet()).unwrap()
}

#[test]
fn recycle_directory_passes_archive_gate_without_mutating_sources() {
    let f = Fixture::new();
    let source = f.file("first.txt", b"must remain at original path");
    let folder = f.path("folder");
    fs::create_dir(&folder).unwrap();
    f.file("folder/child.txt", b"unarchived children cannot be frozen through Shell");
    let verified = vec![compress(item("file", &source, "Recycle Bin", "7z")), compress(item("folder", &folder, "Recycle Bin", "7z"))];
    let prepared = cleanup::prepare_all(&exe(), &verified, &AtomicBool::new(false), &|_| quiet()).unwrap();
    assert_eq!(prepared.len(), 2);
    assert_eq!(fs::read(&source).unwrap(), b"must remain at original path");
    assert!(folder.join("child.txt").exists());
}

#[test]
fn recycle_final_stream_check_retains_original_without_shell_handoff() {
    use std::{io::Write, os::windows::fs::OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_SHARE_DELETE};
    let f = Fixture::new();
    let source = f.file("stream-race.txt", b"verified main stream");
    let verified = compress(item("stream", &source, "Recycle Bin", "7z"));
    let stamp = verified.plan.entries[0].stamp.clone();
    let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
    let alternate = PathBuf::from(format!("{}:unexpected", source.display()));
    let mut writer = fs::OpenOptions::new().write(true).create(true).share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0).open(native::native_path(&alternate)).unwrap();
    writer.write_all(b"must stay with original").unwrap(); drop(writer);
    native::set_times(&native::open(&source, false, true).unwrap(), &stamp).unwrap();
    let issue = cleanup::perform(&mut prepared[0], None, &quiet()).unwrap_err();
    assert!(issue.contains("1 retained"), "{issue}");
    assert_eq!(prepared[0].outcomes.len(), 1);
    assert!(prepared[0].outcomes[0].message.contains("Unarchived alternate data stream"));
    assert!(!prepared[0].retry_safe);
    assert_eq!(fs::read(&source).unwrap(), b"verified main stream");
    assert_eq!(fs::read(native::native_path(&alternate)).unwrap(), b"must stay with original");
}

#[test]
#[ignore = "Explicit opt-in: recycles only uniquely created test fixtures, then restores their own Bin entries through Shell"]
fn recycle_owned_single_file_restores() {
    let f = Fixture::new();
    let source = f.file("single.txt", b"owned isolated recycle fixture");
    let verified = compress(item("single", &source, "Recycle Bin", "7z"));
    let entry = &verified.plan.entries[0];
    let index = f.path("recovery-index");
    let capture = recovery::capture_at(entry, native::open(&source, true, false).unwrap(), &verified, &index).unwrap_or_else(|issue| panic!("{}", issue.message));
    let id = capture.id.clone();
    let staging = capture.entry.path.clone();
    let receipt = recycle::captured(capture).unwrap();
    assert!(!source.exists());
    recycle::restore_owned_fixture(receipt, &f.0).unwrap();
    assert!(staging.exists());
    assert!(!source.exists());
    recovery::restore_at(&index, &id).unwrap();
    assert_eq!(fs::read(source).unwrap(), b"owned isolated recycle fixture");
}

#[test]
#[ignore = "Explicit opt-in: recycles only uniquely created test fixtures, then restores their own Bin entries through Shell"]
fn recycle_owned_files_and_companions_restore_to_original_locations() {
    let f = Fixture::new();
    let index = f.path("recovery-index");
    let _index = recovery::test_index(&index);
    let primary = f.file("literal [x] @é 文件.upk", b"verified primary recycle fixture\0");
    let companion = f.file("literal [x] @é 文件.ini", b"verified companion recycle fixture\n");
    let mut request = item("recycle", &primary, "Recycle Bin", "7z");
    request.settings.related_files = true;
    let verified = compress(request);
    assert_eq!(verified.plan.roots.len(), 2);
    let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
    let result = cleanup::perform(&mut prepared[0], None, &quiet());
    // Restore only exact returned Shell receipts, including partial successes.
    // No Recycle Bin enumeration or unrelated entry access is permitted.
    let receipts = std::mem::take(&mut prepared[0].recycled_receipts);
    drop(prepared);
    let absent = !primary.exists() && !companion.exists();
    let restore = receipts.into_iter().map(|receipt| {
        let id = receipt.recovery_id.clone().ok_or("Captured receipt omitted recovery identity.")?;
        recycle::restore_owned_fixture(receipt, &f.0)?;
        recovery::restore_at(&index, &id).map(|_| ())
    }).collect::<Vec<Result<(), String>>>();
    for restored in restore { assert!(restored.is_ok(), "{}", restored.unwrap_err()); }
    assert!(result.is_ok(), "{}", result.err().unwrap_or_default());
    assert!(absent, "Shell did not remove both fixture originals");
    assert_eq!(fs::read(primary).unwrap(), b"verified primary recycle fixture\0");
    assert_eq!(fs::read(companion).unwrap(), b"verified companion recycle fixture\n");
}

#[test]
fn iso_timestamp_is_parseable_shape() {
    let value = now();
    assert_eq!(value.len(), 20); assert!(value.ends_with('Z')); assert_eq!(&value[10..11], "T");
}

#[test]
fn cleanup_authority_claim_is_serialized_with_queue_replacement() {
    use std::sync::Barrier;
    let f = Fixture::new(); let source = f.file("authority.txt", b"in-memory authority fixture");
    let verified = compress(item("original", &source, "Keep originals", "7z"));
    for _ in 0..64 {
        let make_run = |id: &str, state: &str| Arc::new(Run {
            snapshot: Mutex::new(RunSnapshot { run_id: id.into(), run_sequence: 1, revision: 0, state: state.into(), items: vec![ItemSnapshot { id: "original".into(), path: source.to_string_lossy().into_owned(), state: "kept".into(), progress: Some(100), message: "kept".into(), archive_path: None, original_bytes: None, archive_bytes: None, archive_reused: None, cleanup_outcomes: Vec::new() }], logs: Vec::new(), started_at: now(), finished_at: Some(now()), parallel: 1, cleanup_available: true, cleanup_count: 1 }),
            cancel: AtomicBool::new(false), reviewing: AtomicBool::new(false), retained: Mutex::new(vec![verified.clone()]), exe: exe(),
        });
        let old = make_run("old", "completed"); let next = make_run("new", "running");
        let state = Arc::new(CompressionState { run: Mutex::new(Some(old.clone())) });
        let barrier = Arc::new(Barrier::new(2));
        let scope = [CleanupScope { id: "original".into(), path: source.to_string_lossy().into_owned() }];
        std::thread::scope(|threads| {
            let claiming = threads.spawn(|| { barrier.wait(); claim_cleanup(&state, "old", &scope).is_ok() });
            let replacing = threads.spawn(|| {
                barrier.wait();
                let mut current = locked(&state.run);
                // This is start_queue's actual exclusion rule under state.run.
                if current.as_ref().is_some_and(|run| active(&locked(&run.snapshot).state)) { false }
                else { *current = Some(next.clone()); true }
            });
            let claimed = claiming.join().unwrap(); let replaced = replacing.join().unwrap();
            assert_ne!(claimed, replaced, "cleanup and replacement must never both acquire authority");
            let current = locked(&state.run).clone().unwrap();
            assert!(Arc::ptr_eq(&current, if claimed { &old } else { &next }));
        });
    }
    assert_eq!(fs::read(source).unwrap(), b"in-memory authority fixture");
}

#[test]
fn interrupted_cleanup_reports_failure_without_replaying_completed_moves() {
    let f = Fixture::new();
    let first = f.file("first.txt", b"first retained at its new location");
    let second = f.file("second.txt", b"second original retained");
    let third = f.file("third.txt", b"third original retained");
    let verified: Vec<_> = [(&first, "first"), (&second, "second"), (&third, "third")].into_iter()
        .map(|(source, id)| compress(item(id, source, "Move to subfolder", "7z"))).collect();
    let mut prepared = cleanup::prepare_all(&exe(), &verified, &AtomicBool::new(false), &|_| quiet()).unwrap();
    cleanup::perform(&mut prepared[0], None, &quiet()).unwrap();
    let interrupted: Status = Arc::new(|state, _, _| { if state == "cleaning" { panic!("injected cleanup worker interruption"); } });
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        cleanup::perform(&mut prepared[1], None, &interrupted).unwrap();
    }));
    assert!(panic.is_err());
    let mut snapshot = RunSnapshot {
        run_id: "interrupted".into(), run_sequence: 1, revision: 10, state: "cleaning".into(),
        items: [(&first, "first", "completed"), (&second, "second", "cleaning"), (&third, "third", "verified")].into_iter()
            .map(|(path, id, state)| ItemSnapshot { id: id.into(), path: path.to_string_lossy().into_owned(), state: state.into(), progress: Some(100), message: state.into(), archive_path: None, original_bytes: None, archive_bytes: None, archive_reused: None, cleanup_outcomes: Vec::new() }).collect(),
        logs: Vec::new(), started_at: now(), finished_at: None, parallel: 1, cleanup_available: true, cleanup_count: 3,
    };
    interrupted_cleanup_snapshot(&mut snapshot, "Native worker stopped unexpectedly.");
    assert_eq!(snapshot.state, "failed");
    assert!(snapshot.finished_at.is_some());
    assert_eq!(snapshot.revision, 11);
    assert_eq!(snapshot.items[0].state, "completed");
    assert_eq!(snapshot.items[1].state, "cleanup-failed");
    assert!(snapshot.items[1].message.contains("uncertain"));
    assert_eq!(snapshot.items[2].state, "cleanup-failed");
    assert!(snapshot.items[2].message.contains("before this item's original-file action completed"));
    assert!(!snapshot.cleanup_available);
    assert_eq!(snapshot.cleanup_count, 0);
    assert!(snapshot.logs[0].contains("Previously completed actions remain in effect"));
    assert!(!first.exists());
    assert_eq!(fs::read(f.path("_Originals/first.txt")).unwrap(), b"first retained at its new location");
    assert_eq!(fs::read(&second).unwrap(), b"second original retained");
    assert_eq!(fs::read(&third).unwrap(), b"third original retained");
}

#[test]
fn listing_delimiter_text_in_paths_roundtrips_and_allows_verified_move() {
    let f = Fixture::new();
    fs::create_dir(f.path("folder----------with-dashes")).unwrap();
    let source = f.file("folder----------with-dashes\\file----------name.txt", b"literal delimiter text");
    for format in ["7z", "zip"] {
        let request = item(format, &source, "Move to subfolder", format);
        let verified = compress(request);
        let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
        if format == "zip" { cleanup::perform(&mut prepared[0], None, &quiet()).unwrap(); }
    }
    assert!(!source.exists());
    assert_eq!(fs::read(f.path("folder----------with-dashes\\_Originals\\file----------name.txt")).unwrap(), b"literal delimiter text");
}

#[test]
fn extraction_status_text_in_filename_remains_literal() {
    let f = Fixture::new();
    let source = f.file("No files to process.txt", b"");
    for format in ["7z", "zip"] {
        let verified = compress(item(format, &source, "Keep originals", format));
        assert!(cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).is_ok());
    }
    assert_eq!(fs::read(&source).unwrap(), b"");
}

#[test]
fn file_roundtrip_conflicts_reuse_and_dates() {
    let f = Fixture::new(); let source = f.file("literal [x] @é 文件.txt", b"verified text\0\n");
    let settings = item("one", &source, "Keep originals", "7z");
    let first = compress(settings.clone());
    assert!(!first.reused);
    let source_stamp = native::path_stamp(&source).unwrap();
    assert_eq!(first.archive_stamp.created, source_stamp.created);
    assert_eq!(first.archive_stamp.modified, source_stamp.modified);
    let before = fs::read(&first.archive).unwrap();
    let second = compress(settings.clone()); assert_ne!(first.archive, second.archive);
    assert!(!second.reused);
    assert_eq!(before, fs::read(&first.archive).unwrap());
    let mut reuse = settings.clone(); reuse.settings.conflict_action = "Verify and reuse existing".into();
    let reused = compress(reuse); assert_eq!(reused.archive, first.archive); assert_eq!(reused.archive_stamp, first.archive_stamp);
    assert!(reused.reused);
    let mut skip = settings; skip.settings.conflict_action = "Skip".into();
    assert!(execute::compress(&exe(), plan::prepare(vec![skip]).unwrap().remove(0), &AtomicBool::new(false), quiet()).err().unwrap().contains("Skipped"));
    assert_eq!(fs::read(source).unwrap(), b"verified text\0\n");
}

#[test]
fn archive_content_replacement_at_publication_is_rejected_even_with_restored_dates() {
    for format in ["7z", "zip"] {
        let f = Fixture::new();
        let source = f.file("publication.txt", b"source must remain intact");
        let output = f.path("_Archives");
        let extension = format.to_owned();
        let update: Status = Arc::new(move |state, _, _| {
            if state != "publishing" { return; }
            let temporary = fs::read_dir(&output).unwrap().map(|e| e.unwrap().path())
                .find(|p| p.is_dir()).unwrap().join(format!("archive.partial.{extension}"));
            let stamp = native::path_stamp(&temporary).unwrap();
            let mut bytes = fs::read(&temporary).unwrap();
            bytes[0] ^= 1; // Same file identity and size, now an invalid archive signature.
            fs::write(&temporary, bytes).unwrap();
            native::set_times(&native::open(&temporary, false, true).unwrap(), &stamp).unwrap();
            assert_eq!(native::path_stamp(&temporary).unwrap(), stamp);
        });
        let prepared = plan::prepare(vec![item(format, &source, "Move to subfolder", format)]).unwrap().remove(0);
        let error = execute::compress(&exe(), prepared, &AtomicBool::new(false), update).err()
            .expect("A content change after verification must not publish a verified archive");
        assert!(error.contains("Archive content changed after verification"), "{error}");
        assert_eq!(fs::read(&source).unwrap(), b"source must remain intact");
        assert!(!f.path(&format!("_Archives/publication.txt.{format}")).exists());
        assert!(!f.path("_Originals").exists());
        assert_eq!(fs::read_dir(f.path("_Archives")).unwrap().count(), 0);
    }
}

#[test]
fn publication_guard_owns_rename_and_retains_the_published_name() {
    let f = Fixture::new();
    let temporary = f.file("owned.partial.7z", b"verified disposable bytes");
    let published = f.path("published.7z");
    let foreign = f.path("foreign.7z");
    let guard = native::open_publication(&temporary).unwrap();
    assert!(fs::write(&temporary, b"foreign write").is_err());
    assert!(fs::rename(&temporary, &foreign).is_err());
    native::rename_handle(&guard, &published).unwrap();
    assert!(!temporary.exists());
    assert_eq!(native::stamp(&native::inspect(&published).unwrap()).unwrap(), native::stamp(&guard).unwrap());
    assert!(fs::rename(&published, &foreign).is_err());
    assert!(fs::write(&published, b"foreign write").is_err());
    drop(guard);
    assert_eq!(fs::read(&published).unwrap(), b"verified disposable bytes");
}

#[test]
fn grouped_related_files_move_only_after_full_gate() {
    let f = Fixture::new(); let source = f.file("Map.ut3", b"map"); let companion = f.file("Map.ini", b"settings");
    let other = f.file("Map_Readme_int.txt", b"readme");
    let mut request = item("map", &source, "Move to subfolder", "7z"); request.settings.related_files = true;
    let verified = compress(request); assert_eq!(verified.plan.roots.len(), 3);
    assert!(source.exists() && companion.exists() && other.exists());
    let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
    cleanup::perform(&mut prepared[0], None, &quiet()).unwrap();
    assert!(!source.exists() && !companion.exists() && !other.exists());
    assert_eq!(fs::read(f.path("_Originals/Map.ut3")).unwrap(), b"map");
    assert_eq!(fs::read(f.path("_Originals/Map.ini")).unwrap(), b"settings");
}

#[test]
fn folder_zip_roundtrip_and_move_preserve_tree() {
    let f = Fixture::new(); let root = f.path("folder ü"); fs::create_dir_all(root.join("nested/empty")).unwrap();
    fs::write(root.join("nested/file [1].bin"), [0,1,2,3,255]).unwrap();
    fs::write(root.join("zero"), []).unwrap();
    let verified = compress(item("folder", &root, "Move to subfolder", "zip"));
    let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
    cleanup::perform(&mut prepared[0], None, &quiet()).unwrap();
    assert!(!root.exists()); assert!(f.path("_Originals/folder ü/nested/empty").is_dir());
    assert_eq!(fs::read(f.path("_Originals/folder ü/nested/file [1].bin")).unwrap(), [0,1,2,3,255]);
}

#[test]
fn corrupt_archive_closes_gate_and_changed_move_source_is_retained() {
    let f = Fixture::new(); let a = f.file("a.txt", b"AAA"); let b = f.file("b.txt", b"BBB");
    let va = compress(item("a", &a, "Move to subfolder", "7z")); let vb = compress(item("b", &b, "Move to subfolder", "7z"));
    fs::write(&vb.archive, b"corrupt").unwrap();
    assert!(cleanup::prepare_all(&exe(), &[va.clone(),vb], &AtomicBool::new(false), &|_| quiet()).is_err());
    assert_eq!(fs::read(&a).unwrap(), b"AAA"); assert_eq!(fs::read(&b).unwrap(), b"BBB"); assert!(!f.path("_Originals").exists());
    fs::write(&a, b"changed").unwrap();
    let mut prepared = cleanup::prepare_all(&exe(), &[va], &AtomicBool::new(false), &|_| quiet()).unwrap();
    assert!(cleanup::perform(&mut prepared[0], None, &quiet()).is_err());
    assert_eq!(fs::read(&a).unwrap(), b"changed");
}

#[test]
fn matching_timestamps_do_not_hide_replaced_source_identity() {
    let f = Fixture::new(); let source = f.file("identity.txt", b"same");
    let verified = compress(item("identity", &source, "Move to subfolder", "7z"));
    let old_stamp = native::path_stamp(&source).unwrap(); fs::rename(&source, f.path("original-retained.txt")).unwrap();
    fs::write(&source, b"same").unwrap(); let replacement = native::open(&source, false, true).unwrap(); native::set_times(&replacement, &old_stamp).unwrap(); drop(replacement);
    let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
    assert!(cleanup::perform(&mut prepared[0], None, &quiet()).is_err());
    assert!(source.exists() && f.path("original-retained.txt").exists());
}

#[test]
fn explicit_delete_fails_closed_and_retains_all_original_data() {
    let f = Fixture::new(); let source = f.file("retained.txt", b"KEEP ME");
    let mut verified = compress(item("retained", &source, "Keep originals", "7z"));
    verified.plan.item.settings.original_action = "delete".into();
    let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
    assert!(cleanup::perform(&mut prepared[0], Some("delete"), &quiet()).is_err());
    assert_eq!(fs::read(source).unwrap(), b"KEEP ME");
}

#[test]
fn cancellation_streams_and_destination_overlap_fail_closed() {
    let f = Fixture::new(); let source = f.file("cancel.txt", b"source");
    let plan = plan::prepare(vec![item("cancel", &source, "Keep originals", "7z")]).unwrap().remove(0);
    assert!(execute::compress(&exe(), plan, &AtomicBool::new(true), quiet()).is_err()); assert!(source.exists());
    fs::write(format!("{}:unknown", source.display()), b"unarchived").unwrap();
    assert!(plan::prepare(vec![item("ads", &source, "Keep originals", "7z")]).err().unwrap().contains("alternate"));
    let folder = f.path("inside"); fs::create_dir(&folder).unwrap();
    let mut request = item("folder", &folder, "Keep originals", "7z"); request.settings.archive_destination = Some(Destination::Custom { path: folder.to_str().unwrap().into() });
    assert!(plan::prepare(vec![request]).err().unwrap().contains("inside"));
}

#[test]
fn long_paths_and_literal_switch_names_roundtrip() {
    let f = Fixture::new(); let mut directory = f.0.clone();
    for index in 0..4 { directory = directory.join(format!("{index}_{}", "long".repeat(18))); fs::create_dir(native::native_path(&directory)).unwrap(); }
    let source = directory.join("-@literal [ü].txt"); fs::write(native::native_path(&source), b"long path content").unwrap();
    assert!(source.as_os_str().len() > 300);
    let verified = compress(item("long", &source, "Keep originals", "7z"));
    assert_eq!(fs::read(native::native_path(&source)).unwrap(), b"long path content");
    assert!(native::exists(&verified.archive).unwrap());
}

#[test]
fn unicode_component_over_255_utf8_bytes_roundtrips() {
    let f = Fixture::new();
    let name = format!("{}.txt", "\u{6587}".repeat(100));
    assert!(name.len() > 255);
    assert!(name.encode_utf16().count() < 255);
    let source = f.file(&name, b"Unicode filename content");
    let verified = compress(item("unicode-name", &source, "Keep originals", "7z"));
    assert_eq!(fs::read(native::native_path(&source)).unwrap(), b"Unicode filename content");
    assert!(native::exists(&verified.archive).unwrap());
}

#[test]
fn cancellation_kills_spawned_cli_and_joins_readers() {
    let f = Fixture::new(); let cancel = AtomicBool::new(false); let started = std::time::Instant::now();
    std::thread::scope(|scope| {
        scope.spawn(|| { std::thread::sleep(std::time::Duration::from_millis(150)); cancel.store(true, Ordering::Release); });
        let result = process::run(&exe(), &f.0, &["b".into(), "-mmt1".into(), "-md10".into()], None, &cancel, Arc::new(|_| {}));
        assert!(result.err().unwrap().contains("Cancelled"));
    });
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}

#[test]
fn source_and_archive_locks_block_content_writes_until_release() {
    let f = Fixture::new(); let source = f.file("locked.txt", b"source");
    let verified = compress(item("locked", &source, "Move to subfolder", "7z"));
    let guards = cleanup::prepare_all(&exe(), &[verified.clone()], &AtomicBool::new(false), &|_| quiet()).unwrap();
    assert!(fs::write(&source, b"bad").is_err()); assert!(fs::write(&verified.archive, b"bad").is_err());
    drop(guards);
    assert_eq!(fs::read(&source).unwrap(), b"source");
}

#[test]
fn archive_flush_handoff_checks_content_and_retains_a_write_excluding_guard() {
    use sha2::{Digest, Sha256};
    let f = Fixture::new();
    let archive = f.file("archive-flush.bin", b"verified archive bytes");
    let expected = native::path_stamp(&archive).unwrap();
    let digest = Sha256::digest(b"verified archive bytes").into();
    let guard = cleanup::lock_and_flush_archive(&archive, &expected, digest, &AtomicBool::new(false)).unwrap();
    assert_eq!(native::stamp(&guard).unwrap(), expected);
    assert!(fs::write(&archive, b"unsafe replacement").is_err());
    assert!(fs::rename(&archive, f.path("renamed.bin")).is_err());
    drop(guard);

    // Matching file identity, length, and restored timestamps must not conceal
    // changed compressed bytes during the verification-to-flush lock handoff.
    fs::write(&archive, b"modified archive bytes").unwrap();
    let timestamp_guard = native::open(&archive, false, true).unwrap();
    native::set_times(&timestamp_guard, &expected).unwrap();
    drop(timestamp_guard);
    assert_eq!(native::path_stamp(&archive).unwrap(), expected);
    let issue = cleanup::lock_and_flush_archive(&archive, &expected, digest, &AtomicBool::new(false)).err().unwrap();
    assert!(issue.contains("Archive content changed"));
    assert_eq!(fs::read(&archive).unwrap(), b"modified archive bytes");
}

#[test]
fn archive_flush_failure_closes_cleanup_gate_for_new_and_reused_archives() {
    let f = Fixture::new(); let source = f.file("readonly-archive.txt", b"retain original");
    let request = item("readonly", &source, "Move to subfolder", "7z");
    let first = compress(request.clone());
    let mut reuse = request; reuse.settings.conflict_action = "Verify and reuse existing".into();
    let reused = compress(reuse);
    assert_eq!(first.archive, reused.archive);
    for verified in [first, reused] {
        let archive = verified.archive.clone();
        let mut permissions = fs::metadata(&archive).unwrap().permissions();
        permissions.set_readonly(true); fs::set_permissions(&archive, permissions.clone()).unwrap();
        let mut keep = verified.clone(); keep.plan.item.settings.original_action = "Keep originals".into();
        let can_keep = cleanup::prepare_all(&exe(), &[keep], &AtomicBool::new(false), &|_| quiet()).is_ok();
        let result = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet());
        permissions.set_readonly(false); fs::set_permissions(&archive, permissions).unwrap();
        assert!(can_keep);
        assert!(result.err().unwrap().contains("Cannot lock archive for flushing"));
        assert_eq!(fs::read(&source).unwrap(), b"retain original");
        assert!(!f.path("_Originals").exists());
    }
}

#[test]
fn cancellation_at_archive_flush_closes_gate_and_releases_archive_guard() {
    let f = Fixture::new(); let source = f.file("cancel-flush.txt", b"retain before flush");
    let verified = compress(item("cancel-flush", &source, "Move to subfolder", "7z"));
    let archive = verified.archive.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    let token = cancel.clone();
    let update: Status = Arc::new(move |_, _, message| {
        if message == "Flushing the verified archive before original cleanup" { token.store(true, Ordering::Release); }
    });
    let result = cleanup::prepare_all(&exe(), &[verified], &cancel, &|_| update.clone());
    assert!(result.err().unwrap().contains("Cancelled"));
    assert_eq!(fs::read(&source).unwrap(), b"retain before flush");
    assert!(!f.path("_Originals").exists());
    assert!(fs::OpenOptions::new().write(true).open(&archive).is_ok());
}

#[test]
fn cleanup_identity_lock_does_not_freeze_new_alternate_streams() {
    use std::{fs::OpenOptions, io::Write, os::windows::fs::OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE};

    let f = Fixture::new();
    let source = f.file("stream-race.txt", b"verified default stream");
    let guard = native::open(&source, true, false).unwrap();
    let identity = native::stamp(&guard).unwrap();
    native::streams(&source).unwrap();

    // Windows sharing modes apply per stream. A cooperating share-delete opener
    // can add unarchived data after the last stream check while this guard lives.
    let alternate = PathBuf::from(format!("{}:new-unarchived-data", source.display()));
    let mut writer = OpenOptions::new().write(true).create_new(true)
        .share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0 | FILE_SHARE_DELETE.0)
        .open(native::native_path(&alternate)).unwrap();
    writer.write_all(b"must not be permanently deleted").unwrap();
    writer.sync_all().unwrap();
    drop(writer);

    assert!(native::stamp(&guard).unwrap().identity(&identity));
    assert!(native::streams(&source).err().unwrap().contains("new-unarchived-data"));
    drop(guard);
    assert_eq!(fs::read(native::native_path(&alternate)).unwrap(), b"must not be permanently deleted");
    assert_eq!(fs::read(&source).unwrap(), b"verified default stream");
}

fn stored_zip(name: &[u8], content: &[u8], mode: u32) -> Vec<u8> {
    let mut crc = !0u32;
    for byte in content { crc ^= u32::from(*byte); for _ in 0..8 { crc = (crc >> 1) ^ (0xedb88320 & 0u32.wrapping_sub(crc & 1)); } }
    crc = !crc;
    let mut bytes = Vec::new();
    fn u16v(out: &mut Vec<u8>, value: u16) { out.extend(value.to_le_bytes()); }
    fn u32v(out: &mut Vec<u8>, value: u32) { out.extend(value.to_le_bytes()); }
    u32v(&mut bytes, 0x04034b50); for v in [20, 0x800, 0, 0, 0] { u16v(&mut bytes,v); }
    u32v(&mut bytes,crc); u32v(&mut bytes,content.len() as u32); u32v(&mut bytes,content.len() as u32); u16v(&mut bytes,name.len() as u16); u16v(&mut bytes,0); bytes.extend(name); bytes.extend(content);
    let offset = bytes.len() as u32;
    u32v(&mut bytes,0x02014b50); for v in [(3<<8)|20,20,0x800,0,0,0] { u16v(&mut bytes,v); }
    u32v(&mut bytes,crc); u32v(&mut bytes,content.len() as u32); u32v(&mut bytes,content.len() as u32);
    for v in [name.len() as u16,0,0,0,0] { u16v(&mut bytes,v); } u32v(&mut bytes,mode<<16); u32v(&mut bytes,0); bytes.extend(name);
    let length=bytes.len() as u32-offset;
    u32v(&mut bytes,0x06054b50); for v in [0,0,1,1] { u16v(&mut bytes,v); } u32v(&mut bytes,length); u32v(&mut bytes,offset); u16v(&mut bytes,0); bytes
}

#[test]
fn crafted_symlink_zip_and_wrong_format_cannot_be_reused() {
    let f = Fixture::new(); let source = f.file("link.txt", b"target");
    let mut request = item("link", &source, "Keep originals", "zip"); request.settings.conflict_action = "Verify and reuse existing".into();
    fs::create_dir(f.path("_Archives")).unwrap();
    fs::write(f.path("_Archives/link.txt.zip"),stored_zip(b"link.txt",b"target",0o120777)).unwrap();
    let result=execute::compress(&exe(),plan::prepare(vec![request]).unwrap().remove(0),&AtomicBool::new(false),quiet());
    assert!(result.err().unwrap().contains("link")); assert_eq!(fs::read(&source).unwrap(),b"target");
    fs::write(f.path("_Archives/link.txt.7z"),stored_zip(b"link.txt",b"target",0o100644)).unwrap();
    let mut request=item("format",&source,"Keep originals","7z");request.settings.conflict_action="Verify and reuse existing".into();
    assert!(execute::compress(&exe(),plan::prepare(vec![request]).unwrap().remove(0),&AtomicBool::new(false),quiet()).is_err());
    assert_eq!(fs::read(source).unwrap(),b"target");
}

#[test]
fn sanitized_control_character_entry_cannot_match_empty_file() {
    let f=Fixture::new(); let source=f.file("empty_.txt",b""); fs::create_dir(f.path("_Archives")).unwrap();
    fs::write(f.path("_Archives/empty_.txt.zip"),stored_zip(b"empty\n.txt",b"",0o100644)).unwrap();
    let mut request=item("empty",&source,"Keep originals","zip");request.settings.conflict_action="Verify and reuse existing".into();
    assert!(execute::compress(&exe(),plan::prepare(vec![request]).unwrap().remove(0),&AtomicBool::new(false),quiet()).is_err());
    assert!(source.exists());
    let folder=f.path("folder_");fs::create_dir(&folder).unwrap();
    fs::write(f.path("_Archives/folder_.zip"),stored_zip(b"folder\n/",b"",0o040755)).unwrap();
    let mut request=item("empty-folder",&folder,"Keep originals","zip");request.settings.conflict_action="Verify and reuse existing".into();
    assert!(execute::compress(&exe(),plan::prepare(vec![request]).unwrap().remove(0),&AtomicBool::new(false),quiet()).is_err());
    assert!(folder.is_dir());
}

#[test]
fn supported_methods_and_advanced_options_roundtrip() {
    let f=Fixture::new(); let source=f.file("options.txt",b"compression options verification");
    for (format,methods) in [
        ("7z",vec!["Automatic","LZMA2","LZMA","PPMd","BZip2","Deflate"]),
        ("zip",vec!["Automatic","Deflate","Deflate64","BZip2","LZMA","PPMd"])
    ] {
        for method in methods {
            let mut request=item(&format!("{format}-{method}"),&source,"Keep originals",format);
            request.settings.compression_options.method=method.into();
            request.settings.compression_options.threads="1".into();
            if method=="LZMA" || method=="LZMA2" { request.settings.compression_options.dictionary_size="1 MB".into();request.settings.compression_options.word_size="32".into(); }
            if method=="PPMd" { request.settings.compression_options.ppmd_memory="16 MB".into();request.settings.compression_options.ppmd_order="6".into(); }
            let plan=plan::prepare(vec![request]).unwrap().remove(0);
            let result=execute::compress(&exe(),plan,&AtomicBool::new(false),quiet());
            assert!(result.is_ok(),"{format}/{method}: {:?}",result.err());
        }
    }
}

#[test]
fn parallel_jobs_publish_distinct_archives_for_identical_destination_names() {
    let f = Fixture::new();
    for directory in ["left", "right", "archives"] { fs::create_dir(f.path(directory)).unwrap(); }
    let left = f.file("left\\shared.txt", b"left content");
    let right = f.file("right\\shared.txt", b"right content");
    let requests = [&left, &right].iter().enumerate().map(|(index, source)| {
        let mut request = item(&index.to_string(), source, "Keep originals", "7z");
        request.settings.archive_destination = Some(Destination::Custom { path: f.path("archives").to_str().unwrap().into() });
        request
    }).collect();
    let plans = plan::prepare(requests).unwrap();
    assert_eq!(plans[0].archive, plans[1].archive);
    let publish = Arc::new(std::sync::Barrier::new(2));
    let verified = std::thread::scope(|scope| {
        let workers: Vec<_> = plans.into_iter().map(|plan| {
            let publish = publish.clone();
            scope.spawn(move || {
                let update: Status = Arc::new(move |state, _, _| { if state == "publishing" { publish.wait(); } });
                execute::compress(&exe(), plan, &AtomicBool::new(false), update).unwrap()
            })
        }).collect();
        workers.into_iter().map(|worker| worker.join().unwrap()).collect::<Vec<_>>()
    });
    assert_ne!(verified[0].archive, verified[1].archive);
    assert_eq!(fs::read_dir(f.path("archives")).unwrap().count(), 2);
    let prepared = cleanup::prepare_all(&exe(), &verified, &AtomicBool::new(false), &|_| quiet()).unwrap();
    assert_eq!(prepared.len(), 2);
    assert_eq!(fs::read(left).unwrap(), b"left content");
    assert_eq!(fs::read(right).unwrap(), b"right content");
}

#[test]
fn competing_related_file_claims_are_unique_and_independent_of_queue_order() {
    let f = Fixture::new();
    let map = f.file("Map.ut3", b"map");
    let package = f.file("Map.upk", b"package");
    let content = f.file("Map_Content.upk", b"content");
    f.file("Map.ini", b"map settings");
    f.file("Map_Content.ini", b"content settings");
    f.file("Map_Content_extra.upk", b"extra content");
    let requests: Vec<_> = [("map", &map), ("package", &package), ("content", &content)].into_iter().map(|(id, path)| {
        let mut request = item(id, path, "Move to subfolder", "7z");
        request.settings.related_files = true;
        request
    }).collect();
    let plans = plan::prepare(requests.clone()).unwrap();
    let mut reversed = requests; reversed.reverse();
    let reverse_plans = plan::prepare(reversed).unwrap();
    for plan in &plans {
        let reversed = reverse_plans.iter().find(|other| other.item.id == plan.item.id).unwrap();
        assert_eq!(plan.roots, reversed.roots);
    }
    let map_plan = plans.iter().find(|p| p.item.id == "map").unwrap();
    assert!(map_plan.roots.contains(&f.path("Map.ini")));
    assert!(map_plan.roots.contains(&f.path("Map_Content_extra.upk")));
    assert!(!map_plan.roots.contains(&package));
    assert!(!map_plan.roots.contains(&content));
    let content_plan = plans.iter().find(|p| p.item.id == "content").unwrap();
    assert!(content_plan.roots.contains(&f.path("Map_Content.ini")));
    let roots: std::collections::HashSet<_> = plans.iter().flat_map(|p| &p.roots).collect();
    assert_eq!(roots.len(), 6);
    assert_eq!(plans.iter().map(|p| p.roots.len()).sum::<usize>(), roots.len());
    let verified: Vec<_> = plans.into_iter().map(|p| execute::compress(&exe(), p, &AtomicBool::new(false), quiet()).unwrap()).collect();
    let mut prepared = cleanup::prepare_all(&exe(), &verified, &AtomicBool::new(false), &|_| quiet()).unwrap();
    for entry in &mut prepared { cleanup::perform(entry, None, &quiet()).unwrap(); }
    assert_eq!(fs::read_dir(f.path("_Originals")).unwrap().count(), 6);
    assert!(!map.exists() && !package.exists() && !content.exists());
}

#[test]
fn cancellation_after_temporary_archive_creation_retains_source_and_removes_owned_temp() {
    let f = Fixture::new(); let source = f.file("cancel-created.txt", b"cancel after compression");
    let cancel = Arc::new(AtomicBool::new(false));
    let update_cancel = cancel.clone();
    let update: Status = Arc::new(move |state, _, message| {
        if state == "verifying" && message == "Verifying temporary archive" { update_cancel.store(true, Ordering::Release); }
    });
    let plan = plan::prepare(vec![item("cancel-created", &source, "Move to subfolder", "7z")]).unwrap().remove(0);
    let error = execute::compress(&exe(), plan, &cancel, update).err().unwrap();
    assert!(error.contains("Cancelled"));
    assert_eq!(fs::read(&source).unwrap(), b"cancel after compression");
    assert_eq!(fs::read_dir(f.path("_Archives")).unwrap().count(), 0);
    assert!(!f.path("_Originals").exists());
}

#[test]
fn cancellation_after_publication_closes_cleanup_gate_and_retains_verified_archive() {
    let f = Fixture::new(); let source = f.file("cancel-published.txt", b"cancel after publication");
    let cancel = Arc::new(AtomicBool::new(false));
    let update_cancel = cancel.clone();
    let update: Status = Arc::new(move |state, _, _| {
        if state == "verified" { update_cancel.store(true, Ordering::Release); }
    });
    let plan = plan::prepare(vec![item("cancel-published", &source, "Move to subfolder", "7z")]).unwrap().remove(0);
    let verified = execute::compress(&exe(), plan, &cancel, update).unwrap();
    assert!(verified.archive.exists());
    assert!(cleanup::prepare_all(&exe(), &[verified.clone()], &cancel, &|_| quiet()).is_err());
    assert_eq!(fs::read(&source).unwrap(), b"cancel after publication");
    assert!(!f.path("_Originals").exists());
    // A fresh, uncancelled verification remains possible; cancellation itself grants no authority.
    assert!(cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).is_ok());
}

#[test]
fn companion_move_destination_collision_retains_entire_source_group() {
    let f = Fixture::new(); let source = f.file("Collision.ut3", b"map original");
    let companion = f.file("Collision.ini", b"companion original");
    let mut request = item("collision", &source, "Move to subfolder", "7z"); request.settings.related_files = true;
    let verified = compress(request);
    fs::create_dir(f.path("_Originals")).unwrap();
    let occupied = f.file("_Originals\\Collision.ini", b"existing destination");
    let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
    assert!(cleanup::perform(&mut prepared[0], None, &quiet()).err().unwrap().contains("already exists"));
    assert_eq!(fs::read(source).unwrap(), b"map original");
    assert_eq!(fs::read(companion).unwrap(), b"companion original");
    assert_eq!(fs::read(occupied).unwrap(), b"existing destination");
    assert!(!f.path("_Originals/Collision.ut3").exists());
}

#[test]
fn forward_slashes_roundtrip_for_long_sources_and_custom_destinations() {
    let f = Fixture::new(); let mut directory = f.0.clone();
    for index in 0..4 {
        directory = directory.join(format!("{index}_{}", "long".repeat(18)));
        fs::create_dir(native::native_path(&directory)).unwrap();
    }
    let source = directory.join("slash source ü.txt");
    fs::write(native::native_path(&source), b"literal slash path content").unwrap();
    fs::create_dir(f.path("archives")).unwrap();
    let mut request = item("slashes", &source, "Keep originals", "7z");
    request.path = request.path.replace('\\', "/");
    assert_eq!(native::checked_path(&request.path).unwrap().to_str().unwrap(), request.path);
    request.settings.archive_destination = Some(Destination::Custom { path: f.path("archives").to_str().unwrap().replace('\\', "/") });
    let verified = compress(request);
    assert!(native::exists(&verified.archive).unwrap());
    assert_eq!(fs::read(native::native_path(&source)).unwrap(), b"literal slash path content");
    assert!(cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).is_ok());
}

#[test]
fn slash_normalization_preserves_unc_and_rejects_device_namespace_variants() {
    for text in ["//?/C:/unsafe", "//./C:/unsafe", "\\\\?/C:/unsafe", "//?/UNC/server/share/file", "\\\\.\\C:\\unsafe"] {
        assert!(native::checked_path(text).is_err(), "accepted device namespace: {text}");
    }
    let unc = "//server/share/folder/file.txt";
    assert_eq!(native::checked_path(unc).unwrap().to_str().unwrap(), unc);
    assert_eq!(native::native_path(Path::new(unc)).to_str().unwrap(), "\\\\?\\UNC\\server\\share\\folder\\file.txt");
    assert_eq!(native::native_path(Path::new("C:/folder/file.txt")).to_str().unwrap(), "\\\\?\\C:\\folder\\file.txt");
}

#[test]
fn ordinary_unix_zip_without_file_type_bits_can_be_reused() {
    // ZIP writers commonly record Unix permission bits without a POSIX type.
    let f = Fixture::new(); let source = f.file("permissions.txt", b"normal Unix ZIP entry");
    fs::create_dir(f.path("_Archives")).unwrap();
    fs::write(f.path("_Archives/permissions.txt.zip"), stored_zip(b"permissions.txt", b"normal Unix ZIP entry", 0o600)).unwrap();
    let mut request = item("permission-only", &source, "Keep originals", "zip");
    request.settings.conflict_action = "Verify and reuse existing".into();
    let result = execute::compress(&exe(), plan::prepare(vec![request]).unwrap().remove(0), &AtomicBool::new(false), quiet());
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(fs::read(source).unwrap(), b"normal Unix ZIP entry");
}

#[test]
fn numeric_dos_attribute_bits_do_not_change_an_archive_file_into_a_directory() {
    let f = Fixture::new(); let source = f.file("numeric.txt", b"ordinary file with metadata");
    fs::create_dir(f.path("_Archives")).unwrap();
    let name = b"numeric.txt"; let content = b"ordinary file with metadata";
    let mut archive = stored_zip(name, content, 0);
    let central = 30 + name.len() + content.len();
    archive[central + 5] = 0; // FAT host: external attributes are DOS flags.
    archive[central + 38..central + 42].copy_from_slice(&0x0d000000u32.to_le_bytes());
    fs::write(f.path("_Archives/numeric.txt.zip"), archive).unwrap();
    let mut request = item("numeric", &source, "Keep originals", "zip");
    request.settings.conflict_action = "Verify and reuse existing".into();
    let result = execute::compress(&exe(), plan::prepare(vec![request]).unwrap().remove(0), &AtomicBool::new(false), quiet());
    assert!(result.is_ok(), "{:?}", result.err());
    assert_eq!(fs::read(source).unwrap(), content);
}

#[test]
fn distinct_sources_can_reuse_one_archive_and_move_after_the_full_gate() {
    for first_action in ["Move to subfolder", "Keep originals"] {
        let f = Fixture::new();
        for directory in ["left", "right", "archives"] { fs::create_dir(f.path(directory)).unwrap(); }
        let left = f.file("left/shared.txt", b"identical verified source content");
        let right = f.file("right/shared.txt", b"identical verified source content");
        let stamp = native::path_stamp(&left).unwrap();
        native::set_times(&native::open(&right, false, true).unwrap(), &stamp).unwrap();
        let requests: Vec<_> = [(&left, "left"), (&right, "right")].into_iter().map(|(source, id)| {
            let mut request = item(id, source, if id == "left" { first_action } else { "Move to subfolder" }, "7z");
            request.settings.conflict_action = "Verify and reuse existing".into();
            request.settings.archive_destination = Some(Destination::Custom { path: f.path("archives").to_str().unwrap().into() });
            request
        }).collect();
        let verified: Vec<_> = plan::prepare(requests).unwrap().into_iter().map(|plan| {
            execute::compress(&exe(), plan, &AtomicBool::new(false), quiet()).unwrap()
        }).collect();
        assert_eq!(verified[0].archive, verified[1].archive);
        assert!(!verified[0].reused && verified[1].reused);
        let archive = verified[0].archive.clone();
        let mut prepared = cleanup::prepare_all(&exe(), &verified, &AtomicBool::new(false), &|_| quiet()).unwrap();
        assert!(fs::write(&archive, b"must stay locked").is_err());
        for entry in &mut prepared { cleanup::perform(entry, None, &quiet()).unwrap(); }
        assert!(!right.exists());
        let retained_left = if first_action == "Keep originals" { left } else { f.path("left/_Originals/shared.txt") };
        assert_eq!(fs::read(retained_left).unwrap(), b"identical verified source content");
        assert_eq!(fs::read(f.path("right/_Originals/shared.txt")).unwrap(), b"identical verified source content");
        assert_eq!(fs::read_dir(f.path("archives")).unwrap().count(), 1);
    }
}

#[test]
fn hard_linked_archive_paths_share_one_flush_guard_before_original_moves() {
    for first_action in ["Move to subfolder", "Keep originals"] {
        let f = Fixture::new();
        for directory in ["left", "right", "archives-left", "archives-right"] { fs::create_dir(f.path(directory)).unwrap(); }
        let left = f.file("left/shared.txt", b"identical verified source content");
        let right = f.file("right/shared.txt", b"identical verified source content");
        let stamp = native::path_stamp(&left).unwrap();
        native::set_times(&native::open(&right, false, true).unwrap(), &stamp).unwrap();
        let requests: Vec<_> = [(&left, "left", "archives-left"), (&right, "right", "archives-right")].into_iter().map(|(source, id, destination)| {
            let mut request = item(id, source, if id == "left" { first_action } else { "Move to subfolder" }, "7z");
            request.settings.conflict_action = "Verify and reuse existing".into();
            request.settings.archive_destination = Some(Destination::Custom { path: f.path(destination).to_str().unwrap().into() });
            request
        }).collect();
        let mut plans = plan::prepare(requests).unwrap().into_iter();
        let first = execute::compress(&exe(), plans.next().unwrap(), &AtomicBool::new(false), quiet()).unwrap();
        let second_plan = plans.next().unwrap();
        fs::hard_link(native::native_path(&first.archive), native::native_path(&second_plan.archive)).unwrap();
        let second = execute::compress(&exe(), second_plan, &AtomicBool::new(false), quiet()).unwrap();
        assert_ne!(first.archive, second.archive);
        assert_eq!(first.archive_stamp, second.archive_stamp);
        assert!(!first.reused && second.reused);
        let archives = [first.archive.clone(), second.archive.clone()];
        let mut prepared = cleanup::prepare_all(&exe(), &[first, second], &AtomicBool::new(false), &|_| quiet()).unwrap();
        for archive in &archives {
            assert!(fs::write(archive, b"must stay locked").is_err());
            assert!(fs::rename(archive, f.path("renamed.7z")).is_err());
        }
        for entry in &mut prepared { cleanup::perform(entry, None, &quiet()).unwrap(); }
        let retained_left = if first_action == "Keep originals" { left } else { f.path("left/_Originals/shared.txt") };
        assert_eq!(fs::read(retained_left).unwrap(), b"identical verified source content");
        assert!(!right.exists());
        assert_eq!(fs::read(f.path("right/_Originals/shared.txt")).unwrap(), b"identical verified source content");
    }
}

#[test]
fn concurrent_shared_archive_reuse_keeps_verification_readers_compatible() {
    let f = Fixture::new();
    for directory in ["left", "right", "archives"] { fs::create_dir(f.path(directory)).unwrap(); }
    let left = f.file("left/shared.txt", b"concurrent shared archive verification");
    let right = f.file("right/shared.txt", b"concurrent shared archive verification");
    let stamp = native::path_stamp(&left).unwrap();
    native::set_times(&native::open(&right, false, true).unwrap(), &stamp).unwrap();
    let requests: Vec<_> = [(&left, "left"), (&right, "right")].into_iter().map(|(source, id)| {
        let mut request = item(id, source, "Move to subfolder", "7z");
        request.settings.conflict_action = "Verify and reuse existing".into();
        request.settings.archive_destination = Some(Destination::Custom { path: f.path("archives").to_str().unwrap().into() });
        request
    }).collect();
    let plans = plan::prepare(requests).unwrap();
    execute::compress(&exe(), plans[0].clone(), &AtomicBool::new(false), quiet()).unwrap();
    let (ready, waiting) = std::sync::mpsc::channel();
    let (release, resume) = std::sync::mpsc::channel();
    let resume = Mutex::new(resume);
    let verified = std::thread::scope(|scope| {
        // Retain the second verifier's archive reader until the first job has
        // finished. Both source dates already match the verified archive.
        let holder = scope.spawn(|| {
            let update: Status = Arc::new(move |state, progress, message| {
                if state == "verifying" && progress == Some(100) && message == "Verifying archive entries and extracted SHA-256" {
                    ready.send(()).unwrap();
                    resume.lock().unwrap().recv_timeout(std::time::Duration::from_secs(30)).unwrap();
                }
            });
            execute::compress(&exe(), plans[1].clone(), &AtomicBool::new(false), update)
        });
        waiting.recv_timeout(std::time::Duration::from_secs(30)).unwrap();
        let first = execute::compress(&exe(), plans[0].clone(), &AtomicBool::new(false), quiet());
        release.send(()).unwrap();
        let second = holder.join().unwrap();
        vec![first.unwrap(), second.unwrap()]
    });
    assert!(verified.iter().all(|item| item.reused));
    assert_eq!(verified[0].archive_stamp, verified[1].archive_stamp);
    let mut prepared = cleanup::prepare_all(&exe(), &verified, &AtomicBool::new(false), &|_| quiet()).unwrap();
    for entry in &mut prepared { cleanup::perform(entry, None, &quiet()).unwrap(); }
    assert!(!left.exists() && !right.exists());
    for directory in ["left", "right"] {
        assert_eq!(fs::read(f.path(&format!("{directory}/_Originals/shared.txt"))).unwrap(), b"concurrent shared archive verification");
    }
}

#[test]
fn shared_archive_with_conflicting_source_dates_closes_the_entire_cleanup_gate() {
    let f = Fixture::new();
    for directory in ["left", "right", "archives"] { fs::create_dir(f.path(directory)).unwrap(); }
    let left = f.file("left/shared.txt", b"identical source content with distinct dates");
    let right = f.file("right/shared.txt", b"identical source content with distinct dates");
    let mut right_dates = native::path_stamp(&left).unwrap();
    right_dates.created += 100_000_000;
    right_dates.modified += 200_000_000;
    native::set_times(&native::open(&right, false, true).unwrap(), &right_dates).unwrap();
    let requests = [(&left, "left"), (&right, "right")].into_iter().map(|(source, id)| {
        let mut request = item(id, source, "Move to subfolder", "7z");
        request.settings.conflict_action = "Verify and reuse existing".into();
        request.settings.archive_destination = Some(Destination::Custom { path: f.path("archives").to_str().unwrap().into() });
        request
    }).collect();
    let verified: Vec<_> = plan::prepare(requests).unwrap().into_iter().map(|plan| {
        execute::compress(&exe(), plan, &AtomicBool::new(false), quiet()).unwrap()
    }).collect();
    assert_eq!(verified[0].archive, verified[1].archive);
    assert_ne!(verified[0].archive_stamp, verified[1].archive_stamp);
    // One file cannot simultaneously preserve two different source dates.
    // Metadata changed after the first verification, so no source may be moved.
    let error = cleanup::prepare_all(&exe(), &verified, &AtomicBool::new(false), &|_| quiet()).err().unwrap();
    assert!(error.contains("Archive changed since verification"));
    assert_eq!(fs::read(&left).unwrap(), b"identical source content with distinct dates");
    assert_eq!(fs::read(&right).unwrap(), b"identical source content with distinct dates");
    assert!(!f.path("left/_Originals").exists());
    assert!(!f.path("right/_Originals").exists());
    assert_eq!(native::path_stamp(&verified[1].archive).unwrap(), verified[1].archive_stamp);
}

#[test]
fn archive_alias_replacement_during_flush_handoff_is_rejected() {
    use sha2::{Digest, Sha256};
    let f = Fixture::new();
    let content = b"verified archive bytes";
    let archive = f.file("archive.bin", content);
    let alias = f.path("alias.bin");
    fs::hard_link(&archive, &alias).unwrap();
    let expected = native::path_stamp(&archive).unwrap();
    let flush = cleanup::lock_and_flush_archive(&archive, &expected, Sha256::digest(content).into(), &AtomicBool::new(false)).unwrap();
    // A flush handle reached through the other link does not retain this name.
    fs::rename(&alias, f.path("retained-link.bin")).unwrap();
    fs::write(&alias, content).unwrap();
    native::set_times(&native::open(&alias, false, true).unwrap(), &expected).unwrap();
    assert_ne!(native::path_stamp(&alias).unwrap(), expected);
    let issue = native::open_archive_alias_guard(&alias, &flush).err().unwrap();
    assert!(issue.contains("Shared archive path changed"));
    assert_eq!(native::stamp(&flush).unwrap(), expected);
    assert_eq!(fs::read(&archive).unwrap(), content);
    assert_eq!(fs::read(f.path("retained-link.bin")).unwrap(), content);
}

#[test]
fn cleanup_guards_retain_source_names_and_still_allow_owned_moves() {
    for directory in [false, true] {
        let f = Fixture::new();
        let source = if directory {
            fs::create_dir(f.path("source")).unwrap();
            f.file("source/child.txt", b"original child retained by its own guard");
            f.path("source")
        } else { f.file("source.txt", b"original retained by its own guard") };
        let verified = compress(item("source", &source, "Move to subfolder", "7z"));
        let mut prepared = cleanup::prepare_all(&exe(), &[verified], &AtomicBool::new(false), &|_| quiet()).unwrap();
        if directory {
            assert!(fs::rename(source.join("child.txt"), source.join("renamed.txt")).is_err(), "a competing rename crossed the cleanup child guard");
        }
        assert!(fs::rename(&source, f.path("competing-name")).is_err(), "a competing rename crossed the cleanup source guard");
        cleanup::perform(&mut prepared[0], None, &quiet()).unwrap();
        assert!(!source.exists());
        let destination = f.path("_Originals").join(source.file_name().unwrap());
        let retained = if directory { destination.join("child.txt") } else { destination };
        assert!(retained.is_file());
    }
}
