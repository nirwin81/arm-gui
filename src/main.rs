// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod args;
mod bridge;
mod locator;
mod parser;
mod runner;

use cxx_qt_lib::{QQmlApplicationEngine, QUrl};

fn main() {
    // Fusion looks consistent and follows the system's light/dark palette.
    // Qt's native Windows style is always light, so Fusion is used there too;
    // macOS keeps its native style, which already follows dark mode.
    if cfg!(any(target_os = "linux", windows))
        && std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none()
    {
        std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Fusion");
    }

    let args: Vec<String> = std::env::args().collect();
    bridge::qobject::create_application(&args, env!("CARGO_PKG_VERSION"));

    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/ArmGui/qml/Main.qml"));
    }
    let code = bridge::qobject::exec_application();
    drop(engine);
    bridge::qobject::destroy_application();
    std::process::exit(code);
}
