// Hide the console window on Windows release builds.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod args;
mod bridge;
mod locator;
mod parser;
mod runner;

use cxx_qt_lib::{QQmlApplicationEngine, QUrl};

fn main() {
    // Fusion looks consistent and follows light/dark palettes on Linux; on
    // Windows and macOS Qt's native styles are used unless overridden.
    if cfg!(target_os = "linux") && std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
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
