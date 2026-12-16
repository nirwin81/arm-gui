//! Turns the options chosen in the GUI into an `arm` argument list, and checks
//! them against the same rules `arm` enforces so problems are shown before a
//! run instead of as a usage error.

use serde::{Deserialize, Serialize};

/// Highest rating-location number used when `arm -l` could not be read.
pub const DEFAULT_MAX_LOCATION: u32 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CheckMode {
    #[default]
    None,
    /// `-c`
    Check,
    /// `-cd`
    CheckDiff,
}

/// The location used for files with one extension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtLocation {
    /// Without a leading dot, e.g. `mp3`.
    pub ext: String,
    pub location: u32,
}

/// The value of `-w` or `-sr`: one location for every file (`other` alone,
/// e.g. `-w 6`), or a location per file extension plus an optional one for
/// all other files (`-w mp3:1,flac:6,8`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LocationPlan {
    pub by_type: Vec<ExtLocation>,
    /// The bare location number: every file, or every file whose extension
    /// is not in `by_type`.
    pub other: Option<u32>,
}

impl LocationPlan {
    /// One location for every file.
    #[cfg(test)]
    pub fn all(location: u32) -> Self {
        Self { by_type: Vec::new(), other: Some(location) }
    }

    pub fn is_empty(&self) -> bool {
        self.by_type.is_empty() && self.other.is_none()
    }

    fn ext(e: &str) -> String {
        e.trim().trim_start_matches('.').to_ascii_lowercase()
    }

    /// The location used for files with this extension.
    fn location_for(&self, ext: &str) -> Option<u32> {
        self.by_type
            .iter()
            .find(|t| Self::ext(&t.ext) == ext)
            .map(|t| t.location)
            .or(self.other)
    }

    /// The argument `arm` takes, e.g. `mp3:1,flac:6,8`.
    pub fn to_arg(&self) -> String {
        self.by_type
            .iter()
            .map(|t| format!("{}:{}", Self::ext(&t.ext), t.location))
            .chain(self.other.map(|n| n.to_string()))
            .collect::<Vec<_>>()
            .join(",")
    }

    /// Range and duplicate problems, each prefixed with `what`.
    fn validate(&self, what: &str, max_location: u32, errs: &mut Vec<String>) {
        let in_range = |n: u32| (1..=max_location).contains(&n);
        if let Some(n) = self.other.filter(|&n| !in_range(n)) {
            errs.push(format!("{what} location {n} is not between 1 and {max_location}."));
        }
        let mut seen = std::collections::HashSet::new();
        for t in &self.by_type {
            let ext = Self::ext(&t.ext);
            if ext.is_empty() {
                errs.push(format!("{what}: a file type has no extension."));
            } else if !seen.insert(ext.clone()) {
                errs.push(format!("{what}: .{ext} files are listed more than once."));
            }
            if !in_range(t.location) {
                errs.push(format!(
                    "{what} location {} for .{ext} files is not between 1 and {max_location}.",
                    t.location
                ));
            }
        }
    }
}

/// Everything the user can pick in the options panel. Deserialised from the
/// JSON object the QML side sends.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunOptions {
    /// `true` for `-sd`, `false` for `-sf`.
    pub source_is_dir: bool,
    pub source_path: String,
    pub check_mode: CheckMode,
    /// `-w <plan>` when set.
    pub write: Option<LocationPlan>,
    /// `-sr <plan>` when set.
    pub only: Option<LocationPlan>,
    /// `-dd <DIR>` when non-empty.
    pub dest_dir: String,
    /// `-dr`
    pub replace_existing: bool,
    /// `-t`
    pub test_run: bool,
}

impl RunOptions {
    fn dest(&self) -> Option<&str> {
        let d = self.dest_dir.trim();
        (!d.is_empty()).then_some(d)
    }

    fn source(&self) -> &str {
        self.source_path.trim()
    }

    fn writing(&self) -> bool {
        self.write.is_some()
    }

    /// True when this run would modify the user's original files.
    pub fn modifies_originals(&self) -> bool {
        self.writing() && !self.test_run && self.dest().is_none()
    }

