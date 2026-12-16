//! The `ArmController` QObject used by the QML UI.
//!
//! Option state lives in QML and is passed in as a JSON object (see
//! `args::RunOptions`). Output is streamed through `outputAppended`, and the
//! parsed report is published as JSON in `reportJson` when a run ends.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "C++" {
        include!("arm-gui/src/cpp/application.h");
        /// Create the (widgets) QApplication and set the application name,
        /// version, window icon and desktop file name. Call once, before
        /// anything else in Qt.
        #[cxx_name = "arm_gui_create_application"]
        fn create_application(args: &[String], version: &str);
        /// Run the event loop; returns the exit code.
        #[cxx_name = "arm_gui_exec"]
        fn exec_application() -> i32;
        /// Destroy the QApplication, after the QML engine is gone.
        #[cxx_name = "arm_gui_destroy_application"]
        fn destroy_application();
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, arm_path, cxx_name = "armPath")]
        #[qproperty(QString, arm_version, cxx_name = "armVersion")]
        #[qproperty(bool, arm_found, cxx_name = "armFound")]
        #[qproperty(QString, searched_paths, cxx_name = "searchedPaths")]
        #[qproperty(QString, locations_json, cxx_name = "locationsJson")]
        /// JSON list of `locator::Format`: the locations per audio format,
        /// from `arm -lf`. Empty (`[]`) for an arm without `-lf`.
        #[qproperty(QString, formats_json, cxx_name = "formatsJson")]
        #[qproperty(bool, running)]
        #[qproperty(i32, exit_code, cxx_name = "exitCode")]
        #[qproperty(QString, status_text, cxx_name = "statusText")]
        #[qproperty(QString, report_json, cxx_name = "reportJson")]
        #[qproperty(QString, last_command, cxx_name = "lastCommand")]
        type ArmController = super::ArmControllerRust;

        /// Look for arm (using `overridePath` first if not empty) and load its
        /// rating locations.
        #[qinvokable]
        #[cxx_name = "locateArm"]
        fn locate_arm(self: Pin<&mut Self>, override_path: &QString);

        /// JSON `{command, errors: [..], modifiesOriginals}` for the options.
        #[qinvokable]
        fn preview(&self, options_json: &QString) -> QString;

        /// Start a run. Returns false if it could not be started.
        #[qinvokable]
        fn run(self: Pin<&mut Self>, options_json: &QString) -> bool;

        /// Kill the running process.
        #[qinvokable]
        fn cancel(self: Pin<&mut Self>);

        /// Convert a `file://` URL from a dialog or drop into a local path.
        #[qinvokable]
        #[cxx_name = "urlToPath"]
        fn url_to_path(&self, url: &QString) -> QString;

        /// True if the path is an existing directory.
        #[qinvokable]
        #[cxx_name = "isDir"]
        fn is_dir(&self, path: &QString) -> bool;

        /// Write text to a file (path or file:// URL). Returns an error
        /// message, or an empty string on success.
        #[qinvokable]
        #[cxx_name = "saveTextFile"]
        fn save_text_file(&self, path_or_url: &QString, text: &QString) -> QString;

        /// `file://` URL of the folder a file/folder picker should open in
        /// for the path typed in a field: the folder itself, a file's
        /// folder, or the nearest folder above it that exists. Empty when
        /// there is none (the field is blank or not an absolute path), in
        /// which case QML opens the home folder.
        #[qinvokable]
        #[cxx_name = "dialogFolder"]
        fn dialog_folder(&self, path: &QString) -> QString;

        /// `file://` URL of `path` if it is an existing file, else empty.
        #[qinvokable]
        #[cxx_name = "existingFileUrl"]
        fn existing_file_url(&self, path: &QString) -> QString;

        /// Read an environment variable (used for the screenshot self-test).
        #[qinvokable]
        fn env(&self, name: &QString) -> QString;

        #[qsignal]
        #[cxx_name = "outputAppended"]
        fn output_appended(self: Pin<&mut Self>, text: QString);

        #[qsignal]
        #[cxx_name = "runStarted"]
        fn run_started(self: Pin<&mut Self>);

        #[qsignal]
        #[cxx_name = "runFinished"]
        fn run_finished(self: Pin<&mut Self>, exit_code: i32);
    }

    impl cxx_qt::Threading for ArmController {}
}

