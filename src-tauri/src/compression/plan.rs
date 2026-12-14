use std::{collections::{BTreeMap, HashSet}, fs, path::{Path, PathBuf}, sync::atomic::AtomicBool};
use super::{model::{Destination, QueueItem}, native::{self, Stamp}, process};

pub const MAX_ENTRIES: usize = 100_000;
#[derive(Clone)]
pub struct Entry { pub path: PathBuf, pub name: String, pub stamp: Stamp, pub hash: Option<[u8; 32]> }
#[derive(Clone)]
pub struct Plan {
    pub item: QueueItem,
    pub parent: PathBuf,
    pub roots: Vec<PathBuf>,
    pub entries: Vec<Entry>,
    pub archive: PathBuf,
}
pub fn key(path: &Path) -> String { path.to_string_lossy().replace('/', "\\").to_lowercase() }
pub fn nested(path: &Path, parent: &Path) -> bool {
    let a = key(path); let b = key(parent);
    a == b || a.starts_with(&(b.trim_end_matches('\\').to_owned() + "\\"))
}
fn name(path: &Path) -> Result<&str, String> { path.file_name().and_then(|s| s.to_str()).ok_or_else(|| format!("Cannot represent filename: {}", path.display())) }

fn inventory(roots: &[PathBuf], parent: &Path, check: &dyn Fn() -> Result<(), String>) -> Result<Vec<Entry>, String> {
    check()?;
    let mut pending = roots.to_vec();
    let mut entries = Vec::new();
    while let Some(path) = pending.pop() {
        check()?;
        if entries.len() >= MAX_ENTRIES { return Err("The archive has too many entries (maximum 100,000).".into()); }
        native::checked_path(path.to_str().ok_or("Invalid path text.")?)?;
        let file = native::inspect(&path)?;
        let stamp = native::stamp(&file)?;
        native::streams(&path)?;
        if !stamp.directory && !file.metadata().map_err(|e| e.to_string())?.is_file() { return Err(format!("Unsupported file type: {}", path.display())); }
        let relative = path.strip_prefix(parent).map_err(|_| "Archive source escaped its parent.")?;
        let entry = Entry { path: path.clone(), name: relative.to_str().ok_or("Invalid archive entry text.")?.replace('\\', "/"), stamp: stamp.clone(), hash: None };
        if stamp.directory {
            let mut children = fs::read_dir(native::native_path(&path)).map_err(|e| format!("Cannot scan {}: {e}", path.display()))?.map(|entry| { check()?; entry.map(|e| path.join(e.file_name())).map_err(|e| e.to_string()) }).collect::<Result<Vec<_>, _>>()?;
            children.sort(); children.reverse();
            pending.extend(children);
        }
        entries.push(entry);
    }
    entries.sort_by(|a,b| a.name.cmp(&b.name));
    Ok(entries)
}

pub fn unchanged(plan: &Plan) -> Result<(), String> {
    unchanged_with_check(plan, &|| Ok(()))
}
pub fn unchanged_cancellable(plan: &Plan, cancel: &AtomicBool) -> Result<(), String> {
    unchanged_with_check(plan, &|| process::cancelled(cancel))
}
fn unchanged_with_check(plan: &Plan, check: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
    let current = inventory(&plan.roots, &plan.parent, check)?;
    if current.len() != plan.entries.len() || current.iter().zip(&plan.entries).any(|(a,b)| a.name != b.name || a.stamp != b.stamp) {
        return Err("Source contents, identity, size, or timestamps changed; all originals retained.".into());
    }
    Ok(())
}

const UT3: &[&str] = &[".ini", ".upk", "_Content.upk", "_Content_*.upk", "_LOC_*.upk", ".txt", "_Readme.txt", "_Readme_*.txt", "-Readme.txt", " Readme.txt"];
fn rule(path: &Path) -> (u8, &'static [&'static str]) {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() { "ut3" => (0, UT3), "upk" => (1, &[".ini"]), _ => (2, &[]) }
}
fn wildcard(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut i, mut j, mut star, mut resume) = (0, 0, None, 0);
    while j < t.len() {
        if i < p.len() && (p[i] == '?' || p[i] == t[j]) { i += 1; j += 1; }
        else if i < p.len() && p[i] == '*' { star = Some(i); i += 1; resume = j; }
        else if let Some(s) = star { resume += 1; j = resume; i = s + 1; }
        else { return false; }
    }
    while i < p.len() && p[i] == '*' { i += 1; }
    i == p.len()
}

