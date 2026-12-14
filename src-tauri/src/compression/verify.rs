use std::{collections::{BTreeMap, HashSet}, fs::File, path::Path, sync::atomic::AtomicBool};
use super::{native::{self, Stamp}, plan::Entry, process::{self, Output, Progress}};

fn normalized(name: &str) -> Result<String, String> {
    let name = name.replace('\\', "/");
    let name = name.trim_end_matches('/');
    if name.is_empty() || name.starts_with('/') || name.contains(':') || name.split('/').any(|p| p.is_empty() || p == "." || p == "..") { return Err("Unsafe archive entry path; original retained.".into()); }
    Ok(name.to_owned())
}
pub fn entries(listing: &str, expected: &[Entry]) -> Result<(), String> {
    // The archive's own Path header may contain this text. Only a whole delimiter
    // line separates the header from entries; filenames must remain literal data.
    let mut lines = listing.lines();
    if !lines.by_ref().any(|line| line == "----------") { return Err("Archive entry listing is missing its delimiter.".into()); }
    let listing = lines.collect::<Vec<_>>().join("\n");
    let mut actual = BTreeMap::new();
    for block in listing.split("\n\n") {
        if block.trim().is_empty() { continue; }
        let mut fields = BTreeMap::new();
        for line in block.lines() {
            if let Some((key, value)) = line.split_once(" = ") { if fields.insert(key, value).is_some() { return Err("Ambiguous duplicate archive entry field.".into()); } }
        }
        let name = normalized(fields.get("Path").ok_or("Archive entry has no path.")?)?;
        if fields.get("Anti") == Some(&"+") || fields.get("Encrypted") == Some(&"+") || fields.contains_key("Symbolic Link") || fields.contains_key("Hard Link") { return Err("Archive contains an unsupported link, anti-item, or encrypted entry.".into()); }
        let attributes = fields.get("Attributes").copied().unwrap_or("");
        let mut unix_directory = None;
        for token in attributes.split_whitespace() {
            if token.len() >= 10 && token.as_bytes()[1..].iter().all(|c| b"rwxstST-+".contains(c)) {
                // Some ZIP writers store permissions without POSIX file-type bits.
                // 7-Zip renders that unspecified type as '0', not a special file.
                match token.as_bytes()[0] { b'0' => {}, b'-' => unix_directory = Some(false), b'd' => unix_directory = Some(true), _ => return Err("Archive contains a Unix link or special-file type; originals retained.".into()) }
            } else if token.chars().any(|c| c.is_ascii_lowercase()) || token.contains('L') {
                return Err("Archive contains an unsupported reparse or special-file attribute; originals retained.".into());
            }
        }
        // Unknown DOS bits are printed as an eight-digit hexadecimal word;
        // its hexadecimal D is not the named DIRECTORY attribute.
        let dos_directory = attributes.split_whitespace().any(|a| !(a.len() == 8 && a.bytes().all(|c| c.is_ascii_hexdigit())) && a.contains('D'));
        let directory = fields.get("Folder") == Some(&"+") || dos_directory || unix_directory == Some(true);
        if let Some(is_directory) = unix_directory { if is_directory != directory { return Err("Archive entry type attributes disagree.".into()); } }
        let length = fields.get("Size").map(|n| n.parse::<u64>().map_err(|_| "Invalid archive entry size.")).transpose()?.unwrap_or(0);
        if actual.insert(name, (directory, length)).is_some() { return Err("Archive contains duplicate entries.".into()); }
    }
    let wanted: BTreeMap<_, _> = expected.iter().map(|e| (e.name.clone(), (e.stamp.directory, if e.stamp.directory { 0 } else { e.stamp.length }))).collect();
    if actual != wanted { return Err("Archive entries do not exactly match the expected names, types, and sizes; originals retained.".into()); }
    Ok(())
}

pub fn archive(exe: &Path, directory: &Path, path: &Path, manifest: &[Entry], cancel: &AtomicBool, progress: Progress) -> Result<Stamp, String> {
    archive_with_guard(exe, directory, path, manifest, cancel, progress).map(|(stamp, _)| stamp)
}

