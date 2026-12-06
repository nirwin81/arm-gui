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

/// Everything the user can pick in the options panel. Deserialised from the
/// JSON object the QML side sends.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RunOptions {
    /// `true` for `-sd`, `false` for `-sf`.
    pub source_is_dir: bool,
    pub source_path: String,
    pub check_mode: CheckMode,
    /// `-w <N>` when set.
    pub write_location: Option<u32>,
    /// `-sr <N>` when set.
    pub only_location: Option<u32>,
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

    /// True when this run would modify the user's original files.
    pub fn modifies_originals(&self) -> bool {
        self.write_location.is_some() && !self.test_run && self.dest().is_none()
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
        if self.check_mode == CheckMode::None && self.write_location.is_none() {
            errs.push("Choose an action: check, check differences, or write.".into());
        }
        let in_range = |n: u32| (1..=max_location).contains(&n);
        if let Some(n) = self.write_location {
            if !in_range(n) {
                errs.push(format!("Write location must be between 1 and {max_location}."));
            }
        }
        if let Some(n) = self.only_location {
            if !in_range(n) {
                errs.push(format!("\"Only use\" location must be between 1 and {max_location}."));
            }
            if self.write_location == Some(n) {
                errs.push("The location to read from is the same as the one to write to.".into());
            }
        }
        if self.write_location.is_none() {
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
        if let Some(n) = self.write_location {
            a.push("-w".into());
            a.push(n.to_string());
        }
        if let Some(n) = self.only_location {
            a.push("-sr".into());
            a.push(n.to_string());
        }
        if self.write_location.is_some() {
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
        o.write_location = Some(2);
        assert!(o.validate(18).is_empty());
        assert_eq!(o.to_args()[2..], ["-w", "2"]);
    }

    #[test]
    fn location_range() {
        let mut o = base();
        o.write_location = Some(19);
        o.only_location = Some(0);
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
        o.write_location = Some(1);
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
            write_location: Some(6),
            only_location: Some(8),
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
        o.write_location = Some(1);
        o.dest_dir = audio_dir();
        assert!(o.validate(18).iter().any(|e| e.contains("must not be the source")));
    }

    #[test]
    fn same_read_and_write_location() {
        let mut o = base();
        o.write_location = Some(3);
        o.only_location = Some(3);
        assert_eq!(o.validate(18).len(), 1);
    }

    #[test]
    fn modifies_originals() {
        let mut o = base();
        assert!(!o.modifies_originals());
        o.write_location = Some(1);
        assert!(o.modifies_originals());
        o.test_run = true;
        assert!(!o.modifies_originals());
    }

    #[test]
    fn json_from_qml() {
        let o: RunOptions = serde_json::from_str(
            r#"{"sourceIsDir":true,"sourcePath":"/m","checkMode":"checkDiff","writeLocation":4,"onlyLocation":null,"testRun":true}"#,
        )
        .unwrap();
        assert_eq!(o.check_mode, CheckMode::CheckDiff);
        assert_eq!(o.write_location, Some(4));
        assert!(o.test_run && o.dest_dir.is_empty());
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
