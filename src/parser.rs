//! Parses the text that `arm` prints into structures the GUI can show as a
//! results list and a summary table. The raw text is always kept and shown
//! too, so anything not recognised here is still visible; unknown lines are
//! attached to the nearest file as plain detail lines rather than dropped.

use serde::Serialize;

/// One rating location from `arm -l`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Location {
    pub number: u32,
    pub label: String,
}

/// Parse the output of `arm -l`.
pub fn parse_locations(text: &str) -> Vec<Location> {
    text.lines()
        .filter_map(|line| {
            let t = line.trim_start();
            let digits: String = t.chars().take_while(char::is_ascii_digit).collect();
            if digits.is_empty() || !line.starts_with(' ') {
                return None;
            }
            let label = t[digits.len()..].trim();
            let number = digits.parse().ok()?;
            (!label.is_empty()).then(|| Location {
                number,
                label: label.to_string(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rating {
    /// e.g. `Vorbis comment FMPS_RATING` or `ID3v2 POPM (identifier "no@email")`.
    pub location: String,
    /// Stars out of 5, when the value could be interpreted.
    pub stars: Option<f64>,
    /// The star graphic as printed, e.g. `****-`.
    pub star_text: String,
    pub raw: String,
    pub set_by: String,
    /// Any other lines under this rating.
    pub extra: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FileStatus {
    /// Only checked, has at least one rating.
    #[default]
    Rated,
    /// Only checked, no rating found.
    Unrated,
    /// Could not be read.
    Error,
    Written,
    WouldWrite,
    UpToDate,
    Skipped,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrityCheck {
    pub ok: bool,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub path: String,
    pub status: FileStatus,
    /// Short human-readable description of the status (write line, error, …).
    pub status_text: String,
    /// Listed under "Files whose ratings differ" (`-cd`).
    pub differs: bool,
    pub ratings: Vec<Rating>,
    /// `passed` / `failed`, when an integrity check ran.
    pub integrity: Option<String>,
    pub checks: Vec<IntegrityCheck>,
    /// Other lines: Test, Saved, Note, unrecognised output.
    pub details: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryRow {
    pub label: String,
    pub value: i64,
    pub detail: String,
    pub children: Vec<SummaryRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub present: bool,
    pub test_run: bool,
    /// Text in parentheses after "Summary", if any.
    pub note: String,
    pub rows: Vec<SummaryRow>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    /// Lines before the first file, e.g. "Writing ratings to location 6: …".
    pub header: Vec<String>,
    /// Top-level `error:` lines (usage errors, missing source).
    pub errors: Vec<String>,
    pub files: Vec<FileEntry>,
    pub summary: Summary,
}

impl Report {
    pub fn count(&self, pred: impl Fn(&FileEntry) -> bool) -> usize {
        self.files.iter().filter(|f| pred(f)).count()
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Split `"key : value"` (any amount of spaces before the colon).
fn key_value(s: &str) -> Option<(&str, &str)> {
    let (k, v) = s.split_once(':')?;
    let k = k.trim_end();
    if k.is_empty() || k.contains("  ") || k.len() > 20 {
        return None;
    }
    Some((k, v.trim()))
}

/// Parse `****- (4/5)  [raw value: 196]`.
fn parse_rating_value(v: &str, r: &mut Rating) {
    let (main, raw) = match v.split_once("[raw value:") {
        Some((m, raw)) => (m.trim(), raw.trim_end().trim_end_matches(']').trim()),
        None => (v.trim(), ""),
    };
    r.raw = raw.to_string();
    let (stars_txt, rest) = main.split_once(' ').unwrap_or((main, ""));
    r.star_text = stars_txt.to_string();
    r.stars = rest
        .trim()
        .strip_prefix('(')
        .and_then(|s| s.split_once(')'))
        .and_then(|(frac, _)| frac.split_once('/'))
        .and_then(|(a, b)| {
            let a: f64 = a.trim().parse().ok()?;
            let b: f64 = b.trim().parse().ok()?;
            (b > 0.0).then_some(a * 5.0 / b)
        });
}

fn parse_summary_row(line: &str) -> Option<SummaryRow> {
    let t = line.trim();
    // Find the first run of 2+ spaces followed by a number.
    let mut search = 0;
    while let Some(pos) = t[search..].find("  ") {
        let at = search + pos;
        let label = t[..at].trim();
        let rest = t[at..].trim_start();
        let num: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '-')
            .collect();
        if !label.is_empty() && !num.is_empty() {
            if let Ok(value) = num.parse() {
                let detail = rest[num.len()..].trim();
                let detail = detail
                    .strip_prefix('(')
                    .and_then(|d| d.strip_suffix(')'))
                    .unwrap_or(detail);
                return Some(SummaryRow {
                    label: label.to_string(),
                    value,
                    detail: detail.to_string(),
                    children: vec![],
                });
            }
        }
        search = at + 2;
    }
    None
}

#[derive(PartialEq)]
enum Section {
    Main,
    Differ,
    Summary,
}

/// Parse the full output of a `-c`, `-cd` and/or `-w` run.
pub fn parse_report(text: &str) -> Report {
    let mut rep = Report::default();
    let lines: Vec<&str> = text.lines().collect();
    let mut section = Section::Main;
    // Index into rep.files of the file being filled in.
    let mut cur: Option<usize> = None;
    let mut seen_file = false;

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim_end_matches('\r');
        i += 1;
        if line.trim().is_empty() {
            continue;
        }
        let ind = indent(line);
        let t = line.trim();

        if ind == 0 {
            cur = None;
            if t.starts_with("Summary") {
                section = Section::Summary;
                rep.summary.present = true;
                if let Some(note) = t
                    .strip_prefix("Summary")
                    .map(str::trim)
                    .and_then(|n| n.strip_prefix('('))
                    .and_then(|n| n.strip_suffix(')'))
                {
                    rep.summary.note = note.to_string();
                    rep.summary.test_run = note.starts_with("TEST RUN");
                }
                continue;
            }
            if t == "Files whose ratings differ:" {
                section = Section::Differ;
                continue;
            }
            if t.len() >= 10 && t.chars().all(|c| c == '-') {
                section = Section::Main;
                continue;
            }
            if let Some(e) = t.strip_prefix("error:") {
                rep.errors.push(e.trim().to_string());
                continue;
            }
            if t.starts_with("Usage:") {
                // Help text printed after a usage error; nothing more to parse.
                break;
            }
            if section == Section::Summary {
                // Usage text etc. after a summary: ignore.
                continue;
            }
            // A file path is a top-level line followed by an indented line.
            let next_indented = lines
                .get(i)
                .is_some_and(|n| indent(n) > 0 && !n.trim().is_empty());
            if next_indented {
                seen_file = true;
                let idx = match rep.files.iter().position(|f| f.path == t) {
                    Some(idx) => idx,
                    None => {
                        rep.files.push(FileEntry {
                            path: t.to_string(),
                            ..Default::default()
                        });
                        rep.files.len() - 1
                    }
                };
                if section == Section::Differ {
                    rep.files[idx].differs = true;
                }
                cur = Some(idx);
            } else if !seen_file && rep.errors.is_empty() {
                rep.header.push(t.to_string());
            }
            continue;
        }

        if section == Section::Summary {
            if let Some(row) = parse_summary_row(line) {
                if ind >= 4 {
                    if let Some(parent) = rep.summary.rows.last_mut() {
                        parent.children.push(row);
                        continue;
                    }
                }
                rep.summary.rows.push(row);
            }
            continue;
        }

        let Some(idx) = cur else {
            // Indented text outside any file ("  None found.").
            continue;
        };
        let f = &mut rep.files[idx];

        if ind <= 2 {
            if let Some(e) = t.strip_prefix("error:") {
                f.status = FileStatus::Error;
                f.status_text = e.trim().to_string();
            } else if t == "No rating found." {
                f.status = FileStatus::Unrated;
                f.status_text = t.to_string();
            } else if let Some(v) = t.strip_prefix("Integrity check:") {
                let v = v.trim();
                f.integrity = Some(v.to_string());
                if v.starts_with("fail") {
                    f.status = FileStatus::Failed;
                }
            } else if let Some((k, v)) = key_value(t).filter(|(k, _)| {
                matches!(*k, "Write" | "Test" | "Saved" | "Note" | "Restored" | "Error")
            }) {
                if k == "Write" {
                    let lower = v.to_ascii_lowercase();
                    let (status, text) = if let Some(r) = v.strip_prefix("skipped - ") {
                        (FileStatus::Skipped, r)
                    } else if lower.starts_with("would write") {
                        (FileStatus::WouldWrite, v)
                    } else if lower.contains("already") || lower.contains("up to date") {
                        (FileStatus::UpToDate, v)
                    } else if lower.starts_with("fail") || lower.contains("error") {
                        (FileStatus::Failed, v)
                    } else {
                        (FileStatus::Written, v)
                    };
                    if f.status != FileStatus::Failed {
                        f.status = status;
                    }
                    f.status_text = text.to_string();
                } else {
                    if k == "Error" {
                        f.status = FileStatus::Failed;
                    }
                    f.details.push(format!("{k}: {v}"));
                }
            } else {
                // A rating location header.
                f.ratings.push(Rating {
                    location: t.to_string(),
                    ..Default::default()
                });
            }
            continue;
        }

        // Deeper indentation: belongs to a rating or an integrity check.
        if let Some(rest) = t.strip_prefix('[') {
            if let Some((tag, text)) = rest.split_once(']') {
                if f.integrity.is_some() {
                    f.checks.push(IntegrityCheck {
                        ok: tag.trim() == "ok",
                        text: text.trim().to_string(),
                    });
                    continue;
                }
            }
        }
        if let Some(r) = f.ratings.last_mut().filter(|_| f.integrity.is_none()) {
            if let Some((k, v)) = key_value(t) {
                match k {
                    "Rating" => {
                        parse_rating_value(v, r);
                        continue;
                    }
                    "Likely set by" => {
                        r.set_by = v.to_string();
                        continue;
                    }
                    _ => {}
                }
            }
            r.extra.push(t.to_string());
        } else {
            f.details.push(t.to_string());
        }
    }

    // Files that were only checked and have ratings stay "Rated" by default;
    // a file with neither ratings nor a status line is "Unrated".
    for f in &mut rep.files {
        // arm also lists unreadable files in the "-cd" section; they don't
        // have differing ratings.
        if f.status == FileStatus::Error && f.ratings.is_empty() {
            f.differs = false;
        }
        if f.status == FileStatus::Rated && f.ratings.is_empty() && f.status_text.is_empty() {
            f.status = FileStatus::Unrated;
        }
    }
    rep
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        let p = format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(p).unwrap()
    }

    fn row<'a>(s: &'a Summary, label: &str) -> &'a SummaryRow {
        s.rows.iter().find(|r| r.label == label).unwrap()
    }

    #[test]
    fn locations() {
        let l = parse_locations(&fixture("list.txt"));
        assert_eq!(l.len(), 18);
        assert_eq!(l[0].number, 1);
        assert!(l[0].label.starts_with("ID3v2 POPM frame"));
        assert_eq!(l[17].number, 18);
    }

    #[test]
    fn check() {
        let r = parse_report(&fixture("check.txt"));
        assert!(r.header.is_empty() && r.errors.is_empty());
        assert_eq!(r.files.len(), 5);
        let one = &r.files[0];
        assert_eq!(one.path, "tests/audio/A/one.flac");
        assert_eq!(one.status, FileStatus::Rated);
        assert_eq!(one.ratings.len(), 2);
        assert_eq!(one.ratings[0].location, "Vorbis comment FMPS_RATING");
        assert_eq!(one.ratings[0].stars, Some(4.0));
        assert_eq!(one.ratings[0].star_text, "****-");
        assert_eq!(one.ratings[0].raw, "0.8");
        assert_eq!(one.ratings[0].set_by, "Clementine, Strawberry, Amarok");
        assert_eq!(one.ratings[1].stars, Some(1.0));

        assert_eq!(r.files[2].status, FileStatus::Error);
        assert_eq!(r.files[2].status_text, "failed to parse Mpeg file");
        assert_eq!(r.files[3].status, FileStatus::Unrated);
        assert_eq!(r.files[4].ratings.len(), 2);
        assert!(!r.files.iter().any(|f| f.differs));

        assert!(r.summary.present && !r.summary.test_run);
        assert_eq!(row(&r.summary, "Files processed").value, 5);
        let exit = row(&r.summary, "Exit code");
        assert_eq!(exit.value, 1);
        assert_eq!(exit.detail, "finished with errors");
    }

    #[test]
    fn check_diff() {
        let r = parse_report(&fixture("check_diff.txt"));
        assert_eq!(r.files.len(), 2);
        assert!(r.files[0].differs);
        assert_eq!(r.files[1].status, FileStatus::Error);
        assert!(!r.files[1].differs, "unreadable files are listed but don't differ");
        assert_eq!(r.files[0].ratings.len(), 2);
        assert_eq!(row(&r.summary, "Differing ratings").detail, "listed above");
    }

    #[test]
    fn write_test_run() {
        let r = parse_report(&fixture("write_test.txt"));
        assert_eq!(r.header.len(), 2);
        assert!(r.header[0].starts_with("TEST RUN"));
        assert_eq!(r.files.len(), 5);
        let one = &r.files[0];
        assert_eq!(one.status, FileStatus::WouldWrite);
        assert!(one.ratings.is_empty());
        assert_eq!(one.integrity.as_deref(), Some("passed"));
        assert_eq!(one.checks.len(), 5);
        assert!(one.checks.iter().all(|c| c.ok));
        assert!(one.details[0].starts_with("Test: rating written"));
        assert_eq!(r.files[3].status, FileStatus::Skipped);
        assert_eq!(r.files[3].status_text, "Mpeg files can't store Vorbis comment tags");

        assert!(r.summary.test_run);
        let skipped = row(&r.summary, "Skipped");
        assert_eq!(skipped.value, 2);
        assert_eq!(skipped.children.len(), 1);
        assert_eq!(skipped.children[0].label, "Mpeg files can't store Vorbis comment tags");
        assert_eq!(skipped.children[0].value, 2);
        assert_eq!(row(&r.summary, "Would be written").value, 2);
    }

    #[test]
    fn diff_plus_write_to_dest() {
        let r = parse_report(&fixture("diff_write_dd.txt"));
        assert_eq!(r.header.len(), 2);
        // one.flac appears in both sections but is one entry.
        assert_eq!(r.files.len(), 5);
        let one = &r.files[0];
        assert!(one.differs);
        assert_eq!(one.ratings.len(), 2);
        assert_eq!(one.status, FileStatus::Skipped);
        assert!(!r.files[1].differs);
        let three = r.files.iter().find(|f| f.path.ends_with("three.mp3")).unwrap();
        assert_eq!(three.status, FileStatus::Written);
        assert!(three.status_text.contains("-> location 1 as 128"));
        assert!(three.details.iter().any(|d| d.starts_with("Saved: ")));
        assert_eq!(row(&r.summary, "Skipped").children.len(), 2);
    }

    #[test]
    fn usage_error() {
        let r = parse_report(&fixture("usage_error.txt"));
        assert_eq!(r.errors, vec!["-dr can only be used with -dd".to_string()]);
        assert!(r.files.is_empty());
        assert!(!r.summary.present);
    }

    #[test]
    fn readme_examples() {
        let txt = "song.mp3\n  ID3v2 POPM (identifier \"no@email\")\n    Rating : ****- (4/5)  [raw value: 196]\n    Likely set by: MediaMonkey\n";
        let r = parse_report(txt);
        assert_eq!(r.files[0].ratings[0].raw, "196");
        assert_eq!(r.files[0].ratings[0].set_by, "MediaMonkey");
    }
}