/// Fingerprint the exact compressed bytes while the verification reader still
/// excludes writers. Publication must compare this under its own mutation lock.
pub fn archive_with_digest(exe: &Path, directory: &Path, path: &Path, manifest: &[Entry], cancel: &AtomicBool, progress: Progress) -> Result<(Stamp, [u8; 32]), String> {
    let (stamp, mut guard) = archive_with_guard(exe, directory, path, manifest, cancel, progress)?;
    let digest = process::hash(&mut guard, stamp.length, cancel, &|_| {})?;
    if native::stamp(&guard)? != stamp { return Err("Archive changed while fingerprinting verified content.".into()); }
    Ok((stamp, digest))
}

fn archive_with_guard(exe: &Path, directory: &Path, path: &Path, manifest: &[Entry], cancel: &AtomicBool, progress: Progress) -> Result<(Stamp, File), String> {
    native::check_ancestors(path)?;
    let guard = native::open(path, false, false)?;
    let before = native::stamp(&guard)?;
    if before.directory { return Err("Archive path is a directory.".into()); }
    let archive = native::native_path(path).to_str().ok_or("Invalid archive path text.")?.to_owned();
    let format = path.extension().and_then(|e| e.to_str()).filter(|e| ["7z", "zip"].contains(e)).ok_or("Unsupported expected archive format.")?;
    let listing = process::run(exe, directory, &["l".into(), format!("-t{format}"), "-slt".into(), "-sccUTF-8".into(), "-bsp0".into(), "--".into(), archive.clone()], None, cancel, progress.clone())?;
    if let Output::Text(listing) = listing { entries(&listing, manifest)?; } else { return Err("Archive listing unavailable.".into()); }
    let parents: HashSet<_> = manifest.iter().filter_map(|e| e.name.rsplit_once('/').map(|(parent,_)| parent)).collect();
    // A zero-byte stdout hash alone cannot distinguish an empty entry from no selection.
    // Check terminal empty directories too, and require the CLI's affirmative match result.
    let files: Vec<_> = manifest.iter().filter(|e| !e.stamp.directory || !parents.contains(e.name.as_str())).collect();
    for (index, entry) in files.iter().enumerate() {
        let expected = if entry.stamp.directory { use sha2::Digest; sha2::Sha256::digest([]).into() } else { entry.hash.ok_or("Source SHA-256 was not recorded.")? };
        let result = process::run(exe, directory, &["x".into(), format!("-t{format}"), "-so".into(), "-sccUTF-8".into(), "-bso2".into(), "-bse2".into(), "-bsp0".into(), "-spd".into(), "--".into(), archive.clone(), entry.name.replace('/', "\\")], Some(entry.stamp.length), cancel, std::sync::Arc::new(|_| {}))?;
        match result { Output::Hash(actual) if actual == expected => {}, _ => return Err(format!("Extracted SHA-256 mismatch for {}; originals retained.", entry.name)) }
        progress((((index + 1) * 100) / files.len()) as u8);
    }
    if native::stamp(&guard)? != before || native::path_stamp(path)? != before { return Err("Archive changed during verification.".into()); }
    Ok((before, guard))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn blocks_traversal() {
        assert!(normalized("../bad").is_err()); assert!(normalized("C:\\bad").is_err()); assert!(normalized("a/./b").is_err());
        assert_eq!(normalized("folder\\file.txt").unwrap(), "folder/file.txt");
    }
    #[test] fn rejects_unix_links_and_special_types_in_zip_attributes() {
        for mode in ["lrwxrwxrwx", "brw-rw----", "crw-rw----", "prw-r--r--", "srwxr-xr-x"] {
            let listing = format!("----------\nPath = file\nSize = 6\nFolder = -\nAttributes =  {mode}\n\n");
            assert!(entries(&listing, &[]).err().unwrap().contains("link") || entries(&listing, &[]).err().unwrap().contains("special"));
        }
    }
}
