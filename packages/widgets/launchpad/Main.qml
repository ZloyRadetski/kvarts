import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Applications side by side. Until some are chosen in the settings it shows the ones pinned to the taskbar.
Item {
    id: root
    readonly property int cols: 12
    readonly property int rows: 7
    readonly property int minCols: 4
    readonly property int minRows: 3
    readonly property bool front: true
    readonly property bool freeResize: true
    property var cfg: ({})
    readonly property var apps: cfg.apps && cfg.apps.length ? cfg.apps : Apps.pinned
    property string pointed: ""
    readonly property bool named: height >= 5 * 24

    WidgetCard {
        id: card
        anchors.fill: parent
        title: root.named ? (root.pointed || I18n.tr("Applications")) : ""
    }
    Grid {
        id: grid
        anchors { fill: parent; margins: 12; topMargin: root.named ? card.bodyY : 12 }
        // as many in a row as makes the tiles largest
        columns: {
            const n = Math.max(1, root.apps.length)
            let best = 1, size = 0
            for (let k = 1; k <= n; k++) {
                const s = Math.min(width / k, height / Math.ceil(n / k))
                if (s > size) { size = s; best = k }
            }
            return best
        }
        readonly property real tileW: width / columns
        readonly property real tileH: height / Math.max(1, Math.ceil(root.apps.length / columns))
        Repeater {
            model: root.apps
            Item {
                id: tile
                required property string modelData
                readonly property var entry: Apps.entry(modelData)
                width: grid.tileW; height: grid.tileH
                Cut {
                    id: plate
                    anchors.centerIn: parent
                    width: Math.min(parent.width, parent.height) - 4; height: width; size: Theme.rTile
                    fill: hit.pressed ? Style.quiet.press.fill : hit.containsMouse ? Style.quiet.hover.fill : Style.quiet.fill
                    Glide { on: hit.containsMouse }
                    line: hit.containsMouse ? Theme.line : "transparent"
                    Behavior on fill { ColorAnimation { duration: Anim.ms(90) } }
                    AppIcon { anchors.centerIn: parent; app: tile.modelData; size: Math.max(12, Math.min(64, plate.width * 0.7)) }
                    Press { down: hit.pressed }
                }
                MouseArea {
                    id: hit
                    anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                    onClicked: Apps.launch(tile.modelData)
                    onContainsMouseChanged: {
                        const name = tile.entry ? tile.entry.name : tile.modelData
                        if (containsMouse) root.pointed = name; else if (root.pointed === name) root.pointed = ""
                    }
                }
            }
        }
    }
}
