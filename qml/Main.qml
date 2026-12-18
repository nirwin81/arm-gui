import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ArmGui

ApplicationWindow {
    id: win
    width: 1240
    height: 800
    minimumWidth: 860
    minimumHeight: 560
    visible: true
    title: "arm-gui"

    readonly property string monoFont: Qt.platform.os === "windows" ? "Consolas"
                                     : Qt.platform.os === "osx" ? "Menlo" : "monospace"
    property var report: null
    // Source folders of the current results, used to show relative paths.
    property var runRoots: []

    Settings {
        id: settings
        category: "general"
        property string armPath: ""
        property string lastSource: ""
        property bool lastSourceIsDir: true
        // JSON list of the source folders.
        property string lastSourceDirsJson: ""
        property string lastDest: ""
        property int checkMode: 1
        // Per-file-type locations for -w and -sr: {byFormat: {Mpeg: 1, ...}, other: N}.
        property bool writePerType: false
        property string writePerTypeJson: ""
        property bool onlyPerType: false
        property string onlyPerTypeJson: ""
        property alias windowWidth: win.width
        property alias windowHeight: win.height
    }

    ArmController {
        id: arm
    }

    Connections {
        target: arm
        function onRunStarted() {
            win.report = null
            win.runRoots = options.sourceIsDir ? options.sourceDirs.slice() : []
            rawView.clear()
            tabs.currentIndex = 2
        }
        function onOutputAppended(text) {
            rawView.append(text)
        }
        function onRunFinished(code) {
            try {
                win.report = arm.reportJson ? JSON.parse(arm.reportJson) : null
            } catch (e) {
                win.report = null
            }
            if (win.report && win.report.files.length > 0)
                tabs.currentIndex = 0
            else if (win.report && win.report.summary.present)
                tabs.currentIndex = 1
        }
    }

    Component.onCompleted: {
        arm.locateArm(settings.armPath)
        if (!arm.armFound)
            settingsDialog.open()
        const shot = arm.env("ARM_GUI_SCREENSHOT")
        if (shot !== "")
            selfTest.start(shot)
    }

    ColumnLayout {
        id: rootLayout
        anchors.fill: parent
        spacing: 0

        ToolBar {
            Layout.fillWidth: true
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 6
                spacing: 10
                Image {
                    source: Qt.resolvedUrl("../resources/arm-gui.png")
                    sourceSize.width: 64
                    sourceSize.height: 64
                    Layout.preferredWidth: 30
                    Layout.preferredHeight: 30
                    Layout.topMargin: 3
                    Layout.bottomMargin: 3
                    smooth: true
                    mipmap: true
                }
                Label {
                    text: "arm-gui"
                    font.bold: true
                    font.pixelSize: 16
                }
                Rectangle {
                    width: 10; height: 10; radius: 5
                    color: arm.armFound ? "#2e9d4f" : "#d03b3b"
                }
                Label {
                    Layout.fillWidth: true
                    elide: Text.ElideMiddle
                    text: arm.armFound ? ("arm " + arm.armVersion + "  —  " + arm.armPath)
                                       : "arm was not found. Open Settings to choose where it is."
                    color: arm.armFound ? palette.windowText : "#d03b3b"
                }
                ToolButton {
                    text: "Settings…"
                    onClicked: settingsDialog.open()
                }
            }
        }

        SplitView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            orientation: Qt.Horizontal

            OptionsPanel {
                id: options
                SplitView.preferredWidth: 400
                SplitView.minimumWidth: 330
                controller: arm
                settings: settings
                monoFont: win.monoFont
                onRunRequested: function (json) {
                    arm.run(json)
                }
            }

            ColumnLayout {
                SplitView.fillWidth: true
                spacing: 0

                StatusBanner {
                    Layout.fillWidth: true
                    controller: arm
                    report: win.report
                }

                TabBar {
                    id: tabs
                    Layout.fillWidth: true
                    TabButton { text: win.report ? "Results (" + win.report.files.length + ")" : "Results" }
                    TabButton { text: "Summary" }
                    TabButton { text: "Output" }
                    TabButton { text: "Locations" }
                }

                StackLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    currentIndex: tabs.currentIndex

                    ResultsView {
                        id: resultsView
                        report: win.report
                        rootPaths: win.runRoots
                        running: arm.running
                    }
                    SummaryView {
                        report: win.report
                        controller: arm
                    }
                    RawOutputView {
                        id: rawView
                        controller: arm
                        monoFont: win.monoFont
                    }
                    LocationsView {
                        controller: arm
                    }
                }
            }
        }
    }

    // Drop a file, or one or more folders, anywhere to use them as the source.
    DropArea {
        anchors.fill: parent
        keys: ["text/uri-list"]
        onEntered: function (drag) {
            drag.accepted = drag.hasUrls
        }
        onDropped: function (drop) {
            if (!drop.hasUrls || drop.urls.length === 0)
                return
            const paths = drop.urls.map(u => arm.urlToPath(u.toString()))
            const dirs = paths.filter(p => arm.isDir(p))
            if (dirs.length > 0)
                options.setSourceDirs(dirs)
            else
                options.setSourceFile(paths[0])
            drop.accept()
        }
        Rectangle {
            anchors.fill: parent
            visible: parent.containsDrag
            color: "#302a7fd4"
            border.color: "#2a7fd4"
            border.width: 3
            Label {
                anchors.centerIn: parent
                text: "Drop a file or folders to use as the source"
                font.pixelSize: 20
                color: "#2a7fd4"
            }
        }
    }

    SettingsDialog {
        id: settingsDialog
        controller: arm
        settings: settings
    }

    // Offscreen self-test: ARM_GUI_SCREENSHOT=out.png [ARM_GUI_SOURCE=dir[;dir…]|file]
    // [ARM_GUI_TAB=n] runs a check, captures the window and quits.
    Timer {
        id: selfTest
        property string path: ""
        property int phase: 0
        interval: 600
        function start(p) {
            path = p
            const src = arm.env("ARM_GUI_SOURCE")
            if (src !== "") {
                if (arm.isDir(src.split(";")[0]))
                    options.setSourceDirs(src.split(";"))
                else
                    options.setSourceFile(src)
            }
            const mode = arm.env("ARM_GUI_MODE")
            if (mode !== "")
                options.applyTestMode(mode)
            phase = 0
            restart()
        }
        onTriggered: {
            if (phase === 0 && arm.env("ARM_GUI_SOURCE") !== "") {
                options.runNow()
                phase = 1
                restart()
                return
            }
            if (arm.running) {
                restart()
                return
            }
            const tab = arm.env("ARM_GUI_TAB")
            if (tab !== "")
                tabs.currentIndex = parseInt(tab)
            if (arm.env("ARM_GUI_EXPAND") !== "")
                resultsView.expandAll()
            Qt.callLater(function () {
                const target = arm.env("ARM_GUI_MODE") === "folders" ? options.folderDialogContent : rootLayout
                target.grabToImage(function (img) {
                    // Written to <screenshot>.txt as well as logged: some Qt
                    // builds send log output to journald instead of stderr.
                    const status = "selftest: armFound=" + arm.armFound + " armPath=" + arm.armPath
                                 + " files=" + (win.report ? win.report.files.length : -1)
                    console.info(status)
                    arm.saveTextFile(selfTest.path + ".txt", status + "\n")
                    img.saveToFile(selfTest.path)
                    Qt.quit()
                })
            })
        }
    }
}
