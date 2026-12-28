import QtQuick
import Kvarts 1.0

// One of a few, side by side in equal parts; a bright frame glides to the chosen one. It can be taken and pulled to
// another part.
//     Segmented { options: [{ id: "balanced", text: "Balanced", icon: "…" }, …]; current: Power.profile
//                 onPicked: id => Power.setProfile(id) }
// A part with a glyph only says in `tip` (and `shortcut`) what it is. Keys: Tab to the switch, Left and Right along it.
// `name`: what the group is about, for those who hear the screen.
Surface {
    id: root
    property var options: []
    property string current: ""
    property string name: ""
    signal picked(string id)
    width: parent ? parent.width : 0
    implicitHeight: options.some(o => o.icon && o.text) ? 52 : Theme.ctlH + 6
    radius: Theme.radius * Style.tabs.radius
    color: Style.tabs.fill
    border.color: Style.tabs.line
    activeFocusOnTab: true
    Accessible.role: Accessible.Grouping
    Accessible.name: name
    function go(by) { const o = options[Math.max(0, Math.min(options.length - 1, at + by))]; if (o && o.id !== current) picked(o.id) }
    Keys.onLeftPressed: go(-1)
    Keys.onRightPressed: go(1)
    Corners { shown: root.activeFocus }
    // what was pulled to stays for a moment: the system may answer a little later
    property string asked: ""
    onCurrentChanged: asked = ""
    Timer { interval: 700; running: root.asked !== ""; onTriggered: root.asked = "" }
    readonly property int at: options.findIndex(o => o.id === (asked || current))
    readonly property real cell: row.width / Math.max(1, options.length)
    // the part the plate lies over, which is the chosen one unless it is being carried
    readonly property int over: plate.taken && at >= 0 ? Math.max(0, Math.min(options.length - 1, Math.round(at + plate.pull / cell))) : at
    readonly property var chosen: over >= 0 ? options[over] : null
    // the plate is not dense: the words are seen through it (`lens` of the style)
    readonly property bool lens: Style.tabs.lens
    property int pointed: -1
    property bool held: false

    // what is written on a part; the plate has a copy of its own
    component Words: Column {
        property var option: null
        property color ink: Theme.dim
        property bool strong: false
        property real room: 0
        anchors.centerIn: parent; spacing: 3
        Icon { visible: !!(parent.option && parent.option.icon); anchors.horizontalCenter: parent.horizontalCenter
               name: parent.option && parent.option.icon || ""; size: 16; color: parent.ink }
        Text {
            visible: text !== ""
            anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(implicitWidth, parent.room - 8); elide: Text.ElideRight
            text: parent.option && parent.option.text || ""; color: parent.ink
            font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.weight: parent.strong ? Font.DemiBold : Font.Normal
        }
    }
    Row {
        id: row
        anchors.fill: parent; anchors.margins: 3
        Repeater {
            id: parts
            model: root.options
            Item {
                id: part
                required property var modelData
                required property int index
                // nothing answers the pointer while the plate is carried over it
                readonly property bool pointedAt: ma.containsMouse && !plate.taken
                readonly property var look: ma.pressed && !ma.dragging ? Style.tabs.press : pointedAt ? Style.tabs.hover : Style.tabs
                width: root.cell; height: row.height
                Accessible.role: Accessible.RadioButton
                Accessible.name: modelData.text || modelData.tip || ""
                Accessible.checked: index === root.at
                Accessible.onPressAction: root.picked(modelData.id)
                Tip { id: hint; item: part; text: part.modelData.tip || ""; shortcut: part.modelData.shortcut || ""; hovered: part.pointedAt }
                Cut { anchors.fill: parent; size: plate.radius; fill: part.look.plate
                            Behavior on fill { ColorAnimation { duration: Anim.fast } } }
                Words { visible: !root.lens; option: part.modelData; room: part.width; ink: part.pointedAt ? Style.tabs.hover.text : Style.tabs.text
                        Behavior on ink { ColorAnimation { duration: Anim.fast } } }
                Press { down: ma.pressed && !ma.dragging; amount: 0.95 }
                ThumbDrag {
                    id: ma; anchors.fill: parent; along: root; hoverEnabled: true
                    onPressed: hint.dismiss()
                    onTapped: root.picked(part.modelData.id)
                    onPressedChanged: root.held = pressed && part.index === root.at
                    onContainsMouseChanged: if (containsMouse) root.pointed = part.index; else if (root.pointed === part.index) root.pointed = -1
                    // taken on the chosen part the plate keeps its place in the hand, else it comes under the pointer
                    onPulled: {
                        if (root.at < 0) return
                        const way = part.index === root.at ? to - from : to - (row.x + (root.at + 0.5) * root.cell)
                        plate.taken = true
                        plate.pull = Math.max(-root.at * root.cell, Math.min((root.options.length - 1 - root.at) * root.cell, way))
                        root.held = true
                    }
                    onDropped: {
                        const o = root.chosen
                        if (!o || root.over === root.at) return
                        root.asked = o.id
                        root.picked(o.id)
                    }
                    onSettled: { plate.taken = false; plate.pull = 0; root.held = false }
                }
            }
        }
    }
    // All the words once more, for a plate that they are seen through: quiet beside it, bright under it.
    component Line: Row {
        property bool bright: false
        x: row.x - parent.x; y: row.y - parent.y; width: row.width; height: row.height
        Repeater {
            model: root.options
            Item {
                id: place
                required property var modelData
                required property int index
                width: row.width / Math.max(1, root.options.length); height: row.height
                Words { option: place.modelData; room: place.width; strong: parent.parent.bright
                        ink: parent.parent.bright ? Style.tabs.on.text : root.pointed === place.index && !plate.taken ? Style.tabs.hover.text : Style.tabs.text
                        Behavior on ink { ColorAnimation { duration: Anim.fast } } }
            }
        }
    }
    Loader {
        anchors.fill: parent
        active: root.lens
        sourceComponent: Item {
            Item { width: plate.visible ? plate.x : 0; height: parent.height; clip: true; Line { } }
            Item { x: plate.visible ? plate.x + plate.width : 0; width: parent.width - x; height: parent.height; clip: true; Line { } }
        }
    }
    // Above the parts, not under them: it covers the words it passes and shows the chosen ones, so nothing has to change
    // colour while it moves. `count` makes it look again once the parts exist: itemAt() itself does not notify.
    SlidePlate {
        id: plate
        host: root; item: root.at >= 0 && parts.count > root.at ? parts.itemAt(root.at) : null; snap: !root.visible; drop: root.lens
        radius: Theme.radius * Style.tabs.plate_radius; color: Style.tabs.on.plate; border.width: Style.tabs.on.plate_width; border.color: Style.tabs.on.plate_line
        Loader {
            anchors.fill: parent
            active: root.lens
            sourceComponent: Item {
                id: glass
                property real melt: plate.moving || root.held ? 1 : 0
                Behavior on melt { NumberAnimation { duration: Anim.ms(130); easing.type: Easing.OutQuad } }
                Item { id: under; anchors.fill: parent; clip: true; visible: !drop.active || drop.item.flat; Line { x: row.x - plate.x; y: row.y - plate.y; bright: true } }
                Loader {
                    id: drop
                    readonly property real swell: 2 * glass.melt
                    x: -swell; y: -swell; width: parent.width + 2 * swell; height: parent.height + 2 * swell
                    active: glass.melt > 0
                    sourceComponent: Lens { over: words; follow: plate.x; radius: plate.radius + drop.swell; force: glass.melt; edge: 10 }
                }
                // what the drop looks at
                Item { id: words; visible: false; x: -plate.x; y: -plate.y; width: root.width; height: root.height; Line { x: row.x; y: row.y; bright: true } }
            }
        }
        Words { visible: !root.lens; option: root.chosen; room: plate.width; ink: Style.tabs.on.text; strong: true }
    }
}
