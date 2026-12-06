import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Layouts

Dialog {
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
    required property var controller
    required property var settings

    parent: Overlay.overlay
    anchors.centerIn: parent
    width: Math.min(640, parent ? parent.width - 40 : 640)
    modal: true
    title: "Settings"
    standardButtons: Dialog.Close

    onAboutToShow: pathField.text = settings.armPath

    function apply(path) {
        settings.armPath = path
        controller.locateArm(path)
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        RowLayout {
            spacing: 14
            Image {
                source: Qt.resolvedUrl("../resources/arm-gui.png")
                sourceSize.width: 128
                sourceSize.height: 128
                Layout.preferredWidth: 64
                Layout.preferredHeight: 64
                mipmap: true
            }
            ColumnLayout {
                spacing: 2
                Label {
                    text: "arm-gui " + Qt.application.version
                    font.bold: true
                    font.pixelSize: 18
                }
                Label {
                    text: "A desktop front-end for arm. GPL-3.0-or-later."
                    opacity: 0.75
                }
            }
        }
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 1
            color: palette.mid
        }

        Label {
            text: "Location of the arm program"
            font.bold: true
        }
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            opacity: 0.75
            text: "Leave empty to find it automatically: the copy bundled with arm-gui, then your PATH, "
                  + "~/.local/bin and the usual install folders."
        }
        RowLayout {
            Layout.fillWidth: true
            TextField {
                id: pathField
                Layout.fillWidth: true
                placeholderText: "Find automatically"
                selectByMouse: true
                onAccepted: root.apply(text.trim())
            }
            Button {
                text: "Browse…"
                onClicked: root.openPicker(armFileDialog, pathField.text, true)
            }
        }
        RowLayout {
            Button {
                text: "Apply"
                highlighted: true
                onClicked: root.apply(pathField.text.trim())
            }
            Button {
                text: "Find automatically"
                onClicked: {
                    pathField.text = ""
                    root.apply("")
                }
            }
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: status.implicitHeight + 16
            radius: 4
            color: root.controller.armFound ? "#1f2e7d32" : "#1fc62828"
            border.color: root.controller.armFound ? "#2e7d32" : "#c62828"
            Label {
                id: status
                anchors.fill: parent
                anchors.margins: 8
                wrapMode: Text.Wrap
                text: root.controller.armFound
                      ? "Using arm " + root.controller.armVersion + "\n" + root.controller.armPath
                      : "arm was not found. Install it from the GitHub releases page, or choose the program above."
            }
        }

        Label {
            visible: !root.controller.armFound
            text: "<a href=\"https://github.com/nirwin81/arm\">https://github.com/nirwin81/arm</a>"
            onLinkActivated: link => Qt.openUrlExternally(link)
        }

        Label {
            visible: !root.controller.armFound
            text: "Places searched:"
            font.bold: true
        }
        ScrollView {
            visible: !root.controller.armFound
            Layout.fillWidth: true
            Layout.preferredHeight: 140
            TextArea {
                readOnly: true
                text: root.controller.searchedPaths
                font.pixelSize: 11
                wrapMode: TextEdit.NoWrap
            }
        }
    }

    FileDialog {
        id: armFileDialog
        title: "Choose the arm program"
        onAccepted: {
            pathField.text = root.controller.urlToPath(selectedFile.toString())
            root.apply(pathField.text)
        }
    }
}
