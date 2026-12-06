import QtQuick
import QtQuick.Controls

Rectangle {
    property alias text: label.text
    implicitWidth: label.implicitWidth + 12
    implicitHeight: label.implicitHeight + 4
    radius: 3
    Label {
        id: label
        anchors.centerIn: parent
        color: "white"
        font.pixelSize: 11
        font.bold: true
    }
}
