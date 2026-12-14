mod child_process;
mod cleanup;
mod execute;
mod model;
mod native;
mod plan;
mod process;
mod recycle;
mod recovery;
mod review;
mod verify;
mod working_directory;

use std::{collections::VecDeque, path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicU64, Ordering}}, time::{SystemTime, UNIX_EPOCH}};
use tauri::{AppHandle, Emitter, Manager, State};
use model::{ItemSnapshot, QueueItem, RunSnapshot};
use execute::{Status, Verified};

#[derive(Default)]
pub struct CompressionState { run: Mutex<Option<Arc<Run>>> }
static RUN_SEQUENCE: AtomicU64 = AtomicU64::new(0);
struct Run {
    snapshot: Mutex<RunSnapshot>,
    cancel: AtomicBool,
    reviewing: AtomicBool,
    retained: Mutex<Vec<Verified>>,
    exe: PathBuf,
}
fn locked<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { mutex.lock().unwrap_or_else(|e| e.into_inner()) }
fn active(state: &str) -> bool { matches!(state, "running" | "cancelling" | "cleaning") }
fn now() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64;
    // Gregorian civil date conversion; timestamps are UTC ISO-8601 for the frontend.
    let days = seconds / 86400 + 719468;
    let era = days / 146097; let doe = days - era * 146097;
    let yoe = (doe - doe/1460 + doe/36524 - doe/146096)/365;
    let mut year = yoe + era*400; let doy = doe - (365*yoe + yoe/4 - yoe/100);
    let mp = (5*doy+2)/153; let day = doy-(153*mp+2)/5+1; let month = mp+if mp<10 {3} else {-9};
    year += if month<=2 {1} else {0};
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", seconds%86400/3600, seconds%3600/60, seconds%60)
}
fn emit(run: &Arc<Run>, app: &AppHandle) { let snapshot = locked(&run.snapshot).clone(); let _ = app.emit("queue-run", snapshot); }
fn log(run: &Arc<Run>, app: &AppHandle, message: String) {
    { let mut snapshot = locked(&run.snapshot); snapshot.logs.push(message); if snapshot.logs.len() > 2000 { snapshot.logs.remove(0); } snapshot.revision += 1; }
    emit(run, app);
}
fn status(run: &Arc<Run>, app: &AppHandle, id: &str) -> Status {
    let run = run.clone(); let app = app.clone(); let id = id.to_owned();
    Arc::new(move |state, progress, message| {
        let changed = {
            let mut snapshot = locked(&run.snapshot);
            let Some(item) = snapshot.items.iter_mut().find(|item| item.id == id) else { return; };
            // A folder can contain many tiny files. Cleaning progress advances
            // by percentage; per-file outcomes are appended separately below.
            if item.state == state && item.progress == progress && (item.message == message || state == "cleaning") { false }
            else { item.state = state.into(); item.progress = progress; item.message = message.into(); snapshot.revision += 1; true }
        };
        if changed { emit(&run, &app); }
    })
}
fn finish(run: &Arc<Run>, app: &AppHandle, state: &str, message: String, cleanup_available: bool) {
    {
        let mut snapshot = locked(&run.snapshot);
        snapshot.state = state.into(); snapshot.finished_at = Some(now()); snapshot.logs.push(message);
        snapshot.cleanup_count = locked(&run.retained).len(); snapshot.cleanup_available = cleanup_available && snapshot.cleanup_count > 0;
        snapshot.revision += 1;
    }
    emit(run, app);
}
fn interrupted_cleanup_snapshot(snapshot: &mut RunSnapshot, message: &str) {
    for item in &mut snapshot.items {
        let issue = if item.state == "cleaning" {
            "Cleanup was interrupted. The original's location or deletion outcome is uncertain; review its paths and verified archive manually."
        } else if matches!(item.state.as_str(), "pending" | "hashing" | "compressing" | "verifying" | "publishing" | "verified") {
            "Cleanup stopped before this item's original-file action completed. Review its original paths and verified archive manually; automatic retry is disabled."
        } else { continue; };
        item.state = "cleanup-failed".into(); item.progress = None; item.message = issue.into();
    }
    snapshot.state = "failed".into(); snapshot.finished_at = Some(now());
    snapshot.cleanup_available = false; snapshot.cleanup_count = 0;
    snapshot.logs.push(format!("{message} Cleanup had already begun. Previously completed actions remain in effect; remaining outcomes require manual review. Automatic retry is disabled."));
    snapshot.revision += 1;
}
fn fail(run: &Arc<Run>, app: &AppHandle, message: String) {
    if locked(&run.snapshot).state == "cleaning" {
        locked(&run.retained).clear();
        interrupted_cleanup_snapshot(&mut locked(&run.snapshot), &message);
        emit(run, app);
        return;
    }
    let cancelled = run.cancel.load(Ordering::Acquire);
    let items = locked(&run.snapshot).items.clone();
    for item in items {
        if matches!(item.state.as_str(), "pending" | "hashing" | "compressing" | "verifying" | "publishing") {
            status(run, app, &item.id)(if cancelled { "cancelled" } else { "failed" }, None, &message);
        }
    }
    finish(run, app, if cancelled { "cancelled" } else { "failed" }, format!("{message} The all-verified cleanup gate did not open. All originals were retained."), false);
}
fn cleanup_batch(run: &Arc<Run>, app: &AppHandle, originals: Vec<Verified>, forced: Option<&str>) {
    let prepared = cleanup::prepare_all(&run.exe, &originals, &run.cancel, &|id| status(run, app, id));
    let mut prepared = match prepared { Ok(v) => v, Err(e) => { fail(run, app, e); return; } };
    {
        let mut snapshot = locked(&run.snapshot);
        // stop_queue takes this same lock. Cancellation cannot cross this commit boundary.
        if run.cancel.load(Ordering::Acquire) { drop(snapshot); fail(run, app, "Cancelled before original cleanup.".into()); return; }
        snapshot.state = "cleaning".into(); snapshot.cleanup_available = false; snapshot.revision += 1;
    }
    emit(run, app);
    let mut retained = Vec::new();
    for index in 0..prepared.len() {
        let item = &mut prepared[index];
        let id = item.verified.plan.item.id.clone(); let update = status(run, app, &id);
        let keep = forced.is_none() && item.verified.plan.item.settings.original_action == "Keep originals";
        let reported = std::cell::Cell::new(0usize);
        let last_emit = std::cell::Cell::new(std::time::Instant::now());
        let report = |outcomes: &[model::CleanupOutcome]| {
            let first = reported.get();
            if outcomes.len() == first { return; }
            { let mut snapshot = locked(&run.snapshot); if let Some(item) = snapshot.items.iter_mut().find(|item| item.id == id) { item.cleanup_outcomes.extend_from_slice(&outcomes[first..]); } snapshot.revision += 1; }
            reported.set(outcomes.len());
            // Final status and panic handling always emit the complete snapshot.
            // Bound intermediate growing snapshots while retaining every outcome.
            if last_emit.get().elapsed() >= std::time::Duration::from_millis(500) { last_emit.set(std::time::Instant::now()); emit(run, app); }
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cleanup::perform_reporting(item, forced, &update, &report)));
        let result = match result {
            Ok(result) => result,
            Err(_) => {
                cleanup::interrupted(item, true);
                report(&item.outcomes);
                for later in prepared.iter_mut().skip(index + 1) {
                    cleanup::interrupted(later, false);
                    let mut snapshot = locked(&run.snapshot);
                    if let Some(item) = snapshot.items.iter_mut().find(|item| item.id == later.verified.plan.item.id) { item.cleanup_outcomes = later.outcomes.clone(); }
                    snapshot.revision += 1;
                }
                fail(run, app, "Cleanup worker stopped. Completed per-file outcomes were preserved; pending captured members require recovery review.".into());
                return;
            }
        };
        report(&item.outcomes);
        match result {
            Ok(message) => {
                update(if keep { "kept" } else { "completed" }, Some(100), &message);
                log(run, app, format!("{}: {message}", item.verified.plan.item.path));
                if keep { retained.push(item.verified.clone()); }
            },
            Err(issue) => {
                update("cleanup-failed", Some(100), &issue);
                log(run, app, format!("Original cleanup failed for {}: {issue}", item.verified.plan.item.path));
                // Retain authority only for sources still wholly at their original paths.
                if item.retry_safe && plan::unchanged(&item.verified.plan).is_ok() { retained.push(item.verified.clone()); }
            }
        }
    }
    *locked(&run.retained) = retained;
    finish(run, app, "completed", "Compression completed. Review each original-file outcome above. Cleanup errors never authorize a permanent deletion fallback.".into(), true);
}

