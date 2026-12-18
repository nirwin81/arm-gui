import QtCore
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ArmGui

// Pick any number of folders by ticking them in a tree of the computer's
// folders. Each ticked folder is searched together with everything in it.
Dialog {
    id: root
    title: "Choose music folders"
    parent: Overlay.overlay
    anchors.centerIn: parent
    modal: true
    width: Math.min(680, parent ? parent.width - 40 : 680)
    height: Math.min(640, parent ? parent.height - 40 : 640)
    standardButtons: Dialog.Ok | Dialog.Cancel

    // Emitted on OK with the ticked folders.
    signal chosen(var paths)

    required property var controller
    readonly property string homePath:
        controller.urlToPath(StandardPaths.writableLocation(StandardPaths.HomeLocation).toString())

    // Open with these folders ticked, showing the home folder and every
    // ticked one.
    function openWith(paths) {
        folders.checkedPaths = paths
        open()
        revealTimer.tries = 0
        revealTimer.start()
    }

    // Expand the tree down to `path`; `openIt` also expands the folder itself.
    function reveal(path, openIt) {
        const idx = folders.indexForPath(path)
        if (!idx.valid)
            return -1
        // Load the other folders next to each one on the way down.
        for (let p = openIt ? idx : idx.parent; p.valid; p = p.parent) {
            if (folders.canFetchMore(p))
                folders.fetchMore(p)
        }
        tree.expandToIndex(idx)
        tree.forceLayout()
        const row = tree.rowAtIndex(idx)
        if (openIt && row >= 0)
            tree.expand(row)
        return row
    }

    function revealAll() {
        reveal(homePath, true)
        let first = -1
        for (const p of folders.checkedPaths) {
            const row = reveal(p, false)
            if (row >= 0 && (first < 0 || row < first))
                first = row
        }
        if (first >= 0)
            tree.positionViewAtRow(first, TableView.AlignVCenter)
        else if (tree.rowAtIndex(folders.indexForPath(homePath)) >= 0)
            tree.positionViewAtRow(tree.rowAtIndex(folders.indexForPath(homePath)), TableView.AlignTop)
    }

    // The folder model fills in each folder's contents in the background,
    // so try again for a moment until the rows exist.
    Timer {
        id: revealTimer
        property int tries: 0
        interval: 80
        repeat: true
        onTriggered: {
            root.revealAll()
            if (++tries >= 6)
                stop()
        }
    }

    onAccepted: chosen(folders.checkedPaths)

    // Used by the screenshot self-test only.
    readonly property Item body: body

    ColumnLayout {
        id: body
        anchors.fill: parent
        spacing: 8

        Label {
            Layout.fillWidth: true
            wrapMode: Text.Wrap
            text: "Tick the folders to search. Everything inside a ticked folder is searched too; "
                  + "untick a folder inside it to leave that one out."
        }

        RowLayout {
            Layout.fillWidth: true
            Button {
                text: "Home folder"
                onClicked: {
                    const row = root.reveal(root.homePath, true)
                    if (row >= 0)
                        tree.positionViewAtRow(row, TableView.AlignTop)
                }
            }
            Item { Layout.fillWidth: true }
            Button {
                text: "Untick all"
                enabled: folders.checkedPaths.length > 0
                onClicked: folders.checkedPaths = []
            }
        }

        Frame {
            Layout.fillWidth: true
            Layout.fillHeight: true
            padding: 1

            TreeView {
                id: tree
                anchors.fill: parent
                clip: true
                boundsBehavior: Flickable.StopAtBounds
                columnWidthProvider: function (column) { return tree.width }
                model: FolderTreeModel { id: folders }
                ScrollBar.vertical: ScrollBar {}

                delegate: Item {
                    id: node
                    required property TreeView treeView
                    required property bool isTreeNode
                    required property bool expanded
                    required property bool hasChildren
                    required property int depth
                    required property int row
                    required property int column
                    required property string display
                    required property int checkState

                    implicitWidth: tree.width
                    implicitHeight: box.implicitHeight

                    Label {
                        id: arrow
                        x: 6 + node.depth * 20
                        width: 18
                        anchors.verticalCenter: parent.verticalCenter
                        horizontalAlignment: Text.AlignHCenter
                        text: node.hasChildren ? (node.expanded ? "▾" : "▸") : ""
                        opacity: 0.7
                        TapHandler {
                            onTapped: node.treeView.toggleExpanded(node.row)
                        }
                    }
                    CheckBox {
                        id: box
                        anchors.left: arrow.right
                        anchors.right: parent.right
                        anchors.verticalCenter: parent.verticalCenter
                        topPadding: 2
                        bottomPadding: 2
                        text: node.display
                        tristate: true
                        // The model decides the state; a click only asks it to change.
                        checkable: false
                        checkState: node.checkState
                        onClicked: folders.toggle(node.treeView.index(node.row, node.column))
                        contentItem: Label {
                            leftPadding: box.indicator.width + box.spacing
                            text: box.text
                            elide: Text.ElideRight
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }
            }
        }

        Label {
            Layout.fillWidth: true
            text: folders.checkedPaths.length === 0 ? "No folders ticked"
                : folders.checkedPaths.length === 1 ? "1 folder ticked:"
                : folders.checkedPaths.length + " folders ticked:"
            font.bold: folders.checkedPaths.length > 0
        }
        ListView {
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(contentHeight, 96)
            visible: count > 0
            clip: true
            model: folders.checkedPaths
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: Label {
                required property string modelData
                width: ListView.view.width
                text: modelData
                elide: Text.ElideMiddle
                opacity: 0.8
            }
        }
    }
}
