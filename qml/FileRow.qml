import QtQuick
import Opela.Style

// Une ligne de la liste : icône, nom, taille et date.
Rectangle {
    id: root
    required property int index
    required property string name
    required property string filePath
    required property bool isDir
    required property string size
    required property string modified
    property bool selected: false
    property bool current: false

    signal clicked(int modifiers)
    signal opened()

    height: 36
    radius: Theme.radius - 6
    color: selected ? Theme.surfaceSelected : mouse.containsMouse ? Theme.surfaceHover : "transparent"
    border.width: current ? 1 : 0
    border.color: Theme.border

    Rectangle {
        id: icon
        anchors { left: parent.left; leftMargin: 8; verticalCenter: parent.verticalCenter }
        width: 22
        height: root.isDir ? 18 : 22
        radius: 4
        color: root.isDir ? Theme.accent : Theme.textMuted
    }

    Text {
        anchors {
            left: icon.right
            right: sizeText.left
            leftMargin: Theme.spacing
            rightMargin: Theme.spacing
            verticalCenter: parent.verticalCenter
        }
        text: root.name
        textFormat: Text.PlainText
        color: Theme.text
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontSizeBody
        elide: Text.ElideMiddle
    }

    Text {
        id: sizeText
        anchors { right: dateText.left; rightMargin: Theme.spacing; verticalCenter: parent.verticalCenter }
        width: 80
        horizontalAlignment: Text.AlignRight
        text: root.size
        color: Theme.textMuted
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontSizeSmall
    }

    Text {
        id: dateText
        anchors { right: parent.right; rightMargin: 8; verticalCenter: parent.verticalCenter }
        width: root.width > 480 ? 110 : 0
        visible: width > 0
        horizontalAlignment: Text.AlignRight
        text: root.modified
        color: Theme.textMuted
        font.family: Theme.fontFamily
        font.pixelSize: Theme.fontSizeSmall
        elide: Text.ElideRight
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: event => root.clicked(event.modifiers)
        onDoubleClicked: root.opened()
    }
}
