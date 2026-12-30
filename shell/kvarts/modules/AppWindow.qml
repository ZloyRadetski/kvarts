import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The window of installed applications, with a search. A click tries one, a double click or OK keeps it.
PickWindow {
    id: win
    title: "kvarts-apppicker"
    heading: I18n.tr("Application")
    readonly property var shown: query ? Apps.visible.filter(e => (e.name + " " + e.id + " " + e.genericName).toLowerCase().includes(query)) : Apps.visible
    readonly property var ids: shown.map(e => e.id)
    found: ids
    onMoved: by => step(ids, list, by)
    // the applications may arrive after the window: go to the chosen one once there is a list
    property bool placed: false
    function place() {
        if (placed || ids.length === 0) return
        placed = true
        list.forceLayout()
        list.positionViewAtIndex(Math.max(0, ids.indexOf(current)), ListView.Center)
    }
    onIdsChanged: Qt.callLater(place)

    content: ListView {
        id: list
        anchors.fill: parent
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: win.shown
        Component.onCompleted: Qt.callLater(win.place)
        delegate: Cut {
            id: entry
            required property var modelData
            readonly property bool on: modelData.id === win.current
            width: list.width; height: Theme.itemH
            size: Theme.radius * Style.row.radius
            fill: (on ? Style.row.on : hit.containsMouse ? Style.row.hover : Style.row).fill
            Glide { on: hit.containsMouse }
            lineWidth: Style.tile.on.line_width; line: on ? Style.tile.on.line : "transparent"
            AppIcon { id: pic; x: 8; anchors.verticalCenter: parent.verticalCenter; size: 20; icon: entry.modelData.icon; app: entry.modelData.id }
            Text {
                anchors { left: pic.right; leftMargin: 10; right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                elide: Text.ElideRight
                text: entry.modelData.name; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                color: entry.on ? Theme.inkBright : Theme.ink
            }
            MouseArea {
                id: hit
                anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: win.take(entry.modelData.id)
                onDoubleClicked: { win.take(entry.modelData.id); win.finish("accept") }
            }
        }
    }
}
