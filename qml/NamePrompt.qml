import QtQuick
import Opela.Style
import Opela.Ui

// Boîte de saisie d'un nom, par-dessus la fenêtre. Entrée valide, Échap annule.
Rectangle {
    id: root
    property string title
    signal accepted(string name)
    signal closed()

    function open(heading, initial) {
        title = heading
        input.text = initial
        visible = true
        input.forceActiveFocus()
        input.selectAll()
    }
    function close() {
        visible = false
        closed()
    }
    function submit() {
        accepted(input.text)
        close()
    }

    visible: false
    color: "#99000000"

    MouseArea {
        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.close()
    }

    Rectangle {
        anchors.centerIn: parent
        width: Math.min(parent.width - 48, 360)
        height: column.height + Theme.spacing * 4
        radius: Theme.radius
        color: Theme.sidebar
        border.color: Theme.border

        MouseArea { anchors.fill: parent }

        Column {
            id: column
            anchors.centerIn: parent
            width: parent.width - Theme.spacing * 4
            spacing: Theme.spacing

            Text {
                text: root.title
                color: Theme.text
                font.family: Theme.fontFamily
                font.pixelSize: Theme.fontSizeBody
                font.bold: true
            }

            Rectangle {
                width: parent.width
                height: 36
                radius: Theme.radius - 6
                color: Theme.background
                border.color: Theme.accent

                TextInput {
                    id: input
                    anchors { fill: parent; leftMargin: 8; rightMargin: 8 }
                    clip: true
                    color: Theme.text
                    selectionColor: Theme.accent
                    font.family: Theme.fontFamily
                    font.pixelSize: Theme.fontSizeBody
                    verticalAlignment: TextInput.AlignVCenter
                    onAccepted: root.submit()
                    Keys.onEscapePressed: root.close()
                }
            }

            Row {
                anchors.right: parent.right
                spacing: 8
                TextButton { text: "Annuler"; onClicked: root.close() }
                TextButton { text: "Valider"; highlighted: true; onClicked: root.submit() }
            }
        }
    }
}
