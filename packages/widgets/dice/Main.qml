import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Dice, or a coin. A click throws them; the numbers run for a moment and stop one after another.
Item {
    id: root
    readonly property int cols: 10
    readonly property int rows: 7
    readonly property int minCols: 5
    readonly property int minRows: 5
    readonly property bool front: true
    readonly property bool freeResize: true
    property var cfg: ({})
    readonly property int sides: Number(cfg.sides || 6)
    readonly property int amount: cfg.amount ?? 2
    readonly property bool coin: sides === 2
    property var faces: []
    property int left_: 0                    // steps of the throw still to go
    readonly property int sum: faces.reduce((a, b) => a + b, 0)
    onSidesChanged: settle()
    onAmountChanged: settle()
    Component.onCompleted: settle()
    function one() { return 1 + Math.floor(Math.random() * sides) }
    function settle() { left_ = 0; faces = Array.from({ length: amount }, () => one()) }
    function roll() { if (Anim.on) left_ = 8 + amount; else settle() }
    Timer {
        interval: 60; repeat: true; running: root.left_ > 0
        onTriggered: { root.left_--; root.faces = root.faces.map((f, i) => root.left_ >= root.amount - 1 - i ? root.one() : f) }
    }
    // the pips of a six-sided die, places of a 3 × 3 grid
    readonly property var pips: [[], [4], [2, 6], [2, 4, 6], [0, 2, 6, 8], [0, 2, 4, 6, 8], [0, 2, 3, 5, 6, 8]]

    WidgetCard {
        id: card
        anchors.fill: parent
        title: root.coin ? I18n.tr("Coin") : I18n.tr("Dice")
        note: root.coin || root.amount < 2 ? "" : root.sum
    }
    Grid {
        id: table
        anchors.centerIn: room
        readonly property int across: { let best = 1, size = 0; for (let n = 1; n <= root.amount; n++) { const s = Math.min((room.width + 10) / n, (room.height + 10) / Math.ceil(root.amount / n)); if (s > size) { size = s; best = n } } return best }
        readonly property real cell: Math.floor(Math.min((room.width + 10) / across, (room.height + 10) / Math.ceil(root.amount / across)) - 10)
        columns: across; spacing: 10
        Repeater {
            model: root.amount
            Cut {
                id: die
                required property int index
                readonly property int face: root.faces[index] || 1
                width: table.cell; height: table.cell; size: Theme.rTile
                fill: Style.tile.fill; line: Style.tile.line
                Repeater {
                    model: root.sides === 6 ? 9 : 0
                    Rectangle {
                        required property int index
                        visible: root.pips[die.face <= 6 ? die.face : 0].includes(index)
                        width: die.width * 0.17; height: width; radius: width / 2; color: Theme.inkBright; antialiasing: true
                        x: die.width * (0.25 + 0.25 * (index % 3)) - width / 2; y: die.height * (0.25 + 0.25 * Math.floor(index / 3)) - height / 2
                    }
                }
                Text {
                    visible: root.sides !== 6
                    anchors { fill: parent; margins: 8 }
                    horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter
                    fontSizeMode: Text.Fit; minimumPixelSize: 8; font.pixelSize: root.coin ? die.height * 0.24 : die.height * 0.5
                    text: root.coin ? (die.face === 1 ? I18n.tr("Heads") : I18n.tr("Tails")) : die.face
                    color: Theme.inkBright; font.family: Theme.fontUi; font.weight: Font.Bold
                }
            }
        }
    }
    Item { id: room; anchors { fill: parent; margins: card.pad; topMargin: card.bodyY } }
    MouseArea { anchors.fill: room; cursorShape: Qt.PointingHandCursor; onClicked: root.roll() }
}
