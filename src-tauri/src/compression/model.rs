use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QueueItem {
    pub id: String,
    pub path: String,
    pub settings: Settings,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub compression: String,
    #[serde(default = "default_format")]
    pub archive_format: String,
    pub parallel: usize,
    pub original_action: String,
    pub conflict_action: String,
    pub related_files: bool,
    #[serde(default)]
    pub compression_options: Options,
    pub originals_subfolder: Option<String>,
    pub archive_destination: Option<Destination>,
}
fn default_format() -> String { "7z".into() }

#[derive(Clone, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase", deny_unknown_fields)]
pub enum Destination { Source, Subfolder { path: String }, Custom { path: String } }

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub method: String,
    pub dictionary_size: String,
    pub word_size: String,
    pub ppmd_memory: String,
    pub ppmd_order: String,
    pub solid_mode: String,
    pub threads: String,
}
impl Default for Options {
    fn default() -> Self {
        Self { method: "Automatic".into(), dictionary_size: "Automatic".into(), word_size: "Automatic".into(), ppmd_memory: "Automatic".into(), ppmd_order: "Automatic".into(), solid_mode: "Automatic".into(), threads: "Automatic".into() }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupOutcome {
    pub path: String,
    pub state: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recovery_id: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSnapshot {
    pub id: String,
    pub path: String,
    pub state: String,
    pub progress: Option<u8>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archive_reused: Option<bool>,
    pub cleanup_outcomes: Vec<CleanupOutcome>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSnapshot {
    pub run_id: String,
    pub run_sequence: u64,
    pub revision: u64,
    pub state: String,
    pub items: Vec<ItemSnapshot>,
    pub logs: Vec<String>,
    pub started_at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<String>,
    pub parallel: usize,
    pub cleanup_available: bool,
    pub cleanup_count: usize,
}

pub fn subfolder(value: &str) -> Result<(), String> {
    let stem = value.split('.').next().unwrap_or("").to_ascii_uppercase();
    if value.is_empty() || value.encode_utf16().count() > 255 || value.ends_with(['.', ' ']) || value.chars().any(|c| c.is_control() || "<>:\"/\\|?*".contains(c)) || matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && matches!(stem.as_bytes()[3], b'1'..=b'9')) {
        return Err("Use a single valid subfolder name.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::subfolder;

    #[test]
    fn subfolder_length_uses_windows_utf16_units() {
        assert!(subfolder(&"a".repeat(255)).is_ok());
        assert!(subfolder(&"a".repeat(256)).is_err());
        assert!(subfolder(&"\u{6587}".repeat(255)).is_ok());
        assert!(subfolder(&"\u{6587}".repeat(256)).is_err());
        assert!(subfolder(&format!("{}a", "\u{1f4e6}".repeat(127))).is_ok());
        assert!(subfolder(&"\u{1f4e6}".repeat(128)).is_err());
    }
}

impl Settings {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=6).contains(&self.parallel) { return Err("Parallel jobs must be between 1 and 6.".into()); }
        if !["Keep originals", "Move to subfolder", "Move to _UNCOMPRESSED", "Recycle Bin"].contains(&self.original_action.as_str()) { return Err("Unsupported original-file action.".into()); }
        if !["Rename new", "Skip", "Verify and reuse existing"].contains(&self.conflict_action.as_str()) { return Err("Unsupported conflict action.".into()); }
        if self.original_action.starts_with("Move") { subfolder(self.originals_subfolder.as_deref().unwrap_or("_UNCOMPRESSED"))?; }
        if let Some(Destination::Subfolder { path }) = &self.archive_destination { subfolder(path)?; }
        self.arguments().map(|_| ())
    }

    pub fn arguments(&self) -> Result<Vec<String>, String> {
        let level = match self.compression.as_str() { "Store" => 0, "Fastest" => 1, "Fast" => 3, "Normal" => 5, "Max" => 7, "Ultra" => 9, _ => return Err("Invalid compression level.".into()) };
        let zip = self.archive_format == "zip";
        if !zip && self.archive_format != "7z" { return Err("Only 7z and zip archives are supported.".into()); }
        let o = &self.compression_options;
        let method = match o.method.as_str() {
            "Automatic" => if zip { "Deflate" } else { "LZMA2" },
            "LZMA2" | "LZMA" | "PPMd" | "BZip2" | "Deflate" | "Deflate64" => o.method.as_str(),
            _ => return Err("Invalid compression method.".into()),
        };
        if (zip && method == "LZMA2") || (!zip && method == "Deflate64") { return Err("The compression method is unavailable for this archive format.".into()); }
        let mut args = vec![format!("-t{}", self.archive_format), format!("-mx={level}")];
        if level != 0 {
            let prefix = if zip { "-mm=" } else { "-m0=" };
            args.push(format!("{prefix}{method}"));
        }
        fn member(value: &str, allowed: &[&str]) -> Result<(), String> {
            if allowed.contains(&value) { Ok(()) } else { Err("Invalid advanced compression option.".into()) }
        }
        member(&o.dictionary_size, &["Automatic", "1 MB", "4 MB", "16 MB", "32 MB", "64 MB", "128 MB", "256 MB"])?;
        member(&o.word_size, &["Automatic", "16", "32", "64", "128", "273"])?;
        member(&o.ppmd_memory, &["Automatic", "16 MB", "32 MB", "64 MB", "128 MB", "256 MB"])?;
        member(&o.ppmd_order, &["Automatic", "4", "6", "8", "12", "16"])?;
        member(&o.solid_mode, &["Automatic", "Non-solid", "Solid"])?;
        member(&o.threads, &["Automatic", "1", "2", "4", "8", "16"])?;
        if level != 0 {
            if matches!(method, "LZMA" | "LZMA2") {
                if o.dictionary_size != "Automatic" { args.push(format!("-m{}d={}m", if zip { "" } else { "0" }, o.dictionary_size.split(' ').next().unwrap_or(""))); }
                if o.word_size != "Automatic" { args.push(format!("-m{}fb={}", if zip { "" } else { "0" }, o.word_size)); }
            }
            if method == "PPMd" {
                if o.ppmd_memory != "Automatic" { args.push(format!("-m{}mem={}m", if zip { "" } else { "0" }, o.ppmd_memory.split(' ').next().unwrap_or(""))); }
                if o.ppmd_order != "Automatic" { args.push(format!("-m{}o={}", if zip { "" } else { "0" }, o.ppmd_order)); }
            }
            if o.threads != "Automatic" && method != "PPMd" { args.push(format!("-mmt={}", o.threads)); }
        }
        if !zip {
            if o.solid_mode == "Solid" { args.push("-ms=on".into()); }
            if o.solid_mode == "Non-solid" { args.push("-ms=off".into()); }
            args.extend(["-mtc=on".into(), "-mtm=on".into()]);
        } else { args.push("-mtc=on".into()); }
        Ok(args)
    }
}
