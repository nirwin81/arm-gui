import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts

Pane {
    id: root

    // Open a file/folder picker at the path typed in its field (a file's
    // folder, with the file selected), or in the home folder when the field
    // is blank or holds nothing usable.
    function openPicker(dialog, path, isFileDialog) {
        const file = isFileDialog ? root.controller.existingFileUrl(path) : ""
        if (file !== "")
            dialog.selectedFile = file
        const folder = root.controller.dialogFolder(path)
        dialog.currentFolder = folder !== "" ? folder
                             : StandardPaths.writableLocation(StandardPaths.HomeLocation)
        dialog.open()
    }
    padding: 0

    required property var controller
    required property var settings
    property string monoFont: "monospace"

    signal runRequested(string json)

    readonly property var locations: {
        try {
            return JSON.parse(controller.locationsJson || "[]")
        } catch (e) {
            return []
        }
    }
    readonly property var formats: {
        try {
            return JSON.parse(controller.formatsJson || "[]")
        } catch (e) {
            return []
        }
    }

    function loadPerType(json) {
        try {
            const v = JSON.parse(json || "{}")
            return { byFormat: v.byFormat || {}, other: v.other || 0 }
        } catch (e) {
            return { byFormat: {}, other: 0 }
        }
    }
    function savePerType(picker) {
        return JSON.stringify({ byFormat: picker.byFormat, other: picker.otherNumber })
    }

    // ---- option state -------------------------------------------------
    property bool sourceIsDir: settings.lastSourceIsDir
    property string sourcePath: settings.lastSource
    // 0 = none, 1 = -c, 2 = -cd
    property int checkMode: settings.checkMode
    property bool writeEnabled: false
    property bool onlyEnabled: false
    property bool destEnabled: false
    property string destDir: settings.lastDest
    property bool replaceExisting: false
    property bool testRun: true

    readonly property var options: ({
        sourceIsDir: sourceIsDir,
        sourcePath: sourcePath,
        checkMode: ["none", "check", "checkDiff"][checkMode],
        write: writeEnabled ? writePicker.plan : null,
        only: onlyEnabled ? onlyPicker.plan : null,
        destDir: writeEnabled && destEnabled ? destDir : "",
        replaceExisting: writeEnabled && destEnabled && replaceExisting,
        testRun: writeEnabled && testRun
    })
    readonly property string optionsJson: JSON.stringify(options)
    // controller.armPath is referenced so this re-evaluates when arm changes.
    readonly property var preview: {
        controller.armPath
        return JSON.parse(controller.preview(optionsJson))
    }
    readonly property bool canRun: !controller.running && preview.errors.length === 0

    onSourcePathChanged: settings.lastSource = sourcePath
    onSourceIsDirChanged: settings.lastSourceIsDir = sourceIsDir
    onCheckModeChanged: settings.checkMode = checkMode
    onDestDirChanged: settings.lastDest = destDir

    Component.onCompleted: {
        const w = loadPerType(settings.writePerTypeJson)
        writePicker.byFormat = w.byFormat
        writePicker.otherNumber = w.other
        const o = loadPerType(settings.onlyPerTypeJson)
        onlyPicker.byFormat = o.byFormat
        onlyPicker.otherNumber = o.other
    }

    function setSource(path, isDir) {
        sourceIsDir = isDir
        sourcePath = path
    }

    function runNow() {
        if (!canRun)
            return
        if (preview.modifiesOriginals)
            confirmDialog.open()
        else
            runRequested(optionsJson)
    }

    // Used by the screenshot self-test only.
    function applyTestMode(mode) {
        if (mode === "cd") checkMode = 2
        if (mode === "write") { checkMode = 0; writeEnabled = true; writePicker.perType = false; writePicker.allNumber = 6; testRun = true }
        if (mode === "inplace") { checkMode = 0; writeEnabled = true; writePicker.perType = false; writePicker.allNumber = 6; testRun = false }
    }

    ColumnLayout {
    anchors.fill: parent
    spacing: 0

    ScrollView {
        id: scroll
        Layout.fillWidth: true
        Layout.fillHeight: true
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 12

            Item { Layout.preferredHeight: 2 }

            // ---------------- Source ----------------
            GroupBox {
                title: "Source"
                Layout.fillWidth: true
                Layout.leftMargin: 12
                Layout.rightMargin: 12

                ColumnLayout {
                    anchors.fill: parent
                    RowLayout {
                        RadioButton {
                            text: "Folder (searched recursively)"
                            checked: root.sourceIsDir
                            onToggled: root.sourceIsDir = true
                        }
                        RadioButton {
                            text: "Single file"
                            checked: !root.sourceIsDir
                            onToggled: root.sourceIsDir = false
                        }
                    }
                    RowLayout {
                        TextField {
                            Layout.fillWidth: true
                            placeholderText: root.sourceIsDir ? "Music folder…" : "Audio file…"
                            text: root.sourcePath
                            onTextEdited: root.sourcePath = text
                            selectByMouse: true
                        }
                        Button {
                            text: "Browse…"
                            onClicked: root.sourceIsDir ? root.openPicker(sourceFolderDialog, root.sourcePath, false)
                                                       : root.openPicker(sourceFileDialog, root.sourcePath, true)
                        }
                    }
                    Label {
                        text: "Tip: you can also drop a file or folder onto the window."
                        opacity: 0.65
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
            }

            // ---------------- Check ----------------
            GroupBox {
                title: "Check"
                Layout.fillWidth: true
                Layout.leftMargin: 12
                Layout.rightMargin: 12

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 0
                    RadioButton {
                        text: "Show every file's ratings  (-c)"
                        checked: root.checkMode === 1
                        onToggled: root.checkMode = 1
                    }
                    RadioButton {
                        text: "Only files whose ratings disagree  (-cd)"
                        checked: root.checkMode === 2
                        onToggled: root.checkMode = 2
                    }
                    RadioButton {
                        text: "Don't check"
                        checked: root.checkMode === 0
                        onToggled: root.checkMode = 0
                    }
                }
            }

            // ---------------- Write ----------------
            GroupBox {
                title: "Write"
                Layout.fillWidth: true
                Layout.leftMargin: 12
                Layout.rightMargin: 12

                ColumnLayout {
                    anchors.fill: parent
                    CheckBox {
                        text: "Write each file's rating to:"
                        checked: root.writeEnabled
                        onToggled: {
                            root.writeEnabled = checked
                            if (checked)
                                root.testRun = true // safe default each time
                        }
                    }
                    LocationPicker {
                        id: writePicker
                        Layout.fillWidth: true
                        Layout.leftMargin: 28
                        enabled: root.writeEnabled
                        forWrite: true
                        locations: root.locations
                        formats: root.formats
                        perType: root.settings.writePerType
                        onPerTypeChanged: root.settings.writePerType = perType
                        onByFormatChanged: root.settings.writePerTypeJson = root.savePerType(writePicker)
                        onOtherNumberChanged: root.settings.writePerTypeJson = root.savePerType(writePicker)
                    }
                    Label {
                        Layout.fillWidth: true
                        Layout.leftMargin: 28
                        visible: writePicker.perType && writePicker.perTypeAvailable && writePicker.expanded
                        wrapMode: Text.Wrap
                        opacity: 0.65
                        font.pixelSize: 11
                        text: "Files of a type set to \"Don't write\" are skipped."
                    }
                    CheckBox {
                        text: "Test run only, change no files  (-t)"
                        enabled: root.writeEnabled
                        checked: root.testRun
                        onToggled: root.testRun = checked
                        Layout.fillWidth: true
                    }
                    CheckBox {
                        text: "Save changed files to another folder  (-dd)"
                        enabled: root.writeEnabled
                        checked: root.destEnabled
                        onToggled: root.destEnabled = checked
                        Layout.fillWidth: true
                    }
                    RowLayout {
                        enabled: root.writeEnabled && root.destEnabled
                        Layout.leftMargin: 28
                        TextField {
                            Layout.fillWidth: true
                            placeholderText: "Destination folder…"
                            text: root.destDir
                            onTextEdited: root.destDir = text
                            selectByMouse: true
                        }
                        Button {
                            text: "Browse…"
                            onClicked: root.openPicker(destFolderDialog, root.destDir, false)
                        }
                    }
                    CheckBox {
                        Layout.leftMargin: 28
                        text: "Replace files that already exist there  (-dr)"
                        enabled: root.writeEnabled && root.destEnabled
                        checked: root.replaceExisting
                        onToggled: root.replaceExisting = checked
                    }
                }
            }

            // ---------------- Read from ----------------
            GroupBox {
                title: "Rating source"
                Layout.fillWidth: true
                Layout.leftMargin: 12
                Layout.rightMargin: 12

                ColumnLayout {
                    anchors.fill: parent
                    CheckBox {
                        text: "Only use the rating stored in:  (-sr)"
                        checked: root.onlyEnabled
                        onToggled: root.onlyEnabled = checked
                    }
                    LocationPicker {
                        id: onlyPicker
                        Layout.fillWidth: true
                        Layout.leftMargin: 28
                        enabled: root.onlyEnabled
                        locations: root.locations
                        formats: root.formats
                        perType: root.settings.onlyPerType
                        onPerTypeChanged: root.settings.onlyPerType = perType
                        onByFormatChanged: root.settings.onlyPerTypeJson = root.savePerType(onlyPicker)
                        onOtherNumberChanged: root.settings.onlyPerTypeJson = root.savePerType(onlyPicker)
                    }
                    Label {
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        opacity: 0.65
                        font.pixelSize: 11
                        text: "Otherwise every location is read (also for file types set to \"Every location\"). "
                              + "When writing, if they disagree the first non-zero rating found is used."
                    }
                }
            }

            Item { Layout.preferredHeight: 4 }
        }
    }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 1
            color: palette.mid
        }
        GroupBox {
            title: "Command"
            Layout.fillWidth: true
            Layout.margins: 12

            ColumnLayout {
                anchors.fill: parent
                TextArea {
                    id: commandText
                    Layout.fillWidth: true
                    readOnly: true
                    selectByMouse: true
                    wrapMode: TextEdit.WrapAnywhere
                    font.family: root.monoFont
                    font.pixelSize: 12
                    text: root.preview.command
                }
                Repeater {
                    model: root.preview.errors
                    Label {
                        required property string modelData
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: "#c0392b"
                        text: "•  " + modelData
                    }
                }
                Label {
                    Layout.fillWidth: true
                    visible: root.preview.errors.length === 0 && root.preview.modifiesOriginals
                    wrapMode: Text.Wrap
                    color: "#b9770e"
                    text: "⚠  This will change your original files."
                }
                RowLayout {
                    Layout.fillWidth: true
                    Button {
                        text: "Copy"
                        onClicked: {
                            commandText.selectAll()
                            commandText.copy()
                            commandText.deselect()
                        }
                    }
                    Item { Layout.fillWidth: true }
                    Button {
                        text: "Cancel"
                        visible: root.controller.running
                        onClicked: root.controller.cancel()
                    }
                    Button {
                        text: root.controller.running ? "Running…" : "Run"
                        highlighted: true
                        enabled: root.canRun
                        onClicked: root.runNow()
                    }
                }
            }
        }

    }

    FolderDialog {
        id: sourceFolderDialog
        title: "Choose a music folder"
        onAccepted: root.setSource(root.controller.urlToPath(selectedFolder.toString()), true)
    }
    FileDialog {
        id: sourceFileDialog
        title: "Choose an audio file"
        nameFilters: ["Audio files (*.mp3 *.flac *.ogg *.oga *.opus *.spx *.m4a *.mp4 *.aac *.ape *.wv *.mpc *.wav *.aif *.aiff)", "All files (*)"]
        onAccepted: root.setSource(root.controller.urlToPath(selectedFile.toString()), false)
    }
    FolderDialog {
        id: destFolderDialog
        title: "Choose where to save changed files"
        onAccepted: root.destDir = root.controller.urlToPath(selectedFolder.toString())
    }

    Dialog {
        id: confirmDialog
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        width: Math.min(520, parent ? parent.width - 40 : 520)
        title: "Change original files?"

        ColumnLayout {
            width: confirmDialog.availableWidth
            spacing: 16
            Label {
                Layout.fillWidth: true
                wrapMode: Text.Wrap
                text: "This run writes ratings directly into your original files"
                      + (root.sourceIsDir ? " in\n" + root.sourcePath + " and every folder below it." : ":\n" + root.sourcePath)
                      + "\n\narm checks each file after writing and restores it if the check fails, "
                      + "but you may want to do a test run first, or save the changed files to another folder."
            }
            RowLayout {
                Layout.fillWidth: true
                Button {
                    text: "Test run first"
                    onClicked: {
                        root.testRun = true
                        confirmDialog.close()
                        root.runRequested(root.optionsJson)
                    }
                }
                Item { Layout.fillWidth: true }
                Button {
                    text: "Cancel"
                    onClicked: confirmDialog.reject()
                }
                Button {
                    text: "Change originals"
                    highlighted: true
                    onClicked: confirmDialog.accept()
                }
            }
        }
        onAccepted: root.runRequested(root.optionsJson)
    }
}
