//! Cleanup authority exists only in memory after this process verified a complete run.
use std::{collections::BTreeMap, fs::File, path::{Path, PathBuf}, sync::atomic::AtomicBool};
use super::{execute::{self, Status, Verified}, native, plan, process, recycle, verify};

pub struct Prepared { pub verified: Verified, pub sources: Vec<Option<File>>, pub retry_safe: bool, _archive: File, _archive_flush: Option<File>, _ancestors: Vec<File>, #[cfg(test)] pub recycled_receipts: Vec<recycle::Receipt> }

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
    struct Pending { verified: Verified, sources: Vec<Option<File>>, archive: Option<File>, archive_flush: Option<File>, ancestors: Vec<File> }
    let mut pending = Vec::new();
    let mut archive_groups: BTreeMap<(u32, u64), Vec<usize>> = BTreeMap::new();
    for previous in originals {
        process::cancelled(cancel)?;
        let update = status(&previous.plan.item.id);
        update("verifying", Some(0), "Rechecking source and archive before the batch cleanup gate");
        let mut current = previous.clone();
        if current.plan.item.settings.original_action == "Recycle Bin" { recycle::validate_roots(&current.plan)?; }
        let mut ancestors = Vec::new();
        for base in [current.plan.parent.as_path(), current.archive.parent().ok_or("Archive parent missing.")?] {
            for ancestor in base.ancestors() { if !ancestor.as_os_str().is_empty() { ancestors.push(native::open(ancestor, false, false)?); } }
        }
        let needs_cleanup = current.plan.item.settings.original_action != "Keep originals";
        let sources = execute::lock_and_hash(&mut current.plan, needs_cleanup, cancel, &update)?;
        let archive_guard = native::open(&current.archive, false, false)?;
        if native::stamp(&archive_guard)? != previous.archive_stamp { return Err("Archive changed since verification; all originals retained.".into()); }
        let progress_update = update.clone();
        let checked = verify::archive(exe, &current.plan.parent, &current.archive, &current.plan.entries, cancel, std::sync::Arc::new(move |p| progress_update("verifying", Some(p), "Rechecking extracted SHA-256 before cleanup")))?;
        if checked != previous.archive_stamp { return Err("Archive identity changed before cleanup; all originals retained.".into()); }
        plan::unchanged_cancellable(&current.plan, cancel)?;
        archive_groups.entry((checked.volume, checked.index)).or_default().push(pending.len());
        pending.push(Pending { verified: current, sources, archive: Some(archive_guard), archive_flush: None, ancestors });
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
    // Directory inventories can change while later archives are checked or
    // flushed; repeat every manifest check before returning cleanup authority.
    let mut prepared = Vec::with_capacity(pending.len());
    for item in pending {
        plan::unchanged_cancellable(&item.verified.plan, cancel)?;
        status(&item.verified.plan.item.id)("verified", Some(100), "Passed the batch cleanup gate");
        prepared.push(Prepared { verified: item.verified, sources: item.sources, retry_safe: true, _archive: item.archive.ok_or("Archive verification guard missing.")?, _archive_flush: item.archive_flush, _ancestors: item.ancestors, #[cfg(test)] recycled_receipts: Vec::new() });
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

pub fn perform(prepared: &mut Prepared, forced_action: Option<&str>, update: &Status) -> Result<String, String> {
    let action = forced_action.unwrap_or(&prepared.verified.plan.item.settings.original_action).to_owned();
    if action == "Keep originals" { return Ok("Originals kept as requested.".into()); }
    if native::stamp(&prepared._archive)? != prepared.verified.archive_stamp { return Err("Archive changed before cleanup; original retained.".into()); }
    update("cleaning", Some(0), "Applying the confirmed original-file action");
    if action.starts_with("Move") { move_originals(prepared) }
    else if action == "Recycle Bin" || action == "recycle" { recycle_originals(prepared, update) }
    else if action == "delete" { Err("Permanent deletion is unavailable: Windows permits new unarchived alternate streams during a default-stream lock. All originals were retained. Choose Keep originals or Move to subfolder.".into()) }
    else { Err("Unknown cleanup action; original retained.".into()) }
}

fn recycle_originals(prepared: &mut Prepared, update: &Status) -> Result<String, String> {
    recycle::validate_roots(&prepared.verified.plan)?;
    plan::unchanged(&prepared.verified.plan)?;
    let mut recycled = Vec::new();
    for root in prepared.verified.plan.roots.clone() {
        let result = (|| {
            let index = source_index(prepared, &root)?;
            same_source(prepared, index)?;
            if native::stamp(&prepared._archive)? != prepared.verified.archive_stamp { return Err("Archive changed before recycling.".into()); }
            update("cleaning", Some(((recycled.len() * 100) / prepared.verified.plan.roots.len().max(1)) as u8), &format!("Recycling {}", root.display()));
            let guard = prepared.sources[index].take().ok_or("Source lock missing.")?;
            // Once Shell is involved, an error may follow a completed handoff.
            // Never leave authority to replay an uncertain or partial operation.
            prepared.retry_safe = false;
            recycle::file(&prepared.verified.plan.entries[index], guard)
        })();
        match result {
            Ok(receipt) => {
                #[cfg(test)] prepared.recycled_receipts.push(receipt);
                #[cfg(not(test))] let _ = receipt;
                recycled.push(root.display().to_string());
            },
            Err(issue) => {
                let earlier = if recycled.is_empty() { "None".into() } else { recycled.join(", ") };
                return Err(format!("Recycle Bin action failed for {}: {issue} Confirmed recycled earlier in this item: {earlier}. Later originals in this item were not attempted.", root.display()));
            }
        }
    }
    Ok(format!("Verified originals sent to the Windows Recycle Bin: {}", recycled.join(", ")))
}