    /// Problems that would make `arm` refuse to run (or make no sense). Empty
    /// when the options are valid. `max_location` is the highest number shown
    /// by `arm -l`.
    pub fn validate(&self, max_location: u32) -> Vec<String> {
        let mut errs = Vec::new();
        let src = self.source();
        if src.is_empty() {
            errs.push(format!(
                "Choose a source {}.",
                if self.source_is_dir { "folder" } else { "file" }
            ));
        } else {
            let p = std::path::Path::new(src);
            if self.source_is_dir && !p.is_dir() {
                errs.push("The source folder does not exist.".into());
            } else if !self.source_is_dir && !p.is_file() {
                errs.push("The source file does not exist.".into());
            }
        }
        if self.check_mode == CheckMode::None && !self.writing() {
            errs.push("Choose an action: check, check differences, or write.".into());
        }
        if let Some(w) = &self.write {
            if w.is_empty() {
                errs.push("Choose a location to write to for at least one file type.".into());
            }
            w.validate("Write", max_location, &mut errs);
        }
        if let Some(o) = &self.only {
            if o.is_empty() {
                errs.push("Choose a rating source location for at least one file type.".into());
            }
            o.validate("Rating source", max_location, &mut errs);
        }
        if let (Some(w), Some(o)) = (&self.write, &self.only) {
            same_read_and_write(w, o, &mut errs);
        }
        if !self.writing() {
            if self.dest().is_some() {
                errs.push("Saving to a folder only applies when writing ratings.".into());
            }
            if self.test_run {
                errs.push("A test run only applies when writing ratings.".into());
            }
        }
        if self.replace_existing && self.dest().is_none() {
            errs.push("\"Replace existing files\" needs a destination folder.".into());
        }
        if let (Some(dest), false) = (self.dest(), src.is_empty()) {
            if self.source_is_dir && same_path(dest, src) {
                errs.push("The destination folder must not be the source folder.".into());
            }
        }
        errs
    }

    /// The argument list (without the program name).
    pub fn to_args(&self) -> Vec<String> {
        let mut a: Vec<String> = Vec::new();
        a.push(if self.source_is_dir { "-sd" } else { "-sf" }.into());
        a.push(self.source().into());
        match self.check_mode {
            CheckMode::None => {}
            CheckMode::Check => a.push("-c".into()),
            CheckMode::CheckDiff => a.push("-cd".into()),
        }
        if let Some(w) = &self.write {
            a.push("-w".into());
            a.push(w.to_arg());
        }
        if let Some(o) = &self.only {
            a.push("-sr".into());
            a.push(o.to_arg());
        }
        if self.writing() {
            if let Some(d) = self.dest() {
                a.push("-dd".into());
                a.push(d.into());
                if self.replace_existing {
                    a.push("-dr".into());
                }
            }
            if self.test_run {
                a.push("-t".into());
            }
        }
        a
    }
}

/// `arm` refuses to read a file's rating from the location it writes it to.
/// Checked the same way: for every extension either plan names, and for the
/// files neither names.
fn same_read_and_write(w: &LocationPlan, o: &LocationPlan, errs: &mut Vec<String>) {
    let mut exts: Vec<String> = Vec::new();
    for t in w.by_type.iter().chain(&o.by_type) {
        let e = LocationPlan::ext(&t.ext);
        if !exts.contains(&e) {
            exts.push(e);
        }
    }
    let single = w.by_type.is_empty() && o.by_type.is_empty();
    for ext in &exts {
        if let (Some(a), Some(b)) = (w.location_for(ext), o.location_for(ext)) {
            if a == b {
                errs.push(format!(
                    "Location {a} is both the rating source and the write location for .{ext} files."
                ));
            }
        }
    }
    if let (Some(a), Some(b)) = (w.other, o.other) {
        if a == b {
            errs.push(if single {
                "The location to read from is the same as the one to write to.".into()
            } else {
                format!("Location {a} is both the rating source and the write location for other files.")
            });
        }
    }
}

