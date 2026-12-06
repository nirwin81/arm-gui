import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    required property var controller
    property var report: null

    readonly property int code: controller.exitCode
    readonly property bool idle: !controller.running && code === -1 && controller.statusText === "Ready"
    color: controller.running ? "#1f6fb2"
         : idle ? palette.window
         : code === 0 ? "#2e7d32"
         : code === 1 ? "#b26a00"
         : "#c62828"
    implicitHeight: row.implicitHeight + 14

    RowLayout {
        id: row
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        spacing: 14

        BusyIndicator {
            visible: root.controller.running
            running: visible
            Layout.preferredHeight: 24
            Layout.preferredWidth: 24
        }
        Label {
            text: root.idle ? "Ready" : root.controller.statusText
            color: root.idle ? palette.windowText : "white"
            font.bold: true
        }
        Label {
            Layout.fillWidth: true
            elide: Text.ElideRight
            color: root.idle ? palette.windowText : "white"
            opacity: 0.9
            text: {
                const r = root.report
                if (!r) return ""
                if (r.errors.length) return r.errors.join("; ")
                const c = r.counts, parts = []
                parts.push(c.total + " files listed")
                if (c.differs) parts.push(c.differs + " with differing ratings")
                if (c.written) parts.push(c.written + (r.summary.testRun ? " would be written" : " written"))
                if (c.skipped) parts.push(c.skipped + " skipped")
                if (c.unrated) parts.push(c.unrated + " without a rating")
                if (c.errors) parts.push(c.errors + " unreadable / failed")
                return parts.join("  ·  ")
            }
        }
        Label {
            visible: !!root.report && root.report.summary.testRun
            text: "TEST RUN: no files changed"
            color: "white"
            font.bold: true
        }
    }
}
