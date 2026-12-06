import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Pane {
    id: root
    property var report: null
    required property var controller

    readonly property var summary: report ? report.summary : null

    ScrollView {
        id: scroll
        anchors.fill: parent
        contentWidth: availableWidth
        clip: true

        ColumnLayout {
            width: scroll.availableWidth
            spacing: 10

            Label {
                visible: root.report === null
                text: root.controller.running ? "Running…" : "Run arm to see a summary here."
                opacity: 0.6
            }

            Label {
                visible: root.controller.lastCommand !== ""
                Layout.fillWidth: true
                wrapMode: Text.WrapAnywhere
                text: "Command:  " + root.controller.lastCommand
                opacity: 0.75
            }

            Repeater {
                model: root.report ? root.report.errors : []
                delegate: Label {
                    required property string modelData
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: "#c62828"
                    font.bold: true
                    text: "Error: " + modelData
                }
            }

            Repeater {
                model: root.report ? root.report.header : []
                delegate: Label {
                    required property string modelData
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    text: modelData
                    font.bold: modelData.startsWith("TEST RUN")
                }
            }

            Label {
                visible: !!root.summary && root.summary.present
                text: "Summary"
                font.pixelSize: 18
                font.bold: true
                Layout.topMargin: 6
            }
            Label {
                visible: !!root.summary && root.summary.note !== ""
                text: root.summary ? root.summary.note : ""
                font.bold: true
                color: "#6a1b9a"
                Layout.fillWidth: true
                wrapMode: Text.Wrap
            }

            Repeater {
                model: root.summary ? root.summary.rows : []
                delegate: ColumnLayout {
                    id: rowItem
                    required property var modelData
                    Layout.fillWidth: true
                    spacing: 2
                    readonly property bool isExit: modelData.label === "Exit code"

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        Label {
                            text: rowItem.modelData.label
                            Layout.preferredWidth: 220
                            font.bold: rowItem.isExit
                        }
                        Label {
                            text: rowItem.modelData.value
                            Layout.preferredWidth: 60
                            horizontalAlignment: Text.AlignRight
                            font.bold: true
                            color: rowItem.isExit ? (rowItem.modelData.value === 0 ? "#2e7d32" : "#c62828")
                                                  : palette.windowText
                        }
                        Label {
                            text: rowItem.modelData.detail
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            opacity: 0.75
                        }
                    }
                    Repeater {
                        model: rowItem.modelData.children
                        delegate: RowLayout {
                            required property var modelData
                            Layout.leftMargin: 24
                            Layout.fillWidth: true
                            spacing: 12
                            Label {
                                text: modelData.label
                                Layout.preferredWidth: 196
                                wrapMode: Text.Wrap
                                opacity: 0.85
                            }
                            Label {
                                text: modelData.value
                                Layout.preferredWidth: 60
                                horizontalAlignment: Text.AlignRight
                            }
                            Item { Layout.fillWidth: true }
                        }
                    }
                }
            }
        }
    }
}
