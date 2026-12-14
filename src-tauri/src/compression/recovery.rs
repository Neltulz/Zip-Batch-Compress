//! Durable capture ownership and non-destructive recovery. A journal is evidence
//! of a past operation, never authority to repeat a Shell delete after a restart.
use std::{collections::BTreeMap, fs::{self, File, OpenOptions}, io::{Read, Seek, SeekFrom, Write}, os::windows::fs::OpenOptionsExt, path::{Path, PathBuf}, sync::{Mutex, atomic::AtomicBool}};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ};
use super::{execute::{self, Verified}, native::{self, Stamp}, plan::Entry, process};

const SCHEMA: u32 = 1;
const MAX_JOURNAL: u64 = 4 * 1024 * 1024;
const MAX_MANIFEST: u64 = 128 * 1024 * 1024;
static RECOVERY: Mutex<()> = Mutex::new(());
#[cfg(test)]
thread_local! { static TEST_INDEX: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) }; }
#[cfg(test)]
pub(super) struct TestIndex(Option<PathBuf>);
#[cfg(test)]
impl Drop for TestIndex { fn drop(&mut self) { TEST_INDEX.with(|slot| { slot.replace(self.0.take()); }); } }
/// Test-only scoped storage routing. Never changes production environment vars
/// or app-data, and accepts only this suite's unique disposable temp fixtures.
#[cfg(test)]
pub(super) fn test_index(root: &Path) -> TestIndex {
    let relative = root.strip_prefix(std::env::temp_dir()).expect("Test recovery index must be inside temporary storage");
    assert!(relative.components().next().is_some_and(|part| part.as_os_str().to_string_lossy().starts_with("zipbc-native-test-")));
    TestIndex(TEST_INDEX.with(|slot| slot.replace(Some(root.to_owned()))))
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestEntry { path: PathBuf, name: String, stamp: Stamp, hash: Option<[u8; 32]> }
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest { schema: u32, archive_path: PathBuf, archive_stamp: Stamp, entries: Vec<ManifestEntry> }
/// One immutable manifest reservation per cleanup item, shared by its captures.
/// The file and directory guards exclude writers/renames until cleanup ends.
pub(super) struct CaptureManifest {
    root: PathBuf, hash: String, archive: PathBuf, archive_stamp: Stamp,
    members: BTreeMap<PathBuf, (Stamp, Option<[u8; 32]>)>,
    file: File, _guards: Vec<File>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Intent {
    schema: u32, id: String, original_path: PathBuf, staging_path: PathBuf,
    recovery_directory: PathBuf, directory_stamp: Stamp, payload_stamp: Stamp,
    source_stamp: Stamp, source_hash: [u8; 32], archive_path: PathBuf,
    archive_stamp: Stamp, manifest_hash: String,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShellReceipt { pub shell_item: String, pub recycled_path: PathBuf, pub stamp: Stamp }
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event { state: String, message: String, receipt: Option<ShellReceipt> }

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoveryRecord {
    pub id: String, pub original_path: String, pub staging_path: String,
    pub recovery_directory: String, pub archive_path: String, pub state: String,
    pub message: String, pub can_restore: bool, pub shell_item: Option<String>,
    pub recycled_path: Option<String>,
}

pub struct CaptureFailure { pub message: String, pub recovery_id: Option<String>, pub staging_path: Option<PathBuf> }
impl std::fmt::Display for CaptureFailure { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { self.message.fmt(f) } }

pub struct Capture {
    pub id: String, pub entry: Entry, pub guard: Option<File>,
    pub original_path: PathBuf, pub recovery_directory: PathBuf,
    intent: Intent, journal: File, _lock: File, _guards: Vec<File>,
}
impl Capture {
    fn event(&mut self, state: &str, message: &str, receipt: Option<ShellReceipt>) -> Result<(), String> {
        append(&mut self.journal, &Event { state: state.into(), message: message.into(), receipt })
            .map_err(|e| format!("{e} Recovery {} remains at {}. Do not repeat the Shell action.", self.id, self.recovery_directory.display()))
    }
    /// Persist this before releasing the restrictive source handle, even for
    /// Shell destination planning. A crash anywhere after this point is uncertain.
    pub fn begin_handoff(&mut self) -> Result<(), String> {
        self.event("handoff-intent", "Shell handoff may begin; never automatically replay this action.", None)
    }
    pub fn recycled(&mut self, receipt: ShellReceipt) -> Result<(), String> {
        if receipt.stamp != self.intent.source_stamp { return Err("Shell receipt identity differs from captured source; recovery retained.".into()); }
        self.event("recycled", "Windows Shell confirmed this exact captured file in the Recycle Bin. Windows Restore returns it to the staging path.", Some(receipt))
    }
    pub fn failed(&mut self, message: &str) -> Result<(), String> { self.event("attention", message, None) }
}

fn index_root() -> Result<PathBuf, String> {
    #[cfg(test)]
    if let Some(root) = TEST_INDEX.with(|slot| slot.borrow().clone()) { return Ok(root); }
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable; recovery capture is disabled.")?;
    let local = PathBuf::from(local);
    if !local.is_absolute() { return Err("LOCALAPPDATA must be an absolute path; originals retained.".into()); }
    Ok(local.join("com.neil.dragdroppaths").join("recovery-v1"))
}
fn ensure_index(root: &Path) -> Result<Vec<File>, String> {
    let parent = root.parent().ok_or("Recovery index parent is unavailable.")?;
    native::ensure_directory(parent)?;
    native::ensure_directory(root)?;
    guard_ancestors(root)
}
fn guard_ancestors(path: &Path) -> Result<Vec<File>, String> {
    path.ancestors().filter(|p| !p.as_os_str().is_empty()).map(|p| {
        let guard = native::open(p, false, false)?;
        if !native::stamp(&guard)?.directory { return Err(format!("Recovery parent is not a directory: {}", p.display())); }
        Ok(guard)
    }).collect()
}
fn read_bounded(path: &Path, maximum: u64) -> Result<Vec<u8>, String> {
    let mut file = OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(native::native_path(path)).map_err(|e| format!("Cannot read recovery file {}: {e}", path.display()))?;
    native::check_reparse(&file)?;
    if file.metadata().map_err(|e| e.to_string())?.len() > maximum { return Err(format!("Recovery file is too large: {}", path.display())); }
    let mut bytes = Vec::new(); Read::by_ref(&mut file).take(maximum + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > maximum { return Err("Recovery file grew beyond its size limit.".into()); }
    Ok(bytes)
}
fn json<T: Serialize>(value: &T) -> Result<Vec<u8>, String> { serde_json::to_vec(value).map_err(|e| format!("Cannot encode recovery journal: {e}")) }
fn immutable(path: &Path, bytes: &[u8], reuse: bool) -> Result<File, String> {
    match OpenOptions::new().read(true).write(true).create_new(true).share_mode(FILE_SHARE_READ.0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(native::native_path(path)) {
        Ok(mut file) => { file.write_all(bytes).map_err(|e| format!("Cannot write recovery intent: {e}"))?; file.sync_all().map_err(|e| format!("Cannot flush recovery intent: {e}"))?; Ok(file) },
        Err(e) if reuse && e.kind() == std::io::ErrorKind::AlreadyExists => {
            let file = native::open(path, false, false)?;
            if read_bounded(path, MAX_MANIFEST)? != bytes { return Err("An immutable recovery manifest differs; originals retained.".into()); }
            Ok(file)
        },
        Err(e) => Err(format!("Cannot reserve unique recovery file {}: {e}", path.display())),
    }
}
fn append(file: &mut File, event: &Event) -> Result<(), String> {
    let mut bytes = json(event)?; bytes.push(b'\n');
    file.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    file.write_all(&bytes).map_err(|e| format!("Cannot persist recovery transition: {e}"))?;
    file.sync_all().map_err(|e| format!("Cannot flush recovery transition: {e}"))
}
fn digest(bytes: &[u8]) -> String { Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect() }
fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() <= 100 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') }
fn validate_intent(intent: &Intent, id: &str) -> Result<(), String> {
    if intent.schema != SCHEMA || intent.id != id || !valid_id(id) || intent.source_stamp.directory || intent.manifest_hash.len() != 64 || !intent.manifest_hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Recovery intent has an unsupported schema or invalid identity.".into());
    }
    for path in [&intent.original_path, &intent.staging_path, &intent.recovery_directory, &intent.archive_path] { native::checked_path(path.to_str().ok_or("Recovery path is not Unicode.")?)?; }
    if intent.recovery_directory.file_name().and_then(|n| n.to_str()) != Some(format!("._zipbc_recovery_{id}").as_str())
        || intent.staging_path.parent() != Some(intent.recovery_directory.join("payload").as_path())
        || intent.staging_path.file_name() != intent.original_path.file_name()
        || intent.directory_stamp.volume != intent.source_stamp.volume || intent.payload_stamp.volume != intent.source_stamp.volume {
        return Err("Recovery intent escaped its owned same-volume staging directory.".into());
    }
    Ok(())
}

pub(super) fn prepare_manifest(verified: &Verified) -> Result<CaptureManifest, String> {
    prepare_manifest_at(verified, &index_root()?)
}
fn prepare_manifest_at(verified: &Verified, root: &Path) -> Result<CaptureManifest, String> {
    let _serial = RECOVERY.lock().unwrap_or_else(|e| e.into_inner());
    let guards = ensure_index(root)?;
    let manifest = Manifest { schema: SCHEMA, archive_path: verified.archive.clone(), archive_stamp: verified.archive_stamp.clone(), entries: verified.plan.entries.iter().map(|e| ManifestEntry { path: e.path.clone(), name: e.name.clone(), stamp: e.stamp.clone(), hash: e.hash }).collect() };
    let bytes = json(&manifest)?;
    if bytes.len() as u64 > MAX_MANIFEST { return Err("Recovery manifest is too large; originals retained.".into()); }
    let hash = digest(&bytes);
    let file = immutable(&root.join(format!("manifest-{hash}.json")), &bytes, true)?;
    let members = manifest.entries.into_iter().map(|entry| (entry.path, (entry.stamp, entry.hash))).collect();
    Ok(CaptureManifest { root: root.to_owned(), hash, archive: verified.archive.clone(), archive_stamp: verified.archive_stamp.clone(), members, file, _guards: guards })
}
#[cfg(test)]
pub(super) fn capture_at(entry: &Entry, guard: File, verified: &Verified, root: &Path) -> Result<Capture, CaptureFailure> {
    let manifest = prepare_manifest_at(verified, root).map_err(|message| CaptureFailure { message, recovery_id: None, staging_path: None })?;
    capture_prepared(entry, guard, verified, &manifest)
}
pub(super) fn capture_prepared(entry: &Entry, mut guard: File, verified: &Verified, manifest: &CaptureManifest) -> Result<Capture, CaptureFailure> {
    let _serial = RECOVERY.lock().unwrap_or_else(|e| e.into_inner());
    let id = execute::token();
    let directory = verified.plan.parent.join(format!("._zipbc_recovery_{id}"));
    let payload = directory.join("payload");
    let destination = payload.join(entry.path.file_name().unwrap_or_default());
    let mut indexed = false;
    let result = (|| -> Result<Capture, String> {
        if entry.stamp.directory || entry.hash.is_none() { return Err("Only a SHA-256 verified ordinary file can be captured for recycling.".into()); }
        if manifest.archive != verified.archive || manifest.archive_stamp != verified.archive_stamp || manifest.members.get(&entry.path) != Some(&(entry.stamp.clone(), entry.hash)) { return Err("Capture source is outside the verified archive manifest.".into()); }
        let root = &manifest.root;
        let mut guards = vec![manifest.file.try_clone().map_err(|e| format!("Cannot retain immutable recovery manifest guard: {e}"))?];
        guards.extend(guard_ancestors(&verified.plan.parent)?);
        guards.extend(guard_ancestors(entry.path.parent().ok_or("Capture source parent missing.")?)?);
        if native::stamp(&guard)? != entry.stamp || native::stamp(&native::inspect(&entry.path)?)? != entry.stamp { return Err("Original changed before capture; original retained.".into()); }
        guard.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
        if Some(process::hash(&mut guard, entry.stamp.length, &AtomicBool::new(false), &|_| {})?) != entry.hash { return Err("Original SHA-256 changed before capture; original retained.".into()); }
        native::streams(&entry.path)?;
        let manifest_hash = manifest.hash.clone();
        fs::create_dir(native::native_path(&directory)).map_err(|e| format!("Cannot reserve unique same-volume recovery directory: {e}"))?;
        let directory_guard = native::open(&directory, false, false)?;
        let directory_stamp = native::stamp(&directory_guard)?;
        if directory_stamp.volume != entry.stamp.volume { return Err("Recovery capture would cross volumes; original retained without copying or deleting.".into()); }
        guards.push(directory_guard);
        fs::create_dir(native::native_path(&payload)).map_err(|e| format!("Cannot create recovery payload directory: {e}"))?;
        let payload_guard = native::open(&payload, false, false)?;
        let payload_stamp = native::stamp(&payload_guard)?; guards.push(payload_guard);
        let intent = Intent { schema: SCHEMA, id: id.clone(), original_path: entry.path.clone(), staging_path: destination.clone(), recovery_directory: directory.clone(), directory_stamp, payload_stamp, source_stamp: entry.stamp.clone(), source_hash: entry.hash.ok_or("Verified source hash missing.")?, archive_path: verified.archive.clone(), archive_stamp: verified.archive_stamp.clone(), manifest_hash };
        validate_intent(&intent, &id)?;
        let intent_bytes = json(&intent)?;
        guards.push(immutable(&directory.join("intent.json"), &intent_bytes, false)?);
        let operation_lock = OpenOptions::new().read(true).write(true).create_new(true).share_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(native::native_path(&directory.join("operation.lock"))).map_err(|e| format!("Cannot reserve recovery operation lock: {e}"))?;
        let mut journal = OpenOptions::new().read(true).write(true).create_new(true).share_mode(FILE_SHARE_READ.0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(native::native_path(&directory.join("events.jsonl"))).map_err(|e| format!("Cannot create recovery transition journal: {e}"))?;
        append(&mut journal, &Event { state: "capture-intent".into(), message: "Intent flushed before exact-handle capture; no Shell action authorized.".into(), receipt: None })?;
        guards.push(immutable(&root.join(format!("{id}.json")), &intent_bytes, false)?);
        indexed = true;
        // Every fallible persistence step required to locate the file is complete.
        // Rename is by the already verified handle, never a pathname shell move.
        if native::stamp(&guard)? != entry.stamp || native::stamp(&native::inspect(&entry.path)?)? != entry.stamp { return Err("Original changed while capture intent was persisted; original retained.".into()); }
        native::streams(&entry.path)?;
        native::rename_handle(&guard, &destination)?;
        let mut captured = entry.clone(); captured.path = destination.clone();
        let mut capture = Capture { id: id.clone(), entry: captured, guard: Some(guard), original_path: entry.path.clone(), recovery_directory: directory.clone(), intent, journal, _lock: operation_lock, _guards: guards };
        if native::stamp(capture.guard.as_ref().ok_or("Capture handle missing.")?)? != entry.stamp || native::stamp(&native::inspect(&destination)?)? != entry.stamp { return Err("Exact-handle capture completed but post-capture identity is uncertain. The recovery directory was retained.".into()); }
        capture.event("captured", "Verified file captured intact under an owned same-volume staging pathname.", None)?;
        Ok(capture)
    })();
    result.map_err(|message| CaptureFailure { message: format!("{message}{}", if indexed { format!(" Recovery {id}: {}. No automatic Shell retry is authorized.", directory.display()) } else { String::new() }), recovery_id: indexed.then_some(id), staging_path: indexed.then_some(destination) })
}

fn load(root: &Path, id: &str) -> Result<Intent, String> {
    if !valid_id(id) { return Err("Invalid recovery identifier.".into()); }
    let bytes = read_bounded(&root.join(format!("{id}.json")), MAX_JOURNAL)?;
    let intent: Intent = serde_json::from_slice(&bytes).map_err(|e| format!("Recovery index is invalid: {e}"))?;
    validate_intent(&intent, id)?;
    Ok(intent)
}
fn check_directory(intent: &Intent) -> Result<Vec<File>, String> {
    let mut guards = guard_ancestors(&intent.recovery_directory)?;
    if !native::stamp(&native::inspect(&intent.recovery_directory)?)?.identity(&intent.directory_stamp) { return Err("Recovery directory identity changed; no recovery operation was attempted.".into()); }
    let payload = intent.recovery_directory.join("payload");
    let guard = native::open(&payload, false, false)?;
    if !native::stamp(&guard)?.identity(&intent.payload_stamp) { return Err("Recovery payload directory identity changed; no recovery operation was attempted.".into()); }
    guards.push(guard);
    let local: Intent = serde_json::from_slice(&read_bounded(&intent.recovery_directory.join("intent.json"), MAX_JOURNAL)?).map_err(|e| format!("Recovery intent is invalid: {e}"))?;
    if json(&local)? != json(intent)? { return Err("Recovery index and local intent differ; no recovery operation was attempted.".into()); }
    Ok(guards)
}
struct CheckedManifest {
    archive: PathBuf, archive_stamp: Stamp,
    members: BTreeMap<PathBuf, (Stamp, Option<[u8; 32]>)>,
    _guard: File,
}
impl CheckedManifest {
    fn covers(&self, intent: &Intent) -> Result<(), String> {
        if self.archive != intent.archive_path || self.archive_stamp != intent.archive_stamp || self.members.get(&intent.original_path) != Some(&(intent.source_stamp.clone(), Some(intent.source_hash))) { return Err("Recovery intent is not covered by its immutable verified archive manifest.".into()); }
        Ok(())
    }
}
fn checked_manifest(root: &Path, hash: &str) -> Result<CheckedManifest, String> {
    let path = root.join(format!("manifest-{hash}.json"));
    // Retain this read-only manifest snapshot for the complete refresh. A cached
    // digest must never outlive the guard that excludes writers and renames.
    let guard = native::open(&path, false, false)?;
    let bytes = read_bounded(&path, MAX_MANIFEST)?;
    if digest(&bytes) != hash { return Err("Immutable recovery manifest no longer matches its SHA-256 reference.".into()); }
    let manifest: Manifest = serde_json::from_slice(&bytes).map_err(|e| format!("Immutable recovery manifest is invalid: {e}"))?;
    if manifest.schema != SCHEMA { return Err("Recovery manifest has an unsupported schema.".into()); }
    Ok(CheckedManifest { archive: manifest.archive_path, archive_stamp: manifest.archive_stamp, members: manifest.entries.into_iter().map(|entry| (entry.path, (entry.stamp, entry.hash))).collect(), _guard: guard })
}
fn check_manifest(root: &Path, intent: &Intent) -> Result<(), String> {
    checked_manifest(root, &intent.manifest_hash)?.covers(intent)
}
fn events(intent: &Intent) -> Result<Vec<Event>, String> {
    let bytes = read_bounded(&intent.recovery_directory.join("events.jsonl"), MAX_JOURNAL)?;
    if bytes.is_empty() || bytes.last() != Some(&b'\n') { return Err("Recovery journal has an incomplete transition; all files retained for manual review.".into()); }
    bytes.split(|b| *b == b'\n').filter(|line| !line.is_empty()).map(|line| serde_json::from_slice(line).map_err(|e| format!("Recovery journal transition is invalid: {e}"))).collect()
}
fn present(path: &Path) -> Result<Option<Stamp>, String> {
    if !native::exists(path)? { return Ok(None); }
    Ok(Some(native::stamp(&native::inspect(path)?)?))
}
fn record(root: &Path, intent: &Intent) -> RecoveryRecord {
    record_cached(root, intent, &mut BTreeMap::new())
}
fn record_cached(root: &Path, intent: &Intent, manifests: &mut BTreeMap<String, Result<CheckedManifest, String>>) -> RecoveryRecord {
    let mut record = RecoveryRecord { id: intent.id.clone(), original_path: intent.original_path.to_string_lossy().into_owned(), staging_path: intent.staging_path.to_string_lossy().into_owned(), recovery_directory: intent.recovery_directory.to_string_lossy().into_owned(), archive_path: intent.archive_path.to_string_lossy().into_owned(), state: "attention".into(), message: String::new(), can_restore: false, shell_item: None, recycled_path: None };
    let reconcile = (|| -> Result<(), String> {
        let _guards = check_directory(intent)?;
        match manifests.entry(intent.manifest_hash.clone()).or_insert_with(|| checked_manifest(root, &intent.manifest_hash)) { Ok(manifest) => manifest.covers(intent)?, Err(issue) => return Err(issue.clone()) }
        let transitions = events(intent)?;
        let last = transitions.last().ok_or("Recovery transition journal is empty.")?;
        let receipt = transitions.iter().rev().find_map(|event| event.receipt.as_ref());
        if let Some(receipt) = receipt { record.shell_item = Some(receipt.shell_item.clone()); record.recycled_path = Some(receipt.recycled_path.to_string_lossy().into_owned()); }
        let original = present(&intent.original_path)?;
        let staged = present(&intent.staging_path)?;
        if let Some(staged) = staged {
            if staged != intent.source_stamp { return Err("Staging pathname has changed identity or metadata. Its complete content is retained; restore was refused.".into()); }
            if original.is_some() { return Err("Original destination already exists. Staged recovery content is retained; nothing will be overwritten.".into()); }
            record.state = "staged".into(); record.can_restore = true;
            record.message = "Captured file is present in staging. Restore moves it to the original path without overwriting. No Shell cleanup is replayed.".into();
        } else if original.as_ref().is_some_and(|stamp| stamp == &intent.source_stamp) {
            record.state = if last.state == "capture-intent" { "original-retained" } else { "restored" }.into();
            record.message = "The recorded file is present at its original path. Recovery evidence is retained.".into();
        } else if let Some(receipt) = receipt {
            if receipt.stamp != intent.source_stamp || present(&receipt.recycled_path)?.as_ref() != Some(&intent.source_stamp) { return Err("The exact recorded Recycle Bin item is unavailable or changed. No Bin search or automatic replay was attempted.".into()); }
            record.state = "recycled".into();
            record.message = "Windows Shell confirmed this file in the Recycle Bin. Use Windows Restore first; it returns to the recorded staging path. Refresh Recovery, then restore to the original path.".into();
        } else {
            record.state = "uncertain".into();
            record.message = "Neither the original nor staging identity is present and no durable Shell receipt proves its location. Inspect the recorded paths and Recycle Bin manually. Automatic retry is disabled.".into();
        }
        Ok(())
    })();
    if let Err(issue) = reconcile { record.state = "attention".into(); record.message = issue; record.can_restore = false; }
    record
}
pub fn get_recovery_records() -> Result<Vec<RecoveryRecord>, String> {
    let _serial = RECOVERY.lock().unwrap_or_else(|e| e.into_inner());
    let root = index_root()?;
    if !native::exists(&root)? { return Ok(Vec::new()); }
    let _guards = guard_ancestors(&root)?;
    let mut records = Vec::new();
    let mut manifests = BTreeMap::new();
    for item in fs::read_dir(native::native_path(&root)).map_err(|e| format!("Cannot read native recovery index: {e}"))? {
        let item = item.map_err(|e| e.to_string())?;
        let name = item.file_name(); let Some(name) = name.to_str() else { continue; };
        let Some(id) = name.strip_suffix(".json") else { continue; };
        if id.starts_with("manifest-") || !valid_id(id) { continue; }
        match load(&root, id) {
            Ok(intent) => records.push(record_cached(&root, &intent, &mut manifests)),
            Err(issue) => records.push(RecoveryRecord { id: id.into(), original_path: String::new(), staging_path: String::new(), recovery_directory: String::new(), archive_path: String::new(), state: "journal-error".into(), message: format!("{issue} Index evidence retained at {}.", root.join(format!("{id}.json")).display()), can_restore: false, shell_item: None, recycled_path: None }),
        }
    }
    records.sort_by(|a, b| a.id.cmp(&b.id)); Ok(records)
}
pub fn open_recovery(id: &str) -> Result<RecoveryRecord, String> {
    let _serial = RECOVERY.lock().unwrap_or_else(|e| e.into_inner());
    let root = index_root()?; let intent = load(&root, id)?;
    Ok(record(&root, &intent))
}
#[cfg(test)]
pub(super) fn reconcile_at(root: &Path, id: &str) -> Result<RecoveryRecord, String> {
    let _serial = RECOVERY.lock().unwrap_or_else(|e| e.into_inner());
    let intent = load(root, id)?; Ok(record(root, &intent))
}
pub fn restore_recovery(id: &str) -> Result<RecoveryRecord, String> {
    let root = index_root()?; restore_at(&root, id)
}
pub(super) fn restore_at(root: &Path, id: &str) -> Result<RecoveryRecord, String> {
    let _serial = RECOVERY.lock().unwrap_or_else(|e| e.into_inner());
    let intent = load(root, id)?;
    let _index_guards = guard_ancestors(root)?;
    let _guards = check_directory(&intent)?; check_manifest(root, &intent)?;
    let _lock = OpenOptions::new().read(true).write(true).share_mode(0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(native::native_path(&intent.recovery_directory.join("operation.lock"))).map_err(|e| format!("Recovery operation is busy or its lock is unavailable: {e}"))?;
    let prior = record(root, &intent);
    if !prior.can_restore { return Err(format!("Recovery restore refused: {}", prior.message)); }
    let _parent_guards = guard_ancestors(intent.original_path.parent().ok_or("Original parent is unavailable; create the intended parent manually before restoring.")?)?;
    let mut source = native::open(&intent.staging_path, true, false)?;
    if native::stamp(&source)? != intent.source_stamp { return Err("Staged file changed before restore; retained in staging.".into()); }
    source.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    if process::hash(&mut source, intent.source_stamp.length, &AtomicBool::new(false), &|_| {})? != intent.source_hash { return Err("Staged file SHA-256 changed before restore; retained in staging.".into()); }
    if native::stamp(&source)? != intent.source_stamp || native::exists(&intent.original_path)? { return Err("Restore source changed or destination now exists; no file was overwritten.".into()); }
    let mut journal = OpenOptions::new().read(true).write(true).share_mode(FILE_SHARE_READ.0).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0).open(native::native_path(&intent.recovery_directory.join("events.jsonl"))).map_err(|e| e.to_string())?;
    append(&mut journal, &Event { state: "restore-intent".into(), message: "User requested exact-handle no-overwrite restoration to the original path.".into(), receipt: None })?;
    // No copy/delete fallback; SetFileInformationByHandle fails on another volume.
    native::rename_handle(&source, &intent.original_path)?;
    if native::stamp(&source)? != intent.source_stamp || native::stamp(&native::inspect(&intent.original_path)?)? != intent.source_stamp { return Err("Restore rename completed but its identity is uncertain; inspect both recorded paths. Recovery evidence is retained.".into()); }
    append(&mut journal, &Event { state: "restored".into(), message: "Exact captured file restored to its original pathname without overwriting; journals retained.".into(), receipt: None })?;
    drop(source); drop(journal);
    Ok(record(root, &intent))
}