fn same_path(a: &str, b: &str) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => std::path::Path::new(a) == std::path::Path::new(b),
    }
}

/// Quote one argument for display in a shell-like command preview.
pub fn shell_quote(s: &str) -> String {
    let safe = !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:=+,@%~\\".contains(c));
    if safe {
        s.to_string()
    } else if cfg!(windows) {
        format!("\"{}\"", s.replace('"', "\\\""))
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

/// A copy-pasteable command line for display.
pub fn command_preview(program: &str, args: &[String]) -> String {
    std::iter::once(program)
        .chain(args.iter().map(String::as_str))
        .map(shell_quote)
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn audio_dir() -> String {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/audio").to_string()
    }
    fn audio_file() -> String {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/audio/A/one.flac").to_string()
    }
    fn base() -> RunOptions {
        RunOptions {
            source_is_dir: true,
            source_path: audio_dir(),
            check_mode: CheckMode::Check,
            ..Default::default()
        }
    }

    #[test]
    fn check_dir_is_valid() {
        let o = base();
        assert!(o.validate(18).is_empty());
        assert_eq!(o.to_args(), vec!["-sd".to_string(), audio_dir(), "-c".into()]);
    }

    #[test]
    fn file_source() {
        let o = RunOptions {
            source_is_dir: false,
            source_path: audio_file(),
            check_mode: CheckMode::CheckDiff,
            ..Default::default()
        };
        assert!(o.validate(18).is_empty());
        assert_eq!(o.to_args(), vec!["-sf".to_string(), audio_file(), "-cd".into()]);
    }

    #[test]
    fn source_kind_must_match() {
        let mut o = base();
        o.source_is_dir = false; // a dir given as file
        assert_eq!(o.validate(18).len(), 1);
        o.source_path = String::new();
        assert!(o.validate(18)[0].contains("Choose a source file"));
    }

    #[test]
    fn needs_an_action() {
        let mut o = base();
        o.check_mode = CheckMode::None;
        assert!(o.validate(18).iter().any(|e| e.contains("Choose an action")));
        o.write = Some(LocationPlan::all(2));
        assert!(o.validate(18).is_empty());
        assert_eq!(o.to_args()[2..], ["-w", "2"]);
    }

    #[test]
    fn location_range() {
        let mut o = base();
        o.write = Some(LocationPlan::all(19));
        o.only = Some(LocationPlan::all(0));
        assert_eq!(o.validate(18).len(), 2);
        assert!(o.validate(19).len() == 1);
    }

    #[test]
    fn dd_and_t_require_write() {
        let mut o = base();
        o.dest_dir = "/tmp/out".into();
        o.test_run = true;
        let errs = o.validate(18);
        assert_eq!(errs.len(), 2, "{errs:?}");
        // and they are never emitted without -w
        assert!(!o.to_args().contains(&"-dd".to_string()));
        assert!(!o.to_args().contains(&"-t".to_string()));
    }

    #[test]
    fn dr_requires_dd() {
        let mut o = base();
        o.write = Some(LocationPlan::all(1));
        o.replace_existing = true;
        assert!(o.validate(18).iter().any(|e| e.contains("destination")));
        o.dest_dir = "/tmp/out".into();
        assert!(o.validate(18).is_empty());
        assert_eq!(
            o.to_args()[3..],
            ["-w", "1", "-dd", "/tmp/out", "-dr"]
        );
    }

    #[test]
    fn full_write_args_order() {
        let o = RunOptions {
            check_mode: CheckMode::CheckDiff,
            write: Some(LocationPlan::all(6)),
            only: Some(LocationPlan::all(8)),
            dest_dir: " /tmp/o ".into(),
            test_run: true,
            ..base()
        };
        assert!(o.validate(18).is_empty());
        assert_eq!(
            o.to_args()[2..],
            ["-cd", "-w", "6", "-sr", "8", "-dd", "/tmp/o", "-t"]
        );
        assert!(!o.modifies_originals());
    }

    #[test]
    fn dest_not_source() {
        let mut o = base();
        o.write = Some(LocationPlan::all(1));
        o.dest_dir = audio_dir();
        assert!(o.validate(18).iter().any(|e| e.contains("must not be the source")));
    }

    #[test]
    fn same_read_and_write_location() {
        let mut o = base();
        o.write = Some(LocationPlan::all(3));
        o.only = Some(LocationPlan::all(3));
        assert_eq!(o.validate(18).len(), 1);
    }

    #[test]
    fn modifies_originals() {
        let mut o = base();
        assert!(!o.modifies_originals());
        o.write = Some(LocationPlan::all(1));
        assert!(o.modifies_originals());
        o.test_run = true;
        assert!(!o.modifies_originals());
    }

    #[test]
    fn json_from_qml() {
        let o: RunOptions = serde_json::from_str(
            r#"{"sourceIsDir":true,"sourcePath":"/m","checkMode":"checkDiff","write":{"byType":[],"other":4},"only":null,"testRun":true}"#,
        )
        .unwrap();
        assert_eq!(o.check_mode, CheckMode::CheckDiff);
        assert_eq!(o.write, Some(LocationPlan::all(4)));
        assert_eq!(o.only, None);
        assert!(o.test_run && o.dest_dir.is_empty());
    }

    fn plan(pairs: &[(&str, u32)], other: Option<u32>) -> LocationPlan {
        LocationPlan {
            by_type: pairs
                .iter()
                .map(|(e, n)| ExtLocation { ext: e.to_string(), location: *n })
                .collect(),
            other,
        }
    }

    #[test]
    fn per_type_args() {
        let o = RunOptions {
            check_mode: CheckMode::None,
            write: Some(plan(&[("mp3", 1), (".FLAC", 6)], Some(8))),
            only: Some(plan(&[("mp3", 2)], None)),
            ..base()
        };
        assert!(o.validate(18).is_empty(), "{:?}", o.validate(18));
        assert_eq!(o.to_args()[2..], ["-w", "mp3:1,flac:6,8", "-sr", "mp3:2"]);
    }

    #[test]
    fn per_type_needs_a_location() {
        let mut o = base();
        o.write = Some(plan(&[], None));
        o.only = Some(plan(&[], None));
        let errs = o.validate(18);
        assert_eq!(errs.len(), 2, "{errs:?}");
        // An empty write plan still counts as choosing to write.
        assert!(!errs.iter().any(|e| e.contains("Choose an action")));
    }

    #[test]
    fn per_type_range_and_duplicates() {
        let mut o = base();
        o.write = Some(plan(&[("mp3", 1), ("MP3", 2), ("flac", 30)], None));
        let errs = o.validate(18);
        assert_eq!(errs.len(), 2, "{errs:?}");
        assert!(errs.iter().any(|e| e.contains(".mp3 files are listed more than once")));
        assert!(errs.iter().any(|e| e.contains("30 for .flac")));
    }

    #[test]
    fn per_type_same_read_and_write() {
        let mut o = base();
        // mp3 reads and writes 1; flac reads 6 (other) and writes 6.
        o.write = Some(plan(&[("mp3", 1), ("flac", 6)], None));
        o.only = Some(plan(&[("mp3", 1)], Some(6)));
        let errs = o.validate(18);
        assert_eq!(errs.len(), 2, "{errs:?}");
        assert!(errs.iter().any(|e| e.contains(".mp3")));
        assert!(errs.iter().any(|e| e.contains(".flac")));
        // Different locations per type are fine.
        o.only = Some(plan(&[("mp3", 2), ("flac", 8)], Some(6)));
        assert!(o.validate(18).is_empty());
        // Both "other files" locations the same.
        o.write = Some(plan(&[("mp3", 1)], Some(6)));
        assert!(o.validate(18)[0].contains("other files"));
    }

    #[test]
    fn preview_quotes() {
        let p = command_preview("arm", &["-sd".into(), "/My Music/it's".into(), "-c".into()]);
        if cfg!(windows) {
            assert_eq!(p, "arm -sd \"/My Music/it's\" -c");
        } else {
            assert_eq!(p, "arm -sd '/My Music/it'\\''s' -c");
        }
    }
}