pub fn prepare(items: Vec<QueueItem>) -> Result<Vec<Plan>, String> {
    prepare_with_check(items, &|| Ok(()))
}
pub fn prepare_cancellable(items: Vec<QueueItem>, cancel: &AtomicBool) -> Result<Vec<Plan>, String> {
    prepare_with_check(items, &|| process::cancelled(cancel))
}
fn prepare_with_check(items: Vec<QueueItem>, check: &dyn Fn() -> Result<(), String>) -> Result<Vec<Plan>, String> {
    check()?;
    if items.is_empty() || items.len() > MAX_ENTRIES { return Err("Choose between 1 and 100,000 queue items.".into()); }
    let mut ids = HashSet::new();
    let mut paths: Vec<PathBuf> = Vec::new();
    for item in &items {
        check()?;
        if item.id.is_empty() || !ids.insert(&item.id) { return Err("Queue identifiers must be unique.".into()); }
        item.settings.validate()?;
        let path = native::checked_path(&item.path)?;
        if path.file_name().is_none() { return Err("A drive or share root cannot be compressed as one item.".into()); }
        native::check_ancestors(&path)?;
        native::path_stamp(&path)?;
        if paths.iter().any(|p| nested(&path, p) || nested(p, &path)) { return Err("Queued sources overlap. Queue a folder or its contents separately.".into()); }
        paths.push(path);
    }
    let primary_keys: HashSet<_> = paths.iter().map(|p| key(p)).collect();
    let mut claimed = primary_keys.clone();
    let mut companions: BTreeMap<usize, Vec<PathBuf>> = BTreeMap::new();
    let mut order: Vec<_> = (0..items.len()).collect();
    order.sort_by_key(|i| (rule(&paths[*i]).0, std::cmp::Reverse(paths[*i].file_stem().map(|s| s.len()).unwrap_or(0)), key(&paths[*i])));
    for index in order {
        check()?;
        let primary = &paths[index];
        if !items[index].settings.related_files || native::path_stamp(primary)?.directory { continue; }
        let patterns = rule(primary).1;
        if patterns.is_empty() { continue; }
        let parent = primary.parent().ok_or("Source has no parent.")?;
        let stem = primary.file_stem().and_then(|s| s.to_str()).ok_or("Invalid primary filename.")?;
        let mut candidates = fs::read_dir(native::native_path(parent)).map_err(|e| format!("Cannot scan related files: {e}"))?.map(|e| { check()?; e.map(|e| parent.join(e.file_name())).map_err(|e| e.to_string()) }).collect::<Result<Vec<_>, _>>()?;
        candidates.sort();
        // Exact patterns first, then suffix/wildcard patterns, as in v2.2.
        let mut patterns = patterns.to_vec();
        patterns.sort_by_key(|p| p.contains(['*', '?']));
        for pattern in patterns {
            let pattern = format!("{stem}{pattern}");
            for candidate in &candidates {
                check()?;
                if claimed.contains(&key(candidate)) || paths.iter().any(|p| nested(candidate, p)) || !wildcard(&pattern, name(candidate)?) { continue; }
                let stamp = native::path_stamp(candidate)?;
                if stamp.directory { continue; }
                claimed.insert(key(candidate));
                companions.entry(index).or_default().push(candidate.clone());
            }
        }
    }
    let mut plans = Vec::new();
    let mut identities = HashSet::new();
    for (index, item) in items.into_iter().enumerate() {
        check()?;
        let primary = paths[index].clone();
        let parent = primary.parent().ok_or("Source has no parent folder.")?.to_owned();
        let destination = match &item.settings.archive_destination {
            None | Some(Destination::Source) => parent.clone(),
            Some(Destination::Subfolder { path }) => parent.join(path),
            Some(Destination::Custom { path }) => native::checked_path(path)?,
        };
        if paths.iter().any(|p| nested(&destination, p)) { return Err("Archive destinations cannot be inside any queued source folder or source file.".into()); }
        let archive = destination.join(format!("{}.{}", name(&primary)?, item.settings.archive_format));
        let mut roots = vec![primary];
        roots.extend(companions.remove(&index).unwrap_or_default());
        let entries = inventory(&roots, &parent, check)?;
        for entry in &entries {
            if !identities.insert((entry.stamp.volume, entry.stamp.index)) { return Err("Two selected source entries refer to the same file identity; originals retained.".into()); }
        }
        plans.push(Plan { item, parent, roots, entries, archive });
    }
    for plan in &plans {
        check()?;
        if plans.iter().flat_map(|p| &p.roots).any(|p| nested(&plan.archive, p)) { return Err("Archive output overlaps a selected source or companion.".into()); }
        if plan.item.settings.original_action.starts_with("Move") {
            let destination = plan.parent.join(plan.item.settings.originals_subfolder.as_deref().unwrap_or("_UNCOMPRESSED"));
            if plans.iter().flat_map(|p| &p.roots).any(|p| nested(&destination, p)) { return Err("Originals destination is inside a queued source; originals retained.".into()); }
        }
    }
    Ok(plans)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test] fn literal_and_wildcard_companions() {
        assert!(wildcard("DM-Deck_Content_*.upk", "dm-deck_content_A.upk"));
        assert!(wildcard("x?.ini", "x1.ini"));
        assert!(!wildcard("Map.ini", "MapX.ini"));
        assert!(!wildcard("Map*.ini", "Map.txt"));
    }

    #[test] fn cancellation_precedes_source_access() {
        let cancelled = AtomicBool::new(true);
        let error = prepare_cancellable(Vec::new(), &cancelled).err().unwrap();
        assert!(error.contains("Cancelled"));
        let error = inventory(&[PathBuf::from("unavailable")], Path::new(""), &|| process::cancelled(&cancelled)).err().unwrap();
        assert!(error.contains("Cancelled"));
    }

    #[test] fn inventory_checks_cancellation_between_directory_entries() {
        struct Fixture(PathBuf);
        impl Drop for Fixture {
            fn drop(&mut self) {
                assert_eq!(self.0.parent().unwrap(), std::env::temp_dir());
                assert!(self.0.file_name().unwrap().to_string_lossy().starts_with("zipbc-plan-cancel-"));
                let _ = fs::remove_dir_all(native::native_path(&self.0));
            }
        }
        let fixture = Fixture(std::env::temp_dir().join(format!("zipbc-plan-cancel-{}", super::super::execute::token())));
        fs::create_dir(&fixture.0).unwrap();
        for index in 0..12 { fs::write(fixture.0.join(format!("{index}.txt")), b"disposable").unwrap(); }
        let checks = Cell::new(0);
        let check = || {
            checks.set(checks.get() + 1);
            if checks.get() >= 5 { Err("Cancelled during directory scan".into()) } else { Ok(()) }
        };
        let error = inventory(&[fixture.0.clone()], fixture.0.parent().unwrap(), &check).err().unwrap();
        assert!(error.contains("Cancelled during directory scan"));
        assert_eq!(checks.get(), 5);
        assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 12);
    }
}