fn execute_batch(run: Arc<Run>, app: AppHandle, items: Vec<QueueItem>, parallel: usize) {
    let plans = match plan::prepare_cancellable(items, &run.cancel) { Ok(v) => v, Err(e) => { fail(&run, &app, e); return; } };
    let pending = Mutex::new(VecDeque::from(plans));
    let results = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for _ in 0..parallel {
            let pending = &pending; let results = &results; let run = &run; let app = &app;
            scope.spawn(move || loop {
                if run.cancel.load(Ordering::Acquire) { break; }
                let Some(plan) = locked(pending).pop_front() else { break; };
                let id = plan.item.id.clone(); let path = plan.item.path.clone();
                log(run, app, format!("Starting {path} ({} source entries)", plan.entries.len()));
                match execute::compress(&run.exe, plan, &run.cancel, status(run, app, &id)) {
                    Ok(verified) => {
                        { let mut snapshot = locked(&run.snapshot); if let Some(item) = snapshot.items.iter_mut().find(|i| i.id == id) { item.archive_path = Some(verified.archive.to_string_lossy().into_owned()); item.original_bytes = Some(verified.original_bytes); item.archive_bytes = Some(verified.archive_stamp.length); item.archive_reused = Some(verified.reused); } snapshot.revision += 1; }
                        log(run, app, format!("{} and verified {} — {} source bytes, {} archive bytes", if verified.reused { "Reused" } else { "Created" }, verified.archive.display(), verified.original_bytes, verified.archive_stamp.length));
                        locked(results).push(verified);
                    },
                    Err(e) => {
                        let state = if run.cancel.load(Ordering::Acquire) { "cancelled" } else if e.starts_with("Skipped:") { "skipped" } else { "failed" };
                        status(run, app, &id)(state, None, &e); log(run, app, format!("{path}: {e}"));
                    }
                }
            });
        }
    });
    let verified = results.into_inner().unwrap_or_else(|e| e.into_inner());
    if run.cancel.load(Ordering::Acquire) || verified.len() != locked(&run.snapshot).items.len() {
        *locked(&run.retained) = verified;
        fail(&run, &app, "The batch was cancelled, skipped, or failed to verify every item.".into());
        return;
    }
    *locked(&run.retained) = verified.clone();
    cleanup_batch(&run, &app, verified, None);
}
fn bundled_exe(app: &AppHandle) -> Result<PathBuf, String> {
    let installed = app.path().resource_dir().map_err(|e| e.to_string())?.join("7zip/7z.exe");
    if installed.is_file() { return Ok(installed); }
    #[cfg(debug_assertions)]
    { let development = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/7zip/7z.exe"); if development.is_file() { return Ok(development); } }
    Err("Bundled 7-Zip is missing. Repair or reinstall Zip Batch Compress; no originals were changed.".into())
}

#[tauri::command]
pub async fn start_queue(app: AppHandle, state: State<'_, CompressionState>, items: Vec<QueueItem>, parallel: usize, cleanup_confirmed: bool) -> Result<RunSnapshot, String> {
    if !(1..=6).contains(&parallel) { return Err("Parallel jobs must be between 1 and 6.".into()); }
    if items.is_empty() || items.len() > plan::MAX_ENTRIES { return Err("Choose at least one queue item.".into()); }
    for item in &items { item.settings.validate()?; }
    if !cleanup_confirmed && items.iter().any(|i| i.settings.original_action != "Keep originals") { return Err("Confirm the original-file actions and cloud deletion warning before starting.".into()); }
    let mut current = locked(&state.run);
    if current.as_ref().is_some_and(|r| active(&locked(&r.snapshot).state) || r.reviewing.load(Ordering::Acquire)) { return Err("A queue or source review is already running.".into()); }
    let snapshot = RunSnapshot { run_id: execute::token(), run_sequence: RUN_SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1, revision: 0, state: "running".into(), items: items.iter().map(|i| ItemSnapshot { id: i.id.clone(), path: i.path.clone(), state: "pending".into(), progress: Some(0), message: "Waiting".into(), archive_path: None, original_bytes: None, archive_bytes: None, archive_reused: None, cleanup_outcomes: Vec::new() }).collect(), logs: vec!["Queue started. Originals remain in place until every archive passes entry and extracted SHA-256 verification.".into()], started_at: now(), finished_at: None, parallel, cleanup_available: false, cleanup_count: 0 };
    let run = Arc::new(Run { snapshot: Mutex::new(snapshot.clone()), cancel: AtomicBool::new(false), reviewing: AtomicBool::new(false), retained: Mutex::new(Vec::new()), exe: bundled_exe(&app)? });
    *current = Some(run.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| execute_batch(run.clone(), app.clone(), items, parallel)));
        if result.is_err() { fail(&run, &app, "Native worker stopped unexpectedly. Published archives were retained for explicit re-verification.".into()); }
    });
    Ok(snapshot)
}

