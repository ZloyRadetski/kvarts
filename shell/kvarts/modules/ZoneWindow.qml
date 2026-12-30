import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The window of time zones: each with its offset from UTC, with a search by city or region.
// A click tries the zone at the asker, a double click or OK keeps it.
PickWindow {
    id: win
    title: "kvarts-zonepicker"
    heading: I18n.tr("Time zone")
    readonly property var shown: query ? TimeZones.all.filter(z => z.id.toLowerCase().replace(/_/g, " ").includes(query)) : TimeZones.all
    readonly property var ids: shown.map(z => z.id)
    found: ids
    onMoved: by => step(ids, list, by)
    Component.onCompleted: TimeZones.load()
    Timer { interval: 4000; running: true; onTriggered: win.failed = TimeZones.all.length === 0 }
    // the zones arrive after the window: go to the chosen one once there is a list
    property bool placed: false
    function place() {
        if (placed || ids.length === 0) return
        placed = true
        list.forceLayout()
        list.positionViewAtIndex(Math.max(0, ids.indexOf(current)), ListView.Center)
    }
    onIdsChanged: { if (ids.length > 0) failed = false; Qt.callLater(place) }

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
            Text {
                x: 10; width: parent.width - away.width - 28; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight
                text: entry.modelData.id.replace(/_/g, " "); font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                color: entry.on ? Theme.inkBright : Theme.ink
            }
            Text {
                id: away
                anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                text: TimeZones.label(entry.modelData.offset); font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                color: entry.on ? Theme.ink : Theme.dim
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
