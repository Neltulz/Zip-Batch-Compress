//! Read-only source comparison for a user's cleanup decision. This is a report,
//! never cleanup authority: a sequential scan cannot freeze future streams or
//! prove a path is outside every cloud-sync provider.
use std::{collections::{BTreeMap, HashSet}, fs, path::{Path, PathBuf}, sync::atomic::AtomicBool};
use serde::Serialize;
use super::{execute::Verified, native::{self, Stamp}, plan::{self, Entry}, process};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceReview {
    pub run_id: String,
    pub inspected_at: String,
    pub items: Vec<ItemReview>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemReview {
    pub id: String,
    pub path: String,
    pub archive_path: String,
    pub verified_entries: usize,
    pub inspected_entries: usize,
    pub unchanged_files: usize,
    pub complete: bool,
    pub changes: Vec<SourceChange>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceChange { pub path: String, pub kind: &'static str, pub detail: String }

struct Observed { stamp: Stamp, hash: Option<[u8; 32]>, issue: Option<String> }
fn finding(path: &Path, kind: &'static str, detail: impl Into<String>) -> SourceChange {
    SourceChange { path: path.to_string_lossy().into_owned(), kind, detail: detail.into() }
}
fn details(expected: &Entry, current: &Observed) -> Vec<&'static str> {
    let mut reasons = Vec::new();
    if !expected.stamp.identity(&current.stamp) { reasons.push("file identity changed"); }
    if expected.stamp.directory != current.stamp.directory { reasons.push("file/folder type changed"); }
    if expected.stamp.length != current.stamp.length { reasons.push("size changed"); }
    if expected.stamp.created != current.stamp.created || expected.stamp.modified != current.stamp.modified { reasons.push("timestamps changed"); }
    if !expected.stamp.directory && !current.stamp.directory && expected.hash.is_some() && current.hash.is_some() && expected.hash != current.hash { reasons.push("SHA-256 content changed"); }
    reasons
}

fn inspect_item(verified: &Verified, cancel: &AtomicBool) -> Result<ItemReview, String> {
    let plan = &verified.plan;
    let expected: BTreeMap<_, _> = plan.entries.iter().map(|entry| (entry.path.clone(), entry)).collect();
    let mut current = BTreeMap::new();
    let mut changes = Vec::new();
    let mut uncertain = Vec::new();
    let mut complete = true;
    let mut scheduled = plan.roots.len();
    // Retain directory handles while descending so a checked ancestor cannot
    // be replaced by a different reparse target during this traversal.
    enum Work { Visit(PathBuf), Leave }
    for root in &plan.roots {
        process::cancelled(cancel)?;
        let mut ancestor_guards = Vec::new();
        let ancestors = root.ancestors().skip(1).filter(|p| !p.as_os_str().is_empty()).collect::<Vec<_>>();
        let mut ancestry_error = None;
        for parent in ancestors.into_iter().rev() {
            match native::open(parent, false, false) {
                Ok(file) => ancestor_guards.push(file),
                Err(issue) => { ancestry_error = Some(issue); break; }
            }
        }
        if let Some(issue) = ancestry_error {
            changes.push(finding(root, "uncertain", issue)); uncertain.push(root.clone()); complete = false; continue;
        }
        let mut pending = vec![Work::Visit(root.clone())];
        let mut directories = Vec::new();
        while let Some(work) = pending.pop() {
            process::cancelled(cancel)?;
            let path = match work { Work::Leave => { directories.pop(); continue; }, Work::Visit(path) => path };
            if current.len() >= plan::MAX_ENTRIES {
                changes.push(finding(&path, "uncertain", "Review reached the 100,000-entry limit; remaining contents were not inspected."));
                uncertain.push(root.clone()); complete = false; break;
            }
            let mut guard = match native::open(&path, false, false) {
                Ok(file) => file,
                Err(issue) => {
                    if !native::exists(&path).unwrap_or(true) { continue; }
                    changes.push(finding(&path, "uncertain", issue)); uncertain.push(path); complete = false; continue;
                }
            };
            let stamp = match native::stamp(&guard) {
                Ok(stamp) => stamp,
                Err(issue) => { changes.push(finding(&path, "uncertain", issue)); uncertain.push(path); complete = false; continue; }
            };
            let mut issue = native::streams(&path).err();
            // Only existing manifest files need a content comparison. New files
            // are reported as additions without reading their content.
            let hash = if !stamp.directory && expected.contains_key(&path) {
                match process::hash(&mut guard, stamp.length, cancel, &|_| {}) {
                    Ok(hash) => Some(hash),
                    Err(error) => { process::cancelled(cancel)?; issue = Some(error); None }
                }
            } else { None };
            if native::stamp(&guard).map(|after| after != stamp).unwrap_or(true) { issue = Some("Source changed during the review.".into()); }
            if let Err(error) = native::streams(&path) { issue = Some(error); }
            if issue.is_some() { complete = false; }
            current.insert(path.clone(), Observed { stamp: stamp.clone(), hash, issue });
            if stamp.directory {
                let mut children = Vec::new();
                let mut scan_issue = None;
                match fs::read_dir(native::native_path(&path)) {
                    Ok(entries) => for entry in entries {
                        process::cancelled(cancel)?;
                        if scheduled >= plan::MAX_ENTRIES { scan_issue = Some("Review reached the 100,000-entry limit; further folder contents were not inspected.".into()); break; }
                        match entry {
                            Ok(entry) => { scheduled += 1; children.push(path.join(entry.file_name())); },
                            Err(issue) => { scan_issue = Some(format!("Cannot inspect folder contents: {issue}")); break; }
                        }
                    },
                    Err(issue) => { scan_issue = Some(format!("Cannot inspect folder contents: {issue}")); }
                }
                if let Some(issue) = scan_issue {
                    changes.push(finding(&path, "uncertain", issue)); uncertain.push(path); complete = false;
                }
                children.sort(); directories.push(guard); pending.push(Work::Leave);
                pending.extend(children.into_iter().rev().map(Work::Visit));
            }
        }
    }
    let mut unchanged_files = 0;
    let mut already_reported = changes.iter().map(|change| change.path.clone()).collect::<HashSet<_>>();
    for (path, entry) in &expected {
        process::cancelled(cancel)?;
        if let Some(observed) = current.get(path) {
            let reasons = details(entry, observed);
            if !reasons.is_empty() { changes.push(finding(path, "changed", reasons.join("; "))); }
            if let Some(issue) = &observed.issue { changes.push(finding(path, "uncertain", issue.clone())); }
            if !entry.stamp.directory && entry.hash.is_none() { changes.push(finding(path, "uncertain", "Verified source SHA-256 is unavailable.")); complete = false; }
            else if !entry.stamp.directory && reasons.is_empty() && observed.issue.is_none() && observed.hash == entry.hash { unchanged_files += 1; }
        } else if uncertain.iter().any(|parent| plan::nested(path, parent)) {
            // One folder error already explains its uninspected descendants.
            if already_reported.insert(path.to_string_lossy().into_owned()) && !uncertain.iter().any(|parent| parent != path && plan::nested(path, parent)) {
                changes.push(finding(path, "uncertain", "This source could not be inspected completely."));
            }
        } else { changes.push(finding(path, "missing", "Expected archived entry is no longer at its original path.")); }
    }
    for (path, observed) in &current {
        if !expected.contains_key(path) {
            changes.push(finding(path, "added", if observed.stamp.directory { "Folder was added after the verified manifest." } else { "File was added after the verified manifest; it is not covered by that archive." }));
            if let Some(issue) = &observed.issue { changes.push(finding(path, "uncertain", issue.clone())); }
        }
    }
    changes.sort_by(|a, b| a.path.cmp(&b.path).then(a.kind.cmp(b.kind)));
    Ok(ItemReview { id: plan.item.id.clone(), path: plan.item.path.clone(), archive_path: verified.archive.to_string_lossy().into_owned(), verified_entries: plan.entries.len(), inspected_entries: current.len(), unchanged_files, complete, changes })
}

pub fn inspect(run_id: String, originals: &[Verified], cancel: &AtomicBool) -> Result<SourceReview, String> {
    let items = originals.iter().map(|verified| inspect_item(verified, cancel)).collect::<Result<_, _>>()?;
    Ok(SourceReview { run_id, inspected_at: super::now(), items })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_metadata_still_reports_changed_content() {
        let stamp = Stamp { volume: 1, index: 2, length: 3, created: 4, modified: 5, directory: false };
        let expected = Entry { path: PathBuf::from("fixture"), name: "fixture".into(), stamp: stamp.clone(), hash: Some([1; 32]) };
        let current = Observed { stamp, hash: Some([2; 32]), issue: None };
        assert_eq!(details(&expected, &current), vec!["SHA-256 content changed"]);
    }

    #[test]
    fn source_review_lists_additions_removals_same_stamp_changes_and_unknown_streams() {
        use super::super::{execute, model::{Options, QueueItem, Settings}};
        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                assert_eq!(self.0.parent().unwrap(), std::env::temp_dir());
                assert!(self.0.file_name().unwrap().to_string_lossy().starts_with("zipbc-source-review-"));
                let _ = fs::remove_dir_all(native::native_path(&self.0));
            }
        }
        let fixture = Fixture(std::env::temp_dir().join(format!("zipbc-source-review-{}", execute::token())));
        fs::create_dir(&fixture.0).unwrap();
        let folder = fixture.0.join("source"); fs::create_dir(&folder).unwrap();
        let changed = folder.join("changed.txt");
        let missing = folder.join("missing.txt");
        let streams = folder.join("streams.txt");
        let unchanged = folder.join("unchanged.txt");
        for path in [&changed, &missing, &streams, &unchanged] { fs::write(path, b"original").unwrap(); }
        let item = QueueItem { id: "review-fixture".into(), path: folder.to_str().unwrap().into(), settings: Settings {
            compression: "Normal".into(), archive_format: "7z".into(), parallel: 1, original_action: "Keep originals".into(), conflict_action: "Rename new".into(), related_files: false,
            compression_options: Options::default(), originals_subfolder: None, archive_destination: None,
        } };
        let mut plan = plan::prepare(vec![item]).unwrap().remove(0);
        let cancel = AtomicBool::new(false);
        let status: execute::Status = std::sync::Arc::new(|_, _, _| {});
        drop(execute::lock_and_hash(&mut plan, false, &cancel, &status).unwrap());
        let expected = plan.entries.iter().find(|entry| entry.path == changed).unwrap().stamp.clone();
        fs::write(&changed, b"modified").unwrap();
        let guard = native::open(&changed, false, true).unwrap();
        assert_eq!(native::set_times(&guard, &expected).unwrap(), expected);
        drop(guard);
        fs::remove_file(&missing).unwrap();
        let added = folder.join("added.txt"); fs::write(&added, b"new original").unwrap();
        let stream = PathBuf::from(format!("{}:unarchived", streams.display()));
        fs::write(native::native_path(&stream), b"unknown stream retained").unwrap();
        let verified = Verified { archive: plan.archive.clone(), archive_stamp: expected, original_bytes: 32, reused: false, plan };
        let report = inspect_item(&verified, &cancel).unwrap();
        assert!(report.changes.iter().any(|change| change.kind == "added" && change.path == added.to_str().unwrap()));
        assert!(report.changes.iter().any(|change| change.kind == "missing" && change.path == missing.to_str().unwrap()));
        assert!(report.changes.iter().any(|change| change.kind == "changed" && change.path == changed.to_str().unwrap() && change.detail.contains("SHA-256 content changed")));
        assert!(report.changes.iter().any(|change| change.kind == "uncertain" && change.path == streams.to_str().unwrap() && change.detail.contains("Unarchived alternate data stream")));
        assert!(!report.complete);
        assert_eq!(report.unchanged_files, 1);
        assert_eq!(fs::read(&changed).unwrap(), b"modified");
        assert_eq!(fs::read(&added).unwrap(), b"new original");
        assert_eq!(fs::read(native::native_path(&stream)).unwrap(), b"unknown stream retained");
    }
}