#[tauri::command]
pub fn get_queue_run(state: State<'_, CompressionState>) -> Option<RunSnapshot> { locked(&state.run).as_ref().map(|r| locked(&r.snapshot).clone()) }

#[tauri::command]
pub async fn get_recovery_records() -> Result<Vec<recovery::RecoveryRecord>, String> {
    tauri::async_runtime::spawn_blocking(recovery::get_recovery_records).await.map_err(|_| "Recovery inspection worker stopped. No cleanup was replayed.".to_owned())?
}

#[tauri::command]
pub async fn open_recovery(id: String) -> Result<recovery::RecoveryRecord, String> {
    tauri::async_runtime::spawn_blocking(move || recovery::open_recovery(&id)).await.map_err(|_| "Recovery inspection worker stopped. No originals were changed.".to_owned())?
}

#[tauri::command]
pub async fn restore_recovery(state: State<'_, CompressionState>, id: String) -> Result<recovery::RecoveryRecord, String> {
    // Serialize the restore claim with queue replacement and new cleanup work.
    // The record's native operation lock additionally protects against a live
    // handoff and other instances; restoration never confers delete authority.
    let restore_run = {
        let current = locked(&state.run);
        if let Some(run) = current.as_ref() {
            if active(&locked(&run.snapshot).state) || run.reviewing.swap(true, Ordering::AcqRel) { return Err("Wait for the active queue, source review, or restore before restoring a captured file.".into()); }
            Some(run.clone())
        } else { None }
    };
    tauri::async_runtime::spawn_blocking(move || {
        struct RestoreGuard(Option<Arc<Run>>);
        impl Drop for RestoreGuard { fn drop(&mut self) { if let Some(run) = &self.0 { run.reviewing.store(false, Ordering::Release); } } }
        let _guard = RestoreGuard(restore_run);
        recovery::restore_recovery(&id)
    }).await.map_err(|_| "Recovery restore worker stopped. Inspect the recorded paths before taking further action.".to_owned())?
}

#[tauri::command]
pub fn stop_queue(app: AppHandle, state: State<'_, CompressionState>) -> Result<RunSnapshot, String> {
    let run = locked(&state.run).clone().ok_or("There is no active queue.")?;
    { let mut snapshot = locked(&run.snapshot);
      if snapshot.state == "cleaning" { return Err("Confirmed original cleanup has already begun and cannot be cancelled safely. Remaining operations will finish with per-item outcomes.".into()); }
      if active(&snapshot.state) { run.cancel.store(true, Ordering::Release); snapshot.state = "cancelling".into(); snapshot.revision += 1; }
    }
    emit(&run, &app);
    let snapshot = locked(&run.snapshot).clone(); Ok(snapshot)
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CleanupScope { id: String, path: String }

#[tauri::command]
pub async fn review_originals(state: State<'_, CompressionState>, run_id: String, scope: Vec<CleanupScope>) -> Result<review::SourceReview, String> {
    let (run, originals) = {
        // Serialize review acquisition with queue replacement and cleanup.
        let current = locked(&state.run);
        let run = current.clone().ok_or("No verified run is available in this process. Verify archives again after restarting.")?;
        let snapshot = locked(&run.snapshot);
        if snapshot.run_id != run_id || active(&snapshot.state) { return Err("Wait for this verified run to finish before reviewing its sources.".into()); }
        if scope.len() != snapshot.items.len() || !snapshot.items.iter().all(|item| scope.iter().filter(|s| s.id == item.id && s.path == item.path).count() == 1) { return Err("The displayed queue does not match the verified run. Source review was not started.".into()); }
        let originals = locked(&run.retained).clone();
        if originals.is_empty() { return Err("No retained verified sources are available to compare in this run.".into()); }
        if run.reviewing.swap(true, Ordering::AcqRel) { return Err("A source review is already running.".into()); }
        drop(snapshot);
        (run, originals)
    };
    tauri::async_runtime::spawn_blocking(move || {
        struct ReviewGuard(Arc<Run>);
        impl Drop for ReviewGuard { fn drop(&mut self) { self.0.reviewing.store(false, Ordering::Release); } }
        let _guard = ReviewGuard(run);
        review::inspect(run_id, &originals, &AtomicBool::new(false))
    }).await.map_err(|_| "Source review worker stopped. Originals were not changed.".to_owned())?
}

fn claim_cleanup(state: &CompressionState, run_id: &str, scope: &[CleanupScope]) -> Result<(Arc<Run>, Vec<Verified>, RunSnapshot), String> {
    // Serialize this authority transition with start_queue and workspace
    // invalidation. A completed run cannot be replaced before it becomes active.
    let current = locked(&state.run);
    let run = current.clone().ok_or("No verified run is available in this process. Verify archives again after restarting.")?;
    let mut snapshot = locked(&run.snapshot);
    if run.reviewing.load(Ordering::Acquire) { return Err("Wait for the read-only source review to finish before cleanup.".into()); }
    if snapshot.run_id != run_id || snapshot.state != "completed" || !snapshot.cleanup_available { return Err("Cleanup authority is unavailable, stale, or belongs to a different run. Verify the complete queue again.".into()); }
    if scope.len() != snapshot.items.len() || !snapshot.items.iter().all(|item| scope.iter().filter(|s| s.id == item.id && s.path == item.path).count() == 1) { return Err("The displayed queue does not match the verified run. Originals retained.".into()); }
    let originals = locked(&run.retained).clone();
    snapshot.state = "running".into(); snapshot.cleanup_available = false; snapshot.finished_at = None; snapshot.revision += 1;
    let claimed = snapshot.clone();
    drop(snapshot);
    Ok((run, originals, claimed))
}

#[tauri::command]
pub async fn cleanup_originals(app: AppHandle, state: State<'_, CompressionState>, run_id: String, confirmed: bool, action: String, scope: Vec<CleanupScope>) -> Result<RunSnapshot, String> {
    if !confirmed || !["recycle", "delete"].contains(&action.as_str()) { return Err("Explicitly confirm a supported cleanup action.".into()); }
    if action == "delete" { return Err("Permanent deletion is unavailable: Windows permits new unarchived alternate streams during a default-stream lock. All originals were retained. Choose Keep originals or Move to subfolder.".into()); }
    let (run, originals, snapshot) = claim_cleanup(&state, &run_id, &scope)?;
    tauri::async_runtime::spawn_blocking(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut originals = originals;
            for item in &mut originals { item.plan.item.settings.original_action = "Recycle Bin".into(); }
            cleanup_batch(&run, &app, originals, Some(&action));
        }));
        if result.is_err() { fail(&run, &app, "Cleanup worker stopped unexpectedly; inspect per-item outcomes before retrying.".into()); }
    });
    Ok(snapshot)
}

#[tauri::command]
pub fn invalidate_queue_run(app: AppHandle, state: State<'_, CompressionState>) -> Result<(), String> {
    let current = locked(&state.run);
    if current.as_ref().is_some_and(|r| active(&locked(&r.snapshot).state) || r.reviewing.load(Ordering::Acquire)) { return Err("Wait for the active queue or source review before replacing this workspace.".into()); }
    if let Some(run) = current.as_ref() {
        { let mut snapshot = locked(&run.snapshot); snapshot.cleanup_available = false; snapshot.cleanup_count = 0; snapshot.revision += 1; }
        locked(&run.retained).clear();
        emit(run, &app);
    }
    Ok(())
}

#[cfg(test)] mod tests;
#[cfg(test)] mod qa_tests;
