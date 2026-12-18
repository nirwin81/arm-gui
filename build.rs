use cxx_qt_build::{CxxQtBuilder, QmlModule};

const QML_FILES: &[&str] = &[
    "qml/Main.qml",
    "qml/OptionsPanel.qml",
    "qml/ResultsView.qml",
    "qml/SummaryView.qml",
    "qml/RawOutputView.qml",
    "qml/LocationsView.qml",
    "qml/SettingsDialog.qml",
    "qml/StatusBanner.qml",
    "qml/Badge.qml",
    "qml/LocationPicker.qml",
    "qml/FolderTreeDialog.qml",
];

fn main() {
    for f in QML_FILES {
        println!("cargo:rerun-if-changed={f}");
    }
    // The QML files are added as plain resources rather than as the module's
    // qml_files: qml_files are compiled ahead of time to C++ by qmlcachegen,
    // which uses Qt's private API and ties the binary to the exact Qt minor
    // version it was built with. That would break the .deb/.rpm packages on
    // the next distribution Qt update. Qt compiles them at startup instead
    // (and caches the result), which takes milliseconds for this UI.
    // They are still served from qrc:/qt/qml/ArmGui/qml/.
    CxxQtBuilder::new_qml_module(QmlModule::new("ArmGui"))
        // Qt Core is always linked; Gui and Qml come from cxx-qt-lib features.
        // Qt Qml needs Qt Network on macOS.
        .qt_module("Network")
        .qt_module("Widgets")
        .files(["src/bridge.rs"])
        .cpp_file("src/cpp/application.cpp")
        // FolderTreeModel: moc'd and registered in the ArmGui QML module.
        .cpp_files(["src/cpp/foldertreemodel.h", "src/cpp/foldertreemodel.cpp"])
        // Available as qrc:/qt/qml/ArmGui/resources/arm-gui.png
        .qrc_resources(QML_FILES.iter().copied().chain(["resources/arm-gui.png"]).collect::<Vec<_>>())
        .build();

    // Windows: embed the .ico so Explorer and the taskbar show the logo.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=packaging/windows/arm-gui.rc");
        println!("cargo:rerun-if-changed=packaging/icons/arm-gui.ico");
        embed_resource::compile("packaging/windows/arm-gui.rc", embed_resource::NONE)
            .manifest_optional()
            .expect("failed to embed the Windows icon");
    }
}
