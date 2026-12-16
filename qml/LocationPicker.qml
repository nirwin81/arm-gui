import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Chooses the location(s) for -w or -sr: one location for every file, or a
// location per file type (audio format) plus one for all other files.
// `plan` is the `args::LocationPlan` JSON object for the choice.
ColumnLayout {
    id: root

    // All locations from `arm -l`: [{number, label}].
    required property var locations
    // Per format from `arm -lf`: [{name, title, exts, locations: [{number, label, readOnly}]}].
    // Empty when arm is too old for -lf.
    required property var formats
    // True for -w: read-only locations can't be chosen.
    property bool forWrite: false
    // Shown for a file type with no location of its own.
    property string noneText: forWrite ? "Don't write" : "Every location"

    // ---- state ----
    property bool perType: false
    // Location for every file (perType false).
    property int allNumber: 1
    // perType: format name -> location number (absent or 0 = none).
    property var byFormat: ({})
    // perType: location for files of other types (0 = none).
    property int otherNumber: 0

    // The per-file-type group is shown.
    property bool expanded: perType

    readonly property bool perTypeAvailable: formats.length > 0

    // e.g. "MP3: 1, FLAC: 6, other files: 8"
    readonly property string summary: {
        const parts = []
        for (const f of formats) {
            const n = byFormat[f.name] || 0
            if (n > 0)
                parts.push(f.title + ": " + n)
        }
        parts.push("other files: " + (otherNumber > 0 ? otherNumber : noneText.toLowerCase()))
        return parts.join(", ")
    }

    readonly property var plan: {
        if (!perType || !perTypeAvailable)
            return { byType: [], other: allNumber > 0 ? allNumber : null }
        const byType = []
        for (const f of formats) {
            const n = byFormat[f.name] || 0
            // Only what the row's ComboBox can show (a saved choice may no
            // longer apply, e.g. after switching arm versions).
            if (n > 0 && f.locations.some(l => l.number === n && !(forWrite && l.readOnly)))
                for (const ext of f.exts)
                    byType.push({ ext: ext, location: n })
        }
        return { byType: byType, other: otherNumber > 0 ? otherNumber : null }
    }

    // Locations that can be used for every file. For -w, those writable in
    // at least one format (when the formats are known).
    readonly property var allChoices: {
        let list = locations
        if (forWrite && perTypeAvailable)
            list = list.filter(l => formats.some(f => f.locations.some(fl => fl.number === l.number && !fl.readOnly)))
        return list.map(l => ({ text: l.number + ".  " + l.label, number: l.number }))
    }

    function choicesFor(format) {
        const list = format.locations.filter(l => !(root.forWrite && l.readOnly))
        return [{ text: root.noneText, number: 0 }]
            .concat(list.map(l => ({ text: l.number + ".  " + l.label, number: l.number })))
    }

    function indexOf(choices, number) {
        const i = choices.findIndex(c => c.number === number)
        return i < 0 ? 0 : i
    }

    function setFormat(name, number) {
        const m = Object.assign({}, byFormat)
        if (number > 0)
            m[name] = number
        else
            delete m[name]
        byFormat = m
    }

    ButtonGroup { id: modeGroup }

    RadioButton {
        text: "Same location for all file types"
        ButtonGroup.group: modeGroup
        checked: !root.perType || !root.perTypeAvailable
        onToggled: {
            root.perType = false
            root.expanded = false
        }
    }

    ComboBox {
        id: allCombo
        Layout.fillWidth: true
        Layout.leftMargin: 28
        enabled: !root.perType || !root.perTypeAvailable
        model: root.allChoices
        textRole: "text"
        valueRole: "number"
        currentIndex: root.indexOf(root.allChoices, root.allNumber)
        onActivated: index => root.allNumber = root.allChoices[index].number
        displayText: currentText
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 0
        RadioButton {
            text: "Choose per file type"
            ButtonGroup.group: modeGroup
            enabled: root.perTypeAvailable
            checked: root.perType && root.perTypeAvailable
            onToggled: {
                root.perType = true
                root.expanded = true
            }
        }
        ToolButton {
            visible: root.perTypeAvailable
            text: root.expanded ? "▾" : "▸"
            onClicked: root.expanded = !root.expanded
            ToolTip.visible: hovered
            ToolTip.delay: 500
            ToolTip.text: root.expanded ? "Hide the file types" : "Show the file types"
        }
        Label {
            // What was chosen, while the group is collapsed.
            visible: root.perType && root.perTypeAvailable && !root.expanded
            Layout.fillWidth: true
            Layout.leftMargin: 6
            elide: Text.ElideRight
            opacity: 0.7
            text: root.summary
        }
    }

    Label {
        visible: !root.perTypeAvailable && root.locations.length > 0
        Layout.fillWidth: true
        Layout.leftMargin: 28
        wrapMode: Text.Wrap
        opacity: 0.65
        font.pixelSize: 11
        text: "Choosing a location per file type needs arm 0.1.1 or later."
    }

    Frame {
        visible: root.expanded && root.perTypeAvailable
        enabled: root.perType
        Layout.fillWidth: true
        Layout.leftMargin: 28

        GridLayout {
            anchors.left: parent.left
            anchors.right: parent.right
            columns: 2
            columnSpacing: 10
            rowSpacing: 4

            Repeater {
                model: root.formats
                delegate: ColumnLayout {
                    id: fmtLabel
                    required property var modelData
                    required property int index
                    Layout.row: index
                    Layout.column: 0
                    Layout.preferredWidth: 120
                    spacing: 0
                    Label {
                        text: fmtLabel.modelData.title
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                    Label {
                        text: fmtLabel.modelData.exts.map(e => "." + e).join(" ")
                        opacity: 0.6
                        font.pixelSize: 10
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }
            }
            Repeater {
                model: root.formats
                delegate: ComboBox {
                    id: fmtCombo
                    required property var modelData
                    required property int index
                    readonly property var choices: root.choicesFor(modelData)
                    Layout.row: index
                    Layout.column: 1
                    Layout.fillWidth: true
                    model: choices
                    textRole: "text"
                    valueRole: "number"
                    currentIndex: root.indexOf(choices, root.byFormat[modelData.name] || 0)
                    onActivated: index => root.setFormat(modelData.name, choices[index].number)
                    displayText: currentText
                    opacity: currentIndex > 0 ? 1.0 : 0.7
                }
            }

            Label {
                Layout.row: root.formats.length
                Layout.column: 0
                Layout.preferredWidth: 120
                text: "Other files"
            }
            ComboBox {
                readonly property var choices: [{ text: root.noneText, number: 0 }].concat(root.allChoices)
                Layout.row: root.formats.length
                Layout.column: 1
                Layout.fillWidth: true
                model: choices
                textRole: "text"
                valueRole: "number"
                currentIndex: root.indexOf(choices, root.otherNumber)
                onActivated: index => root.otherNumber = choices[index].number
                displayText: currentText
                opacity: currentIndex > 0 ? 1.0 : 0.7
            }
        }
    }
}