use crate::args::{self, RunOptions};
use crate::parser::{self, FileStatus};
use crate::runner::{self, Outcome, RunHandle};
use crate::locator;
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QUrl};
use serde_json::json;
use std::path::PathBuf;

pub struct ArmControllerRust {
    arm_path: QString,
    arm_version: QString,
    arm_found: bool,
    searched_paths: QString,
    locations_json: QString,
    formats_json: QString,
    running: bool,
    exit_code: i32,
    status_text: QString,
    report_json: QString,
    last_command: QString,

    arm: Option<PathBuf>,
    max_location: u32,
    handle: Option<RunHandle>,
}

impl Default for ArmControllerRust {
    fn default() -> Self {
        Self {
            arm_path: QString::default(),
            arm_version: QString::default(),
            arm_found: false,
            searched_paths: QString::default(),
            locations_json: QString::from("[]"),
            formats_json: QString::from("[]"),
            running: false,
            exit_code: -1,
            status_text: QString::from("Ready"),
            report_json: QString::default(),
            last_command: QString::default(),
            arm: None,
            max_location: args::DEFAULT_MAX_LOCATION,
            handle: None,
        }
    }
}

fn parse_options(json: &QString) -> RunOptions {
    serde_json::from_str(&json.to_string()).unwrap_or_default()
}

fn exit_text(code: i32) -> &'static str {
    match code {
        0 => "Finished successfully",
        1 => "Finished with errors",
        2 => "Usage error",
        _ => "Finished",
    }
}

/// Build the JSON the QML views use from the raw output.
fn report_to_json(text: &str) -> String {
    let rep = parser::parse_report(text);
    let counts = json!({
        "total": rep.files.len(),
        "differs": rep.count(|f| f.differs),
        "errors": rep.count(|f| matches!(f.status, FileStatus::Error | FileStatus::Failed)),
        "written": rep.count(|f| matches!(f.status, FileStatus::Written | FileStatus::WouldWrite)),
        "skipped": rep.count(|f| f.status == FileStatus::Skipped),
        "unrated": rep.count(|f| f.status == FileStatus::Unrated),
    });
    let mut v = serde_json::to_value(&rep).unwrap_or_default();
    v["counts"] = counts;
    v.to_string()
}

impl qobject::ArmController {
    pub fn locate_arm(mut self: Pin<&mut Self>, override_path: &QString) {
        let ov = override_path.to_string();
        let ov = ov.trim();
        let ov_path = (!ov.is_empty()).then(|| PathBuf::from(ov));
        let searched: Vec<String> = locator::candidates(ov_path.as_deref())
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        self.as_mut().set_searched_paths(QString::from(searched.join("\n")));

        match locator::find_arm(ov_path.as_deref()) {
            Some(info) => {
                let locations = locator::command(&info.path)
                    .arg("-l")
                    .output()
                    .map(|o| parser::parse_locations(&String::from_utf8_lossy(&o.stdout)))
                    .unwrap_or_default();
                let formats = locator::load_formats(&info.path);
                self.as_mut()
                    .set_formats_json(QString::from(serde_json::to_string(&formats).unwrap_or_default()));
                let max = locations.iter().map(|l| l.number).max();
                self.as_mut().rust_mut().max_location = max.unwrap_or(args::DEFAULT_MAX_LOCATION);
                self.as_mut().rust_mut().arm = Some(info.path.clone());
                self.as_mut()
                    .set_locations_json(QString::from(serde_json::to_string(&locations).unwrap_or_default()));
                self.as_mut().set_arm_path(QString::from(info.path.display().to_string()));
                self.as_mut().set_arm_version(QString::from(info.version));
                self.as_mut().set_arm_found(true);
            }
            None => {
                self.as_mut().rust_mut().arm = None;
                self.as_mut().set_arm_path(QString::default());
                self.as_mut().set_arm_version(QString::default());
                self.as_mut().set_locations_json(QString::from("[]"));
                self.as_mut().set_formats_json(QString::from("[]"));
                self.as_mut().set_arm_found(false);
            }
        }
    }

