import QtQuick
import Kvarts 1.0

// One of several things to choose from by its looks: a sample, a name, a note. What is put inside is the sample.
//     Tile { title: "Graphite"; note: "Dark"; chosen: true; onClicked: …; Image { anchors.fill: parent; source: … } }
Surface {
    id: root
    property string title: ""
    property string note: ""
    property bool chosen: false
    readonly property bool hovered: ma.containsMouse
    default property alias sample: box.data
    signal clicked()
    implicitWidth: 184; implicitHeight: 148
    readonly property var look: chosen ? Style.tile.on : ma.containsMouse ? Style.tile.hover : Style.tile
    radius: Theme.radius * Style.tile.radius
    color: ma.pressed ? Style.tile.press.fill : look.fill
    border.color: look.line
    border.width: chosen ? look.line_width : Theme.border * look.line_width
    opacity: enabled ? 1 : Style.button.off.opacity
    activeFocusOnTab: true
    Keys.onSpacePressed: root.clicked()
    Keys.onReturnPressed: root.clicked()
    Behavior on color { ColorAnimation { duration: Anim.fast } }
    skin: ma.pressed ? Style.tile.press : look
    ring: chosen

    Item {
        id: box
        anchors { fill: parent; margins: Theme.s2; bottomMargin: words.height + 2 * Theme.s2 + 2 }
        clip: true
    }
    // the corners of the sample are covered with the tile's own colour: a clip is always a rectangle
    Cut { anchors.fill: box; hole: true; size: Theme.rTag; fill: root.color; line: Theme.line }
    Column {
        id: words
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 12; rightMargin: 12; bottomMargin: Theme.s2 + 2 }
        spacing: 2
        Item {
            width: parent.width; height: name.implicitHeight
            Text { id: name; width: parent.width - (root.chosen ? 20 : 0); elide: Text.ElideRight; text: root.title; textFormat: Text.PlainText
                   color: root.look.text; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.Medium }
            Icon { visible: root.chosen; name: "object-select"; size: 14; color: root.look.text
                   anchors { right: parent.right; verticalCenter: name.verticalCenter } }
        }
        Text { visible: text !== ""; width: parent.width; elide: Text.ElideRight; text: root.note; textFormat: Text.PlainText
               color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
    }
    Corners { shown: root.activeFocus }
    Press { down: ma.pressed; amount: 0.98 }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: root.clicked() }
}
