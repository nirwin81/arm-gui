import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Pane {
    id: root
    required property var controller
    readonly property var locations: {
        try { return JSON.parse(controller.locationsJson || "[]") } catch (e) { return [] }
    }

    ColumnLayout {
        anchors.fill: parent
        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: "Places a rating can be stored in a file, as reported by \"arm -l\". "
                  + "Use these with \"Write\" and \"Rating source\". Not every location applies to every "
                  + "file type: when choosing per file type, only the ones that do are offered."
            opacity: 0.75
        }
        Label {
            visible: root.locations.length === 0
            text: "arm was not found, so the list is unavailable."
            color: "#c62828"
        }
        ListView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: root.locations
            ScrollBar.vertical: ScrollBar {}
            delegate: Rectangle {
                required property var modelData
                required property int index
                width: ListView.view.width
                height: 30
                color: index % 2 ? palette.alternateBase : palette.base
                readonly property int paren: modelData.label.indexOf(" (")
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 10
                    anchors.rightMargin: 10
                    spacing: 14
                    Label {
                        text: modelData.number
                        font.bold: true
                        Layout.preferredWidth: 28
                        horizontalAlignment: Text.AlignRight
                    }
                    Label {
                        text: parent.parent.paren > 0 ? modelData.label.substring(0, parent.parent.paren) : modelData.label
                        Layout.preferredWidth: 380
                        elide: Text.ElideRight
                    }
                    Label {
                        text: parent.parent.paren > 0 ? modelData.label.substring(parent.parent.paren + 2, modelData.label.length - 1) : ""
                        Layout.fillWidth: true
                        elide: Text.ElideRight
                        opacity: 0.75
                    }
                }
            }
        }
    }
}