    fn program_name(&self) -> String {
        self.rust()
            .arm
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "arm".into())
    }

    pub fn preview(&self, options_json: &QString) -> QString {
        let opts = parse_options(options_json);
        let mut errors = opts.validate(self.rust().max_location);
        if self.rust().arm.is_none() {
            errors.insert(0, "arm was not found. Set its location in Settings.".into());
        }
        let cmd = args::command_preview(&self.program_name(), &opts.to_args());
        QString::from(
            json!({
                "command": cmd,
                "errors": errors,
                "modifiesOriginals": opts.modifies_originals(),
            })
            .to_string(),
        )
    }

    pub fn run(mut self: Pin<&mut Self>, options_json: &QString) -> bool {
        if *self.running() {
            return false;
        }
        let Some(program) = self.rust().arm.clone() else {
            return false;
        };
        let opts = parse_options(options_json);
        if !opts.validate(self.rust().max_location).is_empty() {
            return false;
        }
        let argv = opts.to_args();
        let cmd = args::command_preview(&program.display().to_string(), &argv);

        self.as_mut().set_last_command(QString::from(cmd));
        self.as_mut().set_report_json(QString::default());
        self.as_mut().set_exit_code(-1);
        self.as_mut().set_status_text(QString::from("Running…"));
        self.as_mut().set_running(true);
        self.as_mut().run_started();

        let out_thread = self.qt_thread();
        let fin_thread = self.qt_thread();
        let handle = runner::spawn(
            &program,
            &argv,
            move |text| {
                let _ = out_thread.queue(move |obj| obj.output_appended(QString::from(text)));
            },
            move |all, outcome| {
                // Parse off the Qt thread; large libraries produce a lot of text.
                let report = report_to_json(&all);
                let _ = fin_thread.queue(move |mut obj| {
                    let (code, status) = match outcome {
                        Outcome::Exited(c) => (c, format!("{} (exit code {c})", exit_text(c))),
                        Outcome::Cancelled => (-1, "Cancelled".to_string()),
                        Outcome::Abnormal => (-1, "arm stopped unexpectedly".to_string()),
                        Outcome::StartFailed(msg) => {
                            obj.as_mut().output_appended(QString::from(format!("{msg}\n")));
                            (-1, msg)
                        }
                    };
                    obj.as_mut().rust_mut().handle = None;
                    obj.as_mut().set_report_json(QString::from(report));
                    obj.as_mut().set_exit_code(code);
                    obj.as_mut().set_status_text(QString::from(status));
                    obj.as_mut().set_running(false);
                    obj.as_mut().run_finished(code);
                });
            },
        );
        self.as_mut().rust_mut().handle = Some(handle);
        true
    }

    pub fn cancel(mut self: Pin<&mut Self>) {
        if let Some(h) = self.as_mut().rust_mut().handle.as_ref() {
            h.cancel();
        }
    }

    pub fn url_to_path(&self, url: &QString) -> QString {
        QString::from(url_to_local_path(&url.to_string()))
    }

    pub fn dialog_folder(&self, path: &QString) -> QString {
        match start_folder(&path.to_string()) {
            Some(dir) => local_file_url(&dir),
            None => QString::default(),
        }
    }

    pub fn existing_file_url(&self, path: &QString) -> QString {
        let p = PathBuf::from(path.to_string().trim());
        if p.is_absolute() && p.is_file() {
            local_file_url(&p)
        } else {
            QString::default()
        }
    }

    pub fn is_dir(&self, path: &QString) -> bool {
        std::path::Path::new(&path.to_string()).is_dir()
    }

    pub fn save_text_file(&self, path_or_url: &QString, text: &QString) -> QString {
        let path = url_to_local_path(&path_or_url.to_string());
        match std::fs::write(&path, text.to_string()) {
            Ok(()) => QString::default(),
            Err(e) => QString::from(format!("Could not save {path}: {e}")),
        }
    }

    pub fn env(&self, name: &QString) -> QString {
        QString::from(std::env::var(name.to_string()).unwrap_or_default())
    }
}

