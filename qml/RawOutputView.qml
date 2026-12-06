import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts

Pane {
    id: root
    padding: 0
    required property var controller
    property string monoFont: "monospace"

    function clear() {
        area.text = ""
    }
    function append(text) {
        area.insert(area.length, text)
        if (follow.checked)
            area.cursorPosition = area.length
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: 8
            CheckBox {
                id: follow
                text: "Follow output"
                checked: true
            }
            Item { Layout.fillWidth: true }
            Button {
                text: "Copy all"
                enabled: area.length > 0
                onClicked: {
                    area.selectAll()
                    area.copy()
                    area.deselect()
                }
            }
            Button {
                text: "Save…"
                enabled: area.length > 0
                onClicked: saveDialog.open()
            }
            Button {
                text: "Clear"
                enabled: area.length > 0 && !root.controller.running
                onClicked: root.clear()
            }
        }

        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            TextArea {
                id: area
                readOnly: true
                selectByMouse: true
                wrapMode: TextEdit.NoWrap
                font.family: root.monoFont
                font.pixelSize: 13
                placeholderText: "arm's output appears here while it runs."
            }
        }
    }

    FileDialog {
        id: saveDialog
        title: "Save output"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "txt"
        nameFilters: ["Text files (*.txt)", "All files (*)"]
        onAccepted: {
            const err = root.controller.saveTextFile(selectedFile.toString(), area.text)
            if (err !== "")
                errorDialog.show(err)
        }
    }
    Dialog {
        id: errorDialog
        parent: Overlay.overlay
        anchors.centerIn: parent
        modal: true
        title: "Could not save"
        standardButtons: Dialog.Ok
        property alias message: msg.text
        function show(m) { message = m; open() }
        Label { id: msg; wrapMode: Text.Wrap }
    }
}
