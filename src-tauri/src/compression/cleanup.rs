//! Cleanup authority exists only in memory after this process verified a complete run.
use std::{collections::{BTreeMap, HashSet}, fs::{self, File}, path::{Path, PathBuf}, sync::atomic::AtomicBool};
use super::{execute::{self, Status, Verified}, model::CleanupOutcome, native, plan, process, recycle, recovery, verify};

pub struct Prepared { pub verified: Verified, pub sources: Vec<Option<File>>, pub retry_safe: bool, pub outcomes: Vec<CleanupOutcome>, source_issue: Option<String>, in_flight: Option<(PathBuf, Option<String>)>, _archive: File, _archive_flush: Option<File>, _ancestors: Vec<File>, #[cfg(test)] pub recycled_receipts: Vec<recycle::Receipt> }

/// Reacquire write access only after verification has finished. Compare archive
/// bytes too: a writer in the handoff gap could preserve its identity and times.
pub(super) fn lock_and_flush_archive(path: &Path, expected: &native::Stamp, digest: [u8; 32], cancel: &AtomicBool) -> Result<File, String> {
    process::cancelled(cancel)?;
    let mut guard = native::open_archive_flush_guard(path)?;
    if native::stamp(&guard)? != *expected { return Err("Archive changed while acquiring its flush lock; all originals retained.".into()); }
    if process::hash(&mut guard, expected.length, cancel, &|_| {})? != digest || native::stamp(&guard)? != *expected {
        return Err("Archive content changed while acquiring its flush lock; all originals retained.".into());
    }
    guard.sync_all().map_err(|e| format!("Cannot flush verified archive to its storage device: {e}; all originals retained."))?;
    if native::stamp(&guard)? != *expected { return Err("Archive changed during its final flush; all originals retained.".into()); }
    process::cancelled(cancel)?;
    Ok(guard)
}

/// Finish every recheck and acquire all guards before performing the first original action.
pub fn prepare_all(exe: &Path, originals: &[Verified], cancel: &AtomicBool, status: &dyn Fn(&str) -> Status) -> Result<Vec<Prepared>, String> {
    struct Pending { verified: Verified, sources: Vec<Option<File>>, source_issue: Option<String>, archive: Option<File>, archive_flush: Option<File>, ancestors: Vec<File> }
    let mut pending = Vec::new();
    let mut archive_groups: BTreeMap<(u32, u64), Vec<usize>> = BTreeMap::new();
    for previous in originals {
        process::cancelled(cancel)?;
        let update = status(&previous.plan.item.id);
        update("verifying", Some(0), "Rechecking source and archive before the batch cleanup gate");
        // The verified manifest is immutable cleanup authority. In particular,
        // never replace its SHA-256 with bytes observed during a later cleanup.
        let current = previous.clone();
        let moving = current.plan.item.settings.original_action.starts_with("Move");
        let mut ancestors = Vec::new();
        let archive_parent = current.archive.parent().ok_or("Archive parent missing.")?;
        for base in [archive_parent] {
            for ancestor in base.ancestors() { if !ancestor.as_os_str().is_empty() { ancestors.push(native::open(ancestor, false, false)?); } }
        }
        let empty_sources = || (0..current.plan.entries.len()).map(|_| None).collect::<Vec<_>>();
        let (sources, source_issue) = if moving {
            // An unsafe move retains that item's entire tree, but is not an
            // archive verification failure and cannot close other file actions.
            match (|| {
                for ancestor in current.plan.parent.ancestors().filter(|p| !p.as_os_str().is_empty()) { ancestors.push(native::open(ancestor, false, false)?); }
                execute::lock_and_hash(&mut current.plan.clone(), true, cancel, &update)
            })() { Ok(sources) => (sources, None), Err(issue) => { process::cancelled(cancel)?; (empty_sources(), Some(issue)) } }
        } else { (empty_sources(), None) };
        let archive_guard = native::open(&current.archive, false, false)?;
        if native::stamp(&archive_guard)? != previous.archive_stamp { return Err("Archive changed since verification; all originals retained.".into()); }
        let progress_update = update.clone();
        let checked = verify::archive(exe, archive_parent, &current.archive, &current.plan.entries, cancel, std::sync::Arc::new(move |p| progress_update("verifying", Some(p), "Rechecking extracted SHA-256 before cleanup")))?;
        if checked != previous.archive_stamp { return Err("Archive identity changed before cleanup; all originals retained.".into()); }
        archive_groups.entry((checked.volume, checked.index)).or_default().push(pending.len());
        pending.push(Pending { verified: current, sources, source_issue, archive: Some(archive_guard), archive_flush: None, ancestors });
    }
    process::cancelled(cancel)?;
    // Finish every CLI verification before acquiring any GENERIC_WRITE flush
    // guard: a later verification reader would conflict with that guard when
    // distinct sources reuse the same archive. Group by file identity so aliases
    // and hard links release all incompatible readers together.
    for indexes in archive_groups.values() {
        if indexes.iter().all(|&index| pending[index].verified.plan.item.settings.original_action == "Keep originals") { continue; }
        let first = indexes[0];
        let expected = pending[first].verified.archive_stamp.clone();
        for &index in indexes {
            let item = &pending[index];
            if item.verified.archive_stamp != expected || native::stamp(item.archive.as_ref().ok_or("Archive verification guard missing.")?)? != expected || native::stamp(&native::inspect(&item.verified.archive)?)? != expected {
                return Err("Shared archive identity changed before its final flush; all originals retained.".into());
            }
            status(&item.verified.plan.item.id)("verifying", Some(100), "Flushing the verified archive before original cleanup");
        }
        let digest = process::hash(pending[first].archive.as_mut().ok_or("Archive verification guard missing.")?, expected.length, cancel, &|_| {})?;
        if native::stamp(pending[first].archive.as_ref().ok_or("Archive verification guard missing.")?)? != expected { return Err("Archive changed before its final flush; all originals retained.".into()); }
        // Release every read guard for this file, then bridge the handoff with
        // the compressed SHA-256. Keep the resulting write-excluding handle
        // together with a compatible path guard opened through each alias.
        for &index in indexes { pending[index].archive.take(); }
        let guard = lock_and_flush_archive(&pending[first].verified.archive, &expected, digest, cancel)?;
        // A handle opened through one hard-link name does not freeze all other
        // names. Reacquire each binding and check it still names the same file.
        for &index in indexes {
            process::cancelled(cancel)?;
            pending[index].archive = Some(native::open_archive_alias_guard(&pending[index].verified.archive, &guard)?);
            pending[index].archive_flush = Some(guard.try_clone().map_err(|e| format!("Cannot retain the shared archive flush guard: {e}; all originals retained."))?);
        }
    }
    // Moves still require a complete unchanged tree. Recycling separately checks
    // only recorded files, so new/changed children cannot block eligible peers.
    let mut prepared = Vec::with_capacity(pending.len());
    for mut item in pending {
        if item.verified.plan.item.settings.original_action.starts_with("Move") && item.source_issue.is_none() {
            if let Err(issue) = plan::unchanged_cancellable(&item.verified.plan, cancel) { process::cancelled(cancel)?; item.source_issue = Some(issue); }
        }
        status(&item.verified.plan.item.id)("verified", Some(100), "Passed the batch cleanup gate");
        prepared.push(Prepared { verified: item.verified, sources: item.sources, retry_safe: true, outcomes: Vec::new(), source_issue: item.source_issue, in_flight: None, _archive: item.archive.ok_or("Archive verification guard missing.")?, _archive_flush: item.archive_flush, _ancestors: item.ancestors, #[cfg(test)] recycled_receipts: Vec::new() });
    }
    process::cancelled(cancel)?;
    Ok(prepared)
}

fn source_index(prepared: &Prepared, path: &Path) -> Result<usize, String> { prepared.verified.plan.entries.iter().position(|e| e.path == path).ok_or_else(|| "Source identity is unavailable.".into()) }
fn same_source(prepared: &Prepared, index: usize) -> Result<(), String> {
    let entry = &prepared.verified.plan.entries[index];
    let guard = prepared.sources[index].as_ref().ok_or("Source is already absent or was handled earlier.")?;
    if native::stamp(guard)? != entry.stamp || native::stamp(&native::inspect(&entry.path)?)? != entry.stamp { return Err(format!("Original changed before cleanup: {}; original retained.", entry.path.display())); }
    native::streams(&entry.path)
}

fn move_originals(prepared: &mut Prepared) -> Result<String, String> {
    let plan = &prepared.verified.plan;
    let folder = plan.parent.join(plan.item.settings.originals_subfolder.as_deref().unwrap_or("_UNCOMPRESSED"));
    native::ensure_directory(&folder)?;
    let _destination_guard = native::open(&folder, false, false)?;
    let destinations: Vec<PathBuf> = plan.roots.iter().map(|root| folder.join(root.file_name().unwrap_or_default())).collect();
    for target in &destinations { if native::exists(target)? { return Err(format!("Original destination already exists: {}; retained originals.", target.display())); } }
    plan::unchanged(plan)?;
    let mut moved = Vec::new();
    for (root, destination) in prepared.verified.plan.roots.clone().iter().zip(destinations) {
        let index = source_index(prepared, root)?;
        same_source(prepared, index)?;
        let directory = prepared.verified.plan.entries[index].stamp.directory;
        if directory {
            // Windows refuses a directory rename with open descendants. A move retains their
            // complete content (including new streams); close them and verify again at the target.
            for (child, entry) in prepared.verified.plan.entries.iter().enumerate() {
                if child != index && plan::nested(&entry.path, root) { prepared.sources[child].take(); }
            }
        }
        native::rename_handle(prepared.sources[index].as_ref().ok_or("Source lock missing.")?, &destination).map_err(|e| format!("{e} Originals already relocated: {}", moved.join(", ")))?;
        let actual = native::stamp(&native::inspect(&destination)?)?;
        if actual != prepared.verified.plan.entries[index].stamp { return Err(format!("Original was moved to {} but its metadata changed; review it manually.", destination.display())); }
        if directory {
            prepared.sources[index].take();
            let mut relocated = prepared.verified.plan.clone();
            relocated.parent = folder.clone(); relocated.roots = vec![destination.clone()];
            relocated.entries.retain(|entry| plan::nested(&entry.path, root));
            for entry in &mut relocated.entries { entry.path = folder.join(entry.name.replace('/', "\\")); }
            let quiet: Status = std::sync::Arc::new(|_,_,_| {});
            execute::lock_and_hash(&mut relocated, false, &AtomicBool::new(false), &quiet).map_err(|e| format!("Original folder was moved intact to {} and retained there, but its post-move verification failed: {e}", destination.display()))?;
        }
        moved.push(destination.display().to_string());
    }
    Ok(format!("Verified originals moved to {}", folder.display()))
}

#[cfg(test)]
pub fn perform(prepared: &mut Prepared, forced_action: Option<&str>, update: &Status) -> Result<String, String> {
    perform_reporting(prepared, forced_action, update, &|_| {})
}

pub fn perform_reporting(prepared: &mut Prepared, forced_action: Option<&str>, update: &Status, report: &dyn Fn(&[CleanupOutcome])) -> Result<String, String> {
    let action = forced_action.unwrap_or(&prepared.verified.plan.item.settings.original_action).to_owned();
    if action == "Keep originals" { return Ok("Originals kept as requested.".into()); }
    if native::stamp(&prepared._archive)? != prepared.verified.archive_stamp { return Err("Archive changed before cleanup; original retained.".into()); }
    update("cleaning", Some(0), "Applying the confirmed original-file action");
    if action.starts_with("Move") {
        if let Some(issue) = &prepared.source_issue { return Err(format!("Move not attempted; this item's originals were retained: {issue}")); }
        move_originals(prepared)
    }
    else if action == "Recycle Bin" || action == "recycle" { recycle_originals(prepared, update, report) }
    else if action == "delete" { Err("Permanent deletion is unavailable: Windows permits new unarchived alternate streams during a default-stream lock. All originals were retained. Choose Keep originals or Move to subfolder.".into()) }
    else { Err("Unknown cleanup action; original retained.".into()) }
}

fn outcome(path: &Path, state: &str, message: impl Into<String>, recovery_id: Option<String>) -> CleanupOutcome {
    CleanupOutcome { path: path.to_string_lossy().into_owned(), state: state.into(), message: message.into(), recovery_id }
}

/// Lock each path component from the volume/share downwards. A recorded folder
/// may gain new children (and timestamps), but must still be that same folder.
/// Keep these handles until the member has been captured and handed to Shell.
fn directory_identities(plan: &plan::Plan) -> BTreeMap<String, native::Stamp> {
    plan.entries.iter().filter(|entry| entry.stamp.directory).map(|entry| (plan::key(&entry.path), entry.stamp.clone())).collect()
}

fn member_ancestors(directories: &BTreeMap<String, native::Stamp>, path: &Path) -> Result<Vec<File>, String> {
    let mut guards = Vec::new();
    for ancestor in path.ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()).collect::<Vec<_>>().into_iter().rev() {
        let guard = native::open(ancestor, false, false)?;
        let actual = native::stamp(&guard)?;
        if !actual.directory { return Err(format!("Unsafe ancestor is no longer a directory: {}", ancestor.display())); }
        if let Some(expected) = directories.get(&plan::key(ancestor)) {
            if !actual.identity(expected) {
                return Err(format!("Ancestor folder identity or type changed: {}; member retained.", ancestor.display()));
            }
        }
        guards.push(guard);
    }
    Ok(guards)
}

/// This check is independent for each immutable manifest file. No current
/// directory inventory, new member, or failed peer can grant cleanup authority.
fn eligible_member(directories: &BTreeMap<String, native::Stamp>, entry: &plan::Entry) -> Result<(File, Vec<File>), String> {
    if entry.stamp.directory { return Err("Folder shells are retained; recursive folder recycling is never used.".into()); }
    let ancestors = member_ancestors(directories, &entry.path)?;
    let mut guard = native::open(&entry.path, true, false)?;
    let actual = native::stamp(&guard)?;
    if actual.directory || !guard.metadata().map_err(|e| format!("Cannot identify source type: {e}"))?.is_file() { return Err("Source is no longer an ordinary file; retained.".into()); }
    if actual != entry.stamp || native::stamp(&native::inspect(&entry.path)?)? != entry.stamp {
        return Err("Source identity, size, type, or timestamps changed; retained.".into());
    }
    native::streams(&entry.path)?;
    let expected = entry.hash.ok_or("The immutable verified SHA-256 is unavailable; retained.")?;
    if process::hash(&mut guard, entry.stamp.length, &AtomicBool::new(false), &|_| {})? != expected {
        return Err("Source SHA-256 changed from the immutable verified manifest; retained.".into());
    }
    native::streams(&entry.path)?;
    if native::stamp(&guard)? != entry.stamp || native::stamp(&native::inspect(&entry.path)?)? != entry.stamp { return Err("Source changed during its eligibility check; retained.".into()); }
    Ok((guard, ancestors))
}

/// Report additions without hashing or operating on them. Descend only through
/// checked, locked ordinary folders, and never follow an unsafe reparse point.
fn additions(plan: &plan::Plan, recorded_directories: &BTreeMap<String, native::Stamp>) -> (Vec<CleanupOutcome>, Vec<String>) {
    enum Work { Visit(PathBuf), Leave }
    let expected = plan.entries.iter().map(|entry| plan::key(&entry.path)).collect::<HashSet<_>>();
    let mut outcomes = Vec::new();
    let mut notes = Vec::new();
    let mut scheduled = 0usize;
    for root in plan.roots.iter().filter(|root| recorded_directories.contains_key(&plan::key(root))) {
        let _ancestors = match member_ancestors(recorded_directories, root) { Ok(guards) => guards, Err(issue) => { notes.push(format!("New-file inspection incomplete under {}: {issue}", root.display())); continue; } };
        let mut pending = vec![Work::Visit(root.clone())];
        let mut directories = Vec::new();
        while let Some(work) = pending.pop() {
            let path = match work { Work::Leave => { directories.pop(); continue; }, Work::Visit(path) => path };
            if scheduled >= plan::MAX_ENTRIES { notes.push("New-file inspection reached the 100,000-entry limit; uninspected content was retained.".into()); break; }
            scheduled += 1;
            let key = plan::key(&path);
            // Existing manifest files are checked exactly once in the action
            // loop; addition reporting neither reads nor waits on those files.
            if expected.contains(&key) && !recorded_directories.contains_key(&key) { continue; }
            let guard = match native::open(&path, false, false) {
                Ok(guard) => guard,
                Err(issue) => { if !expected.contains(&plan::key(&path)) { notes.push(format!("Unarchived path retained without inspection: {}: {issue}", path.display())); } continue; }
            };
            let stamp = match native::stamp(&guard) { Ok(stamp) => stamp, Err(issue) => { notes.push(issue); continue; } };
            if !stamp.directory {
                if !expected.contains(&plan::key(&path)) { outcomes.push(outcome(&path, "retained", "New file is absent from the immutable verified manifest; retained.", None)); }
                continue;
            }
            if let Some(recorded) = recorded_directories.get(&key) {
                if !stamp.identity(recorded) { continue; }
            }
            let children = match fs::read_dir(native::native_path(&path)) {
                Ok(children) => children,
                Err(issue) => { notes.push(format!("New-file inspection incomplete at {}: {issue}", path.display())); continue; }
            };
            let mut paths = Vec::new();
            for child in children {
                if scheduled.saturating_add(paths.len()) >= plan::MAX_ENTRIES { notes.push("New-file inspection reached the 100,000-entry limit; uninspected content was retained.".into()); break; }
                match child { Ok(child) => paths.push(path.join(child.file_name())), Err(issue) => notes.push(format!("New-file inspection incomplete at {}: {issue}", path.display())) }
            }
            paths.sort(); directories.push(guard); pending.push(Work::Leave);
            pending.extend(paths.into_iter().rev().map(Work::Visit));
        }
    }
    (outcomes, notes)
}

pub fn interrupted(prepared: &mut Prepared, attempted: bool) {
    prepared.retry_safe = false;
    let moving = prepared.verified.plan.item.settings.original_action.starts_with("Move") && attempted;
    let mut reported = prepared.outcomes.iter().map(|outcome| plan::key(Path::new(&outcome.path))).collect::<HashSet<_>>();
    for entry in prepared.verified.plan.entries.iter().filter(|entry| !entry.stamp.directory) {
        if !reported.insert(plan::key(&entry.path)) { continue; }
        let current = prepared.in_flight.as_ref().filter(|(path, _)| *path == entry.path);
        let uncertain = current.is_some() || moving;
        let message = if moving {
            let plan = &prepared.verified.plan;
            let destination = plan.parent.join(plan.item.settings.originals_subfolder.as_deref().unwrap_or("_UNCOMPRESSED")).join(entry.name.replace('/', "\\"));
            format!("Move was interrupted. Review the original path {}, possible move destination {}, and verified archive {} before taking further action.", entry.path.display(), destination.display(), prepared.verified.archive.display())
        } else if uncertain { "Cleanup worker stopped during this member's capture; review Recovery and the recorded original/staging paths before taking further action.".into() }
        else { "Cleanup stopped before this file was attempted; retained.".into() };
        prepared.outcomes.push(outcome(&entry.path, if uncertain { "recovery-needed" } else { "retained" }, message, current.and_then(|(_, id)| id.clone())));
    }
}

fn recycle_originals(prepared: &mut Prepared, update: &Status, report: &dyn Fn(&[CleanupOutcome])) -> Result<String, String> {
    // A member outcome is never replayed using this Prepared authority, even if
    // every candidate was retained. A new user action must reverify all archives.
    if !prepared.retry_safe || !prepared.outcomes.is_empty() { return Err("This cleanup attempt was already consumed; verify the complete queue again.".into()); }
    prepared.retry_safe = false;
    let entries = prepared.verified.plan.entries.iter().filter(|entry| !entry.stamp.directory).cloned().collect::<Vec<_>>();
    let directories = directory_identities(&prepared.verified.plan);
    let (new_files, notes) = additions(&prepared.verified.plan, &directories);
    prepared.outcomes.extend(new_files);
    report(&prepared.outcomes);
    let mut manifest = None;
    for (index, entry) in entries.iter().enumerate() {
        update("cleaning", Some(((index * 100) / entries.len().max(1)) as u8), &format!("Checking archived file {}", entry.path.display()));
        let archive_valid = native::stamp(&prepared._archive).map(|stamp| stamp == prepared.verified.archive_stamp).unwrap_or(false);
        if !archive_valid {
            prepared.outcomes.push(outcome(&entry.path, "retained", "Verified archive guard changed; original retained.", None));
            report(&prepared.outcomes);
            continue;
        }
        let (guard, _ancestors) = match eligible_member(&directories, entry) {
            Ok(eligible) => eligible,
            Err(issue) => { prepared.outcomes.push(outcome(&entry.path, "retained", issue, None)); report(&prepared.outcomes); continue; }
        };
        let reservation = manifest.get_or_insert_with(|| recovery::prepare_manifest(&prepared.verified));
        let reservation = match reservation {
            Ok(reservation) => reservation,
            Err(issue) => { prepared.outcomes.push(outcome(&entry.path, "failed", issue.clone(), None)); report(&prepared.outcomes); continue; }
        };
        prepared.in_flight = Some((entry.path.clone(), None));
        let capture = match recovery::capture_prepared(entry, guard, &prepared.verified, reservation) {
            Ok(capture) => capture,
            Err(issue) => {
                let state = if issue.recovery_id.is_some() { "recovery-needed" } else { "failed" };
                prepared.outcomes.push(outcome(&entry.path, state, issue.message, issue.recovery_id));
                prepared.in_flight = None;
                report(&prepared.outcomes);
                continue;
            }
        };
        let recovery_id = capture.id.clone();
        prepared.in_flight = Some((entry.path.clone(), Some(recovery_id.clone())));
        match recycle::captured(capture) {
            Ok(receipt) => {
                let recovery_id = receipt.recovery_id.clone().unwrap_or(recovery_id);
                prepared.outcomes.push(outcome(&entry.path, "recycled", "Verified archived file sent to the Windows Recycle Bin. Windows Restore returns it to staging; then refresh Recovery and restore its original location.", Some(recovery_id)));
                #[cfg(test)] prepared.recycled_receipts.push(receipt);
                #[cfg(not(test))] let _ = receipt;
            },
            Err(issue) => prepared.outcomes.push(outcome(&entry.path, "recovery-needed", issue, Some(recovery_id))),
        }
        prepared.in_flight = None;
        report(&prepared.outcomes);
    }
    let recycled = prepared.outcomes.iter().filter(|outcome| outcome.state == "recycled").count();
    let retained = prepared.outcomes.iter().filter(|outcome| outcome.state == "retained").count();
    let failed = prepared.outcomes.iter().filter(|outcome| outcome.state == "failed").count();
    let recovery = prepared.outcomes.iter().filter(|outcome| outcome.state == "recovery-needed").count();
    let mut message = format!("Per-file Recycle Bin results: {recycled} recycled, {retained} retained, {failed} failed, {recovery} recovery needed. Existing folder shells are left in place.");
    for note in &notes { message.push(' '); message.push_str(note); }
    if retained + failed + recovery > 0 || !notes.is_empty() { Err(message) } else { Ok(message) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::model::{Options, QueueItem, Settings};
    use sha2::Digest;

    struct Fixture { root: PathBuf, plan: plan::Plan }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("zipbc-cleanup-test-{}", execute::token()));
            let source = root.join("folder");
            fs::create_dir(&root).unwrap(); fs::create_dir(&source).unwrap();
            for name in ["eligible.txt", "changed.txt", "missing.txt", "streams.txt"] { fs::write(source.join(name), b"verified").unwrap(); }
            let item = QueueItem { id: "folder".into(), path: source.to_str().unwrap().into(), settings: Settings {
                compression: "Normal".into(), archive_format: "7z".into(), parallel: 1, original_action: "Recycle Bin".into(), conflict_action: "Rename new".into(), related_files: false, compression_options: Options::default(), originals_subfolder: None, archive_destination: None,
            } };
            let mut plan = plan::prepare(vec![item]).unwrap().remove(0);
            let quiet: Status = std::sync::Arc::new(|_, _, _| {});
            execute::lock_and_hash(&mut plan, false, &AtomicBool::new(false), &quiet).unwrap();
            Self { root, plan }
        }
        fn entry(&self, name: &str) -> &plan::Entry { self.plan.entries.iter().find(|entry| entry.path.file_name().unwrap() == name).unwrap() }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            assert_eq!(self.root.parent(), Some(std::env::temp_dir().as_path()));
            assert!(self.root.file_name().unwrap().to_string_lossy().starts_with("zipbc-cleanup-test-"));
            let _ = fs::remove_dir_all(native::native_path(&self.root));
        }
    }

    #[test]
    fn changed_missing_new_and_unknown_stream_members_do_not_block_eligible_peer() {
        let fixture = Fixture::new();
        let changed = fixture.entry("changed.txt");
        fs::write(&changed.path, b"modified").unwrap();
        native::set_times(&native::open(&changed.path, false, true).unwrap(), &changed.stamp).unwrap();
        fs::remove_file(&fixture.entry("missing.txt").path).unwrap();
        let stream = PathBuf::from(format!("{}:unknown", fixture.entry("streams.txt").path.display()));
        fs::write(native::native_path(&stream), b"preserve unknown stream").unwrap();
        let stream_entry = fixture.entry("streams.txt");
        native::set_times(&native::open(&stream_entry.path, false, true).unwrap(), &stream_entry.stamp).unwrap();
        let added = fixture.root.join("folder/new.txt"); fs::write(&added, b"unarchived").unwrap();
        let identities = directory_identities(&fixture.plan);
        assert!(eligible_member(&identities, changed).err().unwrap().contains("SHA-256 changed"));
        assert!(eligible_member(&identities, fixture.entry("missing.txt")).is_err());
        assert!(eligible_member(&identities, fixture.entry("streams.txt")).err().unwrap().contains("Unarchived alternate data stream"));
        let (guard, ancestors) = eligible_member(&identities, fixture.entry("eligible.txt")).unwrap();
        assert_eq!(native::stamp(&guard).unwrap(), fixture.entry("eligible.txt").stamp);
        drop(guard); drop(ancestors);
        let (outcomes, notes) = additions(&fixture.plan, &identities);
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(outcomes.len(), 1); assert_eq!(plan::key(Path::new(&outcomes[0].path)), plan::key(&added)); assert_eq!(outcomes[0].state, "retained");
        assert_eq!(fs::read(native::native_path(&stream)).unwrap(), b"preserve unknown stream");
        assert_eq!(fs::read(&changed.path).unwrap(), b"modified");
        assert_ne!(changed.hash, Some(sha2::Sha256::digest(b"modified").into()));
    }

    #[test]
    fn same_file_identity_through_replaced_folder_does_not_pass_ancestor_check() {
        let fixture = Fixture::new();
        let source = fixture.root.join("folder");
        let old = fixture.root.join("original-folder");
        fs::rename(&source, &old).unwrap(); fs::create_dir(&source).unwrap();
        fs::hard_link(old.join("eligible.txt"), source.join("eligible.txt")).unwrap();
        let entry = fixture.entry("eligible.txt");
        assert_eq!(native::path_stamp(&entry.path).unwrap(), entry.stamp);
        let issue = eligible_member(&directory_identities(&fixture.plan), entry).err().unwrap();
        assert!(issue.contains("Ancestor folder identity"), "{issue}");
        assert_eq!(fs::read(&entry.path).unwrap(), b"verified");
    }

    #[test]
    fn known_dropbox_metadata_exception_does_not_allow_other_streams() {
        let fixture = Fixture::new();
        let entry = fixture.entry("eligible.txt");
        let metadata = PathBuf::from(format!("{}:com.dropbox.attrs", entry.path.display()));
        fs::write(native::native_path(&metadata), b"provider metadata").unwrap();
        native::set_times(&native::open(&entry.path, false, true).unwrap(), &entry.stamp).unwrap();
        assert!(eligible_member(&directory_identities(&fixture.plan), entry).is_ok());
        let unknown = PathBuf::from(format!("{}:com.dropbox.unrecognized", entry.path.display()));
        fs::write(native::native_path(&unknown), b"unarchived").unwrap();
        native::set_times(&native::open(&entry.path, false, true).unwrap(), &entry.stamp).unwrap();
        assert!(eligible_member(&directory_identities(&fixture.plan), entry).err().unwrap().contains("Unarchived alternate data stream"));
    }

    #[test]
    fn temporary_writer_lock_releases_then_reacquired_member_is_revalidated() {
        use std::{io::Write, os::windows::fs::OpenOptionsExt, time::{Duration, Instant}};
        let fixture = Fixture::new();
        let identities = directory_identities(&fixture.plan);
        let entry = fixture.entry("eligible.txt");
        let holder = fs::OpenOptions::new().write(true).share_mode(7).open(&entry.path).unwrap();
        let release = std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(600)); drop(holder); });
        let started = Instant::now();
        let (guard, ancestors) = eligible_member(&identities, entry).unwrap();
        assert!(started.elapsed() >= Duration::from_millis(400));
        assert_eq!(native::stamp(&guard).unwrap(), entry.stamp);
        drop(guard); drop(ancestors); release.join().unwrap();

        let mut holder = fs::OpenOptions::new().write(true).share_mode(7).open(&entry.path).unwrap();
        let expected = entry.stamp.clone();
        let change = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(600));
            holder.write_all(b"modified").unwrap(); holder.sync_all().unwrap();
            native::set_times(&holder, &expected).unwrap(); drop(holder);
        });
        let issue = eligible_member(&identities, entry).err().unwrap();
        change.join().unwrap();
        assert!(issue.contains("SHA-256 changed"), "{issue}");
        assert_eq!(fs::read(&entry.path).unwrap(), b"modified");
    }

    #[test]
    fn unsupported_file_symlink_replacement_is_retained_when_symlink_privilege_available() {
        let fixture = Fixture::new();
        let entry = fixture.entry("eligible.txt");
        let target = fixture.root.join("unarchived-target.txt"); fs::write(&target, b"retain target").unwrap();
        fs::remove_file(&entry.path).unwrap();
        if let Err(issue) = std::os::windows::fs::symlink_file(&target, &entry.path) {
            eprintln!("Symlink fixture unavailable (Windows symlink privilege/Developer Mode may be required): {issue}; unsupported-reparse runtime case was not exercised.");
            return;
        }
        assert!(eligible_member(&directory_identities(&fixture.plan), entry).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"retain target");
        assert!(fs::symlink_metadata(&entry.path).unwrap().file_type().is_symlink());
    }

    #[test]
    fn interruption_preserves_completed_outcomes_and_distinguishes_pending_from_in_flight_capture() {
        let fixture = Fixture::new();
        let archive = fixture.root.join("archive-evidence"); fs::write(&archive, b"fixture evidence").unwrap();
        let archive_guard = native::open(&archive, false, false).unwrap();
        let completed = fixture.entry("eligible.txt").path.clone();
        let in_flight = fixture.entry("changed.txt").path.clone();
        let verified = Verified { plan: fixture.plan.clone(), archive, archive_stamp: native::stamp(&archive_guard).unwrap(), original_bytes: 32, reused: false };
        let mut prepared = Prepared { verified, sources: Vec::new(), retry_safe: true, outcomes: vec![outcome(&completed, "recycled", "Completed before interruption", Some("completed-recovery".into()))], source_issue: None, in_flight: Some((in_flight.clone(), Some("pending-recovery".into()))), _archive: archive_guard, _archive_flush: None, _ancestors: Vec::new(), recycled_receipts: Vec::new() };
        interrupted(&mut prepared, true);
        assert!(!prepared.retry_safe);
        assert_eq!(prepared.outcomes.len(), 4);
        assert_eq!(prepared.outcomes.iter().filter(|outcome| outcome.state == "recycled").count(), 1);
        assert_eq!(prepared.outcomes.iter().filter(|outcome| outcome.state == "retained").count(), 2);
        let pending = prepared.outcomes.iter().find(|outcome| outcome.path == in_flight.to_str().unwrap()).unwrap();
        assert_eq!(pending.state, "recovery-needed"); assert_eq!(pending.recovery_id.as_deref(), Some("pending-recovery"));
        let completed = prepared.outcomes.iter().find(|outcome| outcome.path == completed.to_str().unwrap()).unwrap();
        assert_eq!(completed.state, "recycled"); assert_eq!(completed.recovery_id.as_deref(), Some("completed-recovery"));
    }
}
