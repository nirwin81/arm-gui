import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Pane {
    id: root
    padding: 0

    property var report: null
    property bool running: false
    // Paths below these folders are shown relative to them: to the folder
    // itself when there is one, else starting with its name.
    property var rootPaths: []

    // For comparing paths: one kind of separator, and on Windows one case.
    // The folders come from the folder tree with "/", while arm may print
    // "\" on Windows.
    function comparable(path) {
        const p = path.replace(/\\/g, "/")
        const folded = Qt.platform.os === "windows" ? p.toLowerCase() : p
        // Positions must still match the original path to cut it.
        return folded.length === p.length ? folded : p
    }

    function displayPath(p) {
        const q = comparable(p)
        for (const root of rootPaths) {
            const r = comparable(root).replace(/\/+$/, "")
            if (r === "" || q.length <= r.length || !q.startsWith(r) || q[r.length] !== "/")
                continue
            if (rootPaths.length === 1)
                return p.substring(r.length + 1)
            return p.substring(r.lastIndexOf("/") + 1)
        }
        return p
    }

    // path -> true for expanded rows; `expandedRev` forces delegates to update.
    property var expanded: ({})
    property int expandedRev: 0

    readonly property var allFiles: report ? report.files : []
    readonly property var filters: [
        { label: "All files", test: f => true },
        { label: "Ratings differ", test: f => f.differs },
        { label: "Has a rating", test: f => f.ratings.length > 0 },
        // By ratings, not status: in a write run an unrated file's status
        // becomes "skipped". Unreadable files show no ratings only because
        // they could not be read.
        { label: "No rating", test: f => f.ratings.length === 0 && f.status !== "error" },
        { label: "Written / would write", test: f => f.status === "written" || f.status === "wouldWrite" },
        { label: "Already up to date", test: f => f.status === "upToDate" },
        { label: "Skipped", test: f => f.status === "skipped" },
        { label: "Errors / failed", test: f => f.status === "error" || f.status === "failed" }
    ]
    readonly property var shownFiles: {
        const q = search.text.trim().toLowerCase()
        const test = filters[filterBox.currentIndex].test
        return allFiles.filter(f => test(f) && (q === "" || f.path.toLowerCase().indexOf(q) >= 0
                                                 || f.ratings.some(r => r.setBy.toLowerCase().indexOf(q) >= 0)))
    }

    onReportChanged: {
        expanded = {}
        expandedRev++
    }

    function expandAll() {
        const e = {}
        for (const f of shownFiles) e[f.path] = true
        expanded = e
        expandedRev++
    }
    function collapseAll() {
        expanded = {}
        expandedRev++
    }
    function toggle(path) {
        expanded[path] = !expanded[path]
        expandedRev++
    }

    function stars(t) {
        let s = ""
        for (const c of t) s += c === "*" ? "★" : c === "-" ? "☆" : c
        return s
    }

    readonly property var statusInfo: ({
        rated: ["Rated", "#2e7d32"],
        unrated: ["No rating", "#757575"],
        error: ["Unreadable", "#c62828"],
        written: ["Written", "#1565c0"],
        wouldWrite: ["Would write", "#6a1b9a"],
        upToDate: ["Up to date", "#00796b"],
        skipped: ["Skipped", "#ef6c00"],
        failed: ["Failed", "#c62828"]
    })

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        RowLayout {
            Layout.fillWidth: true
            Layout.margins: 8
            spacing: 8
            TextField {
                id: search
                Layout.fillWidth: true
                placeholderText: "Filter by path or player…"
                selectByMouse: true
            }
            ComboBox {
                id: filterBox
                model: root.filters.map(f => f.label)
                implicitContentWidthPolicy: ComboBox.WidestText
            }
            Button { text: "Expand all"; onClicked: root.expandAll() }
            Button { text: "Collapse all"; onClicked: root.collapseAll() }
        }

        Label {
            Layout.leftMargin: 10
            Layout.bottomMargin: 4
            opacity: 0.7
            visible: root.report !== null
            text: root.shownFiles.length + " of " + root.allFiles.length + " files shown"
        }

        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            model: root.shownFiles
            reuseItems: false
            ScrollBar.vertical: ScrollBar {}
            spacing: 1

            delegate: Rectangle {
                id: row
                required property var modelData
                required property int index
                readonly property bool isOpen: root.expandedRev >= 0 && !!root.expanded[modelData.path]
                readonly property var info: root.statusInfo[modelData.status] || [modelData.status, "#757575"]

                width: list.width
                height: col.implicitHeight + 12
                color: index % 2 ? palette.alternateBase : palette.base

                ColumnLayout {
                    id: col
                    x: 10
                    y: 6
                    width: parent.width - 20
                    spacing: 4

                    // --- summary line ---
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Label {
                            text: row.isOpen ? "▾" : "▸"
                            opacity: 0.7
                        }
                        Badge { text: row.info[0]; color: row.info[1] }
                        Badge { visible: row.modelData.differs; text: "Differs"; color: "#ad1457" }
                        Label {
                            id: pathLabel
                            Layout.fillWidth: true
                            text: root.displayPath(row.modelData.path)
                            elide: Text.ElideMiddle
                            font.bold: true
                            ToolTip.text: row.modelData.path
                            ToolTip.visible: pathHover.hovered && (truncated || text !== row.modelData.path)
                            ToolTip.delay: 600
                            HoverHandler { id: pathHover }
                        }
                        Label {
                            visible: row.modelData.ratings.length > 0
                            text: row.modelData.ratings.map(r => root.stars(r.starText)).join("   ")
                            color: "#e0a800"
                            font.pixelSize: 15
                        }
                    }
                    Label {
                        visible: row.modelData.statusText !== "" && row.modelData.status !== "unrated"
                        Layout.fillWidth: true
                        Layout.leftMargin: 22
                        text: row.modelData.statusText
                        wrapMode: Text.Wrap
                        opacity: 0.85
                    }

                    // --- details ---
                    RowLayout {
                        visible: row.isOpen && row.modelData.ratings.length > 0
                        Layout.leftMargin: 22
                        Layout.topMargin: 4
                        Layout.fillWidth: true
                        spacing: 16
                        Label { text: "Location"; font.bold: true; opacity: 0.7; Layout.preferredWidth: 300 }
                        Label { text: "Rating"; font.bold: true; opacity: 0.7; Layout.preferredWidth: 120 }
                        Label { text: "Raw value"; font.bold: true; opacity: 0.7; Layout.preferredWidth: 90 }
                        Label { text: "Likely set by"; font.bold: true; opacity: 0.7; Layout.fillWidth: true }
                    }
                    Repeater {
                        model: row.isOpen ? row.modelData.ratings : []
                        delegate: RowLayout {
                            required property var modelData
                            Layout.leftMargin: 22
                            Layout.fillWidth: true
                            spacing: 16
                            Label {
                                text: modelData.location
                                Layout.preferredWidth: 300
                                elide: Text.ElideRight
                            }
                            Label {
                                text: root.stars(modelData.starText)
                                      + (modelData.stars !== null ? "  " + modelData.stars.toFixed(modelData.stars % 1 ? 1 : 0) + "/5" : "")
                                color: "#e0a800"
                                Layout.preferredWidth: 120
                            }
                            Label {
                                text: modelData.raw
                                Layout.preferredWidth: 90
                            }
                            Label {
                                text: modelData.setBy
                                Layout.fillWidth: true
                                wrapMode: Text.Wrap
                            }
                        }
                    }
                    Label {
                        visible: row.isOpen && row.modelData.integrity !== null
                        Layout.leftMargin: 22
                        text: "Integrity check: " + row.modelData.integrity
                        color: row.modelData.integrity === "passed" ? "#2e7d32" : "#c62828"
                        font.bold: true
                    }
                    Repeater {
                        model: row.isOpen ? row.modelData.checks : []
                        delegate: Label {
                            required property var modelData
                            Layout.leftMargin: 36
                            text: (modelData.ok ? "✓  " : "✗  ") + modelData.text
                            color: modelData.ok ? palette.windowText : "#c62828"
                        }
                    }
                    Repeater {
                        model: row.isOpen ? row.modelData.details : []
                        delegate: Label {
                            required property var modelData
                            Layout.leftMargin: 22
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            text: modelData
                            opacity: 0.85
                        }
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    acceptedButtons: Qt.LeftButton
                    onClicked: root.toggle(row.modelData.path)
                    cursorShape: Qt.PointingHandCursor
                }
            }

            Label {
                anchors.centerIn: parent
                visible: list.count === 0
                horizontalAlignment: Text.AlignHCenter
                opacity: 0.6
                text: root.running ? "Running…"
                      : root.report === null ? "Choose a source and an action, then press Run."
                      : root.allFiles.length === 0 ? "No files were listed."
                      : "No files match the filter."
            }
        }
    }
}
