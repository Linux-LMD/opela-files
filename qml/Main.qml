import QtQuick
import Opela.Files
import Opela.Style
import Opela.Ui

AppWindow {
    id: window
    title: "Fichiers"

    readonly property var places: [
        { key: "home", label: "Dossier personnel" },
        { key: "documents", label: "Documents" },
        { key: "downloads", label: "Téléchargements" },
        { key: "trash", label: "Corbeille" }
    ]
    // Chemins sélectionnés ; réaffecté à chaque changement pour notifier les liaisons.
    property var selection: []
    property int anchorRow: -1

    function select(row, filePath, modifiers) {
        if (modifiers & Qt.ControlModifier) {
            selection = selection.includes(filePath) ? selection.filter(p => p !== filePath)
                                                     : selection.concat(filePath)
        } else {
            selection = [filePath]
        }
        list.currentIndex = row
        list.forceActiveFocus()
    }
    function openPlace(index) {
        directory.openPlace(places[index].key)
        list.forceActiveFocus()
    }
    function askNewFolder() {
        prompt.target = ""
        prompt.open("Nouveau dossier", "Nouveau dossier")
    }
    function askRename() {
        if (selection.length !== 1)
            return
        prompt.target = selection[0]
        prompt.open("Renommer", selection[0].slice(selection[0].lastIndexOf("/") + 1))
    }
    function trashSelection() {
        if (selection.length > 0 && !directory.inTrash && directory.moveToTrash(selection))
            selection = []
    }

    // Argument facultatif : un emplacement (« documents », « trash »...) ou un chemin.
    Component.onCompleted: {
        const argument = Qt.application.arguments[1] ?? "home"
        directory.openPlace(argument)
        if (directory.path === "")
            directory.openPlace("home")
        sidebar.currentIndex = places.findIndex(p => p.key === argument)
        if (sidebar.currentIndex < 0 && Qt.application.arguments.length < 2)
            sidebar.currentIndex = 0
        list.forceActiveFocus()
    }

    DirectoryModel {
        id: directory
        onPathChanged: {
            window.selection = []
            list.currentIndex = -1
        }
    }

    Sidebar {
        id: sidebar
        anchors { top: parent.top; bottom: parent.bottom; left: parent.left }
        width: 200
        model: window.places.map(p => p.label)
        onActivated: index => window.openPlace(index)
    }

    Column {
        id: header
        anchors { top: parent.top; left: sidebar.right; right: parent.right; margins: Theme.spacing }
        spacing: 8

        Text {
            width: parent.width
            text: directory.path
            textFormat: Text.PlainText
            color: Theme.text
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontSizeBody
            font.bold: true
            elide: Text.ElideLeft
        }

        Flow {
            width: parent.width
            spacing: 8
            TextButton { text: "↑ Parent"; enabled: directory.canGoUp; onClicked: directory.goUp() }
            TextButton { text: "Nouveau dossier"; enabled: !directory.inTrash; onClicked: window.askNewFolder() }
            TextButton { text: "Renommer"; enabled: window.selection.length === 1; onClicked: window.askRename() }
            TextButton {
                text: "Mettre à la corbeille"
                enabled: window.selection.length > 0 && !directory.inTrash
                onClicked: window.trashSelection()
            }
            TextButton {
                text: "Fichiers cachés"
                highlighted: directory.showHidden
                onClicked: directory.showHidden = !directory.showHidden
            }
        }

        Text {
            width: parent.width
            visible: text !== ""
            text: directory.error
            textFormat: Text.PlainText
            color: "#e0707a"
            font.family: Theme.fontFamily
            font.pixelSize: Theme.fontSizeSmall
            wrapMode: Text.Wrap
        }
    }

    ListView {
        id: list
        anchors {
            top: header.bottom
            bottom: parent.bottom
            left: sidebar.right
            right: parent.right
            margins: Theme.spacing
        }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: directory
        currentIndex: -1
        delegate: FileRow {
            width: ListView.view ? ListView.view.width : 0
            selected: window.selection.includes(filePath)
            current: ListView.isCurrentItem && list.activeFocus
            onClicked: modifiers => window.select(index, filePath, modifiers)
            onOpened: directory.open(filePath)
        }

        // Flèches : déplacer ; Entrée : ouvrir ; Retour arrière : parent ;
        // F2 : renommer ; Suppr : corbeille.
        Keys.onPressed: event => {
            const row = event.key === Qt.Key_Down ? Math.min(currentIndex + 1, count - 1)
                      : event.key === Qt.Key_Up ? Math.max(currentIndex - 1, 0) : -1
            if (row >= 0 && count > 0) {
                currentIndex = row
                window.selection = [currentItem.filePath]
            } else if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && currentItem) {
                directory.open(currentItem.filePath)
            } else if (event.key === Qt.Key_Backspace) {
                directory.goUp()
            } else if (event.key === Qt.Key_F2) {
                window.askRename()
            } else if (event.key === Qt.Key_Delete) {
                window.trashSelection()
            } else {
                return
            }
            event.accepted = true
        }
    }

    EmptyState {
        anchors.centerIn: list
        width: list.width
        visible: directory.count === 0
        title: directory.inTrash ? "Corbeille vide" : "Dossier vide"
    }

    NamePrompt {
        id: prompt
        property string target   // chemin à renommer ; vide pour un nouveau dossier
        anchors.fill: parent
        onAccepted: name => {
            if (target === "")
                directory.createFolder(name)
            else if (directory.rename(target, name))
                window.selection = []
        }
        onClosed: list.forceActiveFocus()
    }
}