/// `file:///home/x/My%20Music` -> `/home/x/My Music`;
/// `file:///C:/Music` -> `C:/Music`. Non-URLs are returned unchanged.
fn local_file_url(path: &std::path::Path) -> QString {
    QUrl::from_local_file(&QString::from(path.to_string_lossy().as_ref())).to_qstring()
}

/// The folder a picker should start in for `path` (see `dialogFolder`).
pub fn start_folder(path: &str) -> Option<PathBuf> {
    let path = std::path::Path::new(path.trim());
    if path.as_os_str().is_empty() || !path.is_absolute() {
        return None;
    }
    path.ancestors().find(|p| p.is_dir()).map(PathBuf::from)
}

pub fn url_to_local_path(url: &str) -> String {
    let Some(rest) = url.strip_prefix("file://") else {
        return url.to_string();
    };
    // Drop an optional host ("localhost") before the path.
    let path = match rest.find('/') {
        Some(i) => &rest[i..],
        None => rest,
    };
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(&path[i + 1..i + 3], 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    let mut s = String::from_utf8_lossy(&out).into_owned();
    // Windows drive paths come through as /C:/...
    if s.len() > 2 && s.as_bytes()[0] == b'/' && s.as_bytes()[2] == b':' {
        s.remove(0);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls() {
        assert_eq!(url_to_local_path("file:///home/a/My%20Music"), "/home/a/My Music");
        assert_eq!(url_to_local_path("file:///C:/Music/x.mp3"), "C:/Music/x.mp3");
        assert_eq!(url_to_local_path("file://localhost/srv/m"), "/srv/m");
        assert_eq!(url_to_local_path("/plain/path"), "/plain/path");
        assert_eq!(url_to_local_path("file:///caf%C3%A9"), "/café");
    }

    #[test]
    fn start_folders() {
        let audio = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/check.txt");
        // A folder opens in itself, a file in its folder.
        assert_eq!(start_folder(audio), Some(PathBuf::from(audio)));
        assert_eq!(start_folder(&format!(" {audio} ")), Some(PathBuf::from(audio)));
        assert_eq!(start_folder(file), Some(PathBuf::from(audio)));
        // A path that no longer exists opens at the nearest folder above it.
        assert_eq!(start_folder(&format!("{audio}/gone/deeper/x.mp3")), Some(PathBuf::from(audio)));
        // Blank or relative: the caller falls back to the home folder.
        assert_eq!(start_folder(""), None);
        assert_eq!(start_folder("   "), None);
        assert_eq!(start_folder("music/x.mp3"), None);
    }

    #[test]
    fn report_json_has_counts() {
        let txt = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/check.txt")).unwrap();
        let v: serde_json::Value = serde_json::from_str(&report_to_json(&txt)).unwrap();
        assert_eq!(v["counts"]["total"], 5);
        assert_eq!(v["counts"]["errors"], 1);
        assert_eq!(v["files"][0]["ratings"][0]["setBy"], "Clementine, Strawberry, Amarok");
        assert_eq!(v["files"][2]["status"], "error");
    }
}
