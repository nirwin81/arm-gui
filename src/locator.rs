//! Finds a working `arm` executable.
//!
//! Search order: the path set in Settings, a copy bundled with the GUI (next
//! to its executable, or in `../lib/arm-gui/` for Linux packages), every
//! directory on `PATH`, then the usual install locations.

use crate::parser;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq)]
pub struct ArmInfo {
    pub path: PathBuf,
    /// e.g. `0.1.0`
    pub version: String,
}

pub const EXE_NAME: &str = if cfg!(windows) { "arm.exe" } else { "arm" };

/// A `Command` that won't flash a console window on Windows.
pub fn command(program: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Run `arm -V` and return the version if this really is arm.
pub fn probe(path: &Path) -> Option<String> {
    if !path.is_file() {
        return None;
    }
    let out = command(path).arg("-V").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    let v = s.trim().strip_prefix("arm ")?;
    Some(v.trim().to_string())
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// Every place we look, in order (duplicates removed).
pub fn candidates(override_path: Option<&Path>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    if let Some(p) = override_path.filter(|p| !p.as_os_str().is_empty()) {
        // Accept either the executable or the folder containing it.
        if p.is_dir() {
            v.push(p.join(EXE_NAME));
        } else {
            v.push(p.to_path_buf());
        }
    }
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        v.push(dir.join(EXE_NAME));
        v.push(dir.join("bin").join(EXE_NAME));
        // .deb / .rpm: /usr/bin/arm-gui -> /usr/lib/arm-gui/arm (kept off
        // PATH so it can't clash with arm's own package).
        v.push(dir.join("../lib/arm-gui").join(EXE_NAME));
        v.push(dir.join("../libexec/arm-gui").join(EXE_NAME));
        if cfg!(target_os = "macos") {
            v.push(dir.join("../Resources").join(EXE_NAME));
        }
        // Development: target/{debug,release}/ -> <repo>/bundle/bin/arm
        if let Some(repo) = dir.parent().and_then(Path::parent) {
            v.push(repo.join("bundle").join("bin").join(EXE_NAME));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        v.extend(std::env::split_paths(&path).map(|d| d.join(EXE_NAME)));
    }
    if let Some(home) = home_dir() {
        v.push(home.join(".local/bin").join(EXE_NAME));
        v.push(home.join(".cargo/bin").join(EXE_NAME));
    }
    if cfg!(windows) {
        for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(d) = std::env::var_os(var) {
                v.push(PathBuf::from(d).join("arm").join(EXE_NAME));
            }
        }
    } else {
        v.push(PathBuf::from("/usr/local/bin").join(EXE_NAME));
        v.push(PathBuf::from("/opt/homebrew/bin").join(EXE_NAME));
        v.push(PathBuf::from("/usr/bin").join(EXE_NAME));
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|p| seen.insert(p.clone()));
    v
}

/// Find the first working arm. When an override is given but doesn't work,
/// this still falls back to the other locations.
pub fn find_arm(override_path: Option<&Path>) -> Option<ArmInfo> {
    candidates(override_path).into_iter().find_map(|p| {
        let version = probe(&p)?;
        let path = std::fs::canonicalize(&p).unwrap_or(p);
        Some(ArmInfo { path, version })
    })
}

/// The file extensions `arm` treats as audio (its `AUDIO_EXTENSIONS`), in the
/// order the GUI lists them.
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "mp3", "flac", "ogg", "oga", "opus", "spx", "m4a", "m4b", "m4p", "mp4", "aac", "ape", "wv",
    "mpc", "wav", "aif", "aiff", "aifc",
];

/// An audio format and the rating locations `arm -lf` lists for it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Format {
    /// arm's name for it, e.g. `Mp4`.
    pub name: String,
    /// What the GUI shows, e.g. `MP4 / M4A`.
    pub title: String,
    /// Every extension `arm` reads as this format, e.g. `m4a`, `mp4`.
    pub exts: Vec<String>,
    pub locations: Vec<parser::FormatLocation>,
}

fn format_title(name: &str) -> String {
    match name {
        "Mpeg" => "MP3",
        "Flac" => "FLAC",
        "Vorbis" => "Ogg Vorbis",
        "Opus" => "Opus",
        "Speex" => "Speex",
        "Mp4" => "MP4 / M4A",
        "Aac" => "AAC (raw)",
        "Ape" => "Monkey's Audio",
        "WavPack" => "WavPack",
        "Mpc" => "Musepack",
        "Wav" => "WAV",
        "Aiff" => "AIFF",
        other => other,
    }
    .to_string()
}

/// An extension and what `arm -lf` said about it (`None`: nothing usable).
type ExtFormat = (String, Option<(String, Vec<parser::FormatLocation>)>);

/// Ask `arm -lf <EXT>` about every audio extension and group the extensions
/// by format. Empty when this arm doesn't support `-lf` (before 0.1.1).
pub fn load_formats(arm: &Path) -> Vec<Format> {
    let results: Vec<ExtFormat> = std::thread::scope(|s| {
        let handles: Vec<_> = AUDIO_EXTENSIONS
            .iter()
            .map(|&ext| {
                s.spawn(move || {
                    let parsed = command(arm)
                        .args(["-lf", ext])
                        .output()
                        .ok()
                        .filter(|o| o.status.success())
                        .and_then(|o| parser::parse_format_locations(&String::from_utf8_lossy(&o.stdout)));
                    (ext.to_string(), parsed)
                })
            })
            .collect();
        handles.into_iter().filter_map(|h| h.join().ok()).collect()
    });
    group_formats(results)
}

fn group_formats(results: Vec<ExtFormat>) -> Vec<Format> {
    let mut formats: Vec<Format> = Vec::new();
    for (ext, parsed) in results {
        let Some((name, locations)) = parsed else { continue };
        match formats.iter_mut().find(|f| f.name == name) {
            Some(f) => f.exts.push(ext),
            None => formats.push(Format {
                title: format_title(&name),
                name,
                exts: vec![ext],
                locations,
            }),
        }
    }
    formats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_comes_first() {
        let c = candidates(Some(Path::new("/opt/x/arm")));
        assert_eq!(c[0], PathBuf::from("/opt/x/arm"));
    }

    #[test]
    fn directory_override_appends_exe() {
        let dir = std::env::temp_dir();
        let c = candidates(Some(&dir));
        assert_eq!(c[0], dir.join(EXE_NAME));
    }

    #[test]
    fn formats_group_by_name() {
        let loc = |n| parser::FormatLocation { number: n, label: format!("L{n}"), read_only: false };
        let f = group_formats(vec![
            ("mp3".into(), Some(("Mpeg".into(), vec![loc(1)]))),
            ("m4a".into(), Some(("Mp4".into(), vec![loc(14)]))),
            ("xyz".into(), None),
            ("mp4".into(), Some(("Mp4".into(), vec![loc(14)]))),
        ]);
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].title, "MP3");
        assert_eq!(f[1].exts, vec!["m4a".to_string(), "mp4".into()]);
    }

    #[test]
    fn probe_rejects_non_arm() {
        assert_eq!(probe(Path::new("/definitely/not/here")), None);
    }
}
