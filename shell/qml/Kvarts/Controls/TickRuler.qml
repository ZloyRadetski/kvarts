import QtQuick
import Kvarts 1.0

// A level with a mark: how loud, how bright, how far a track or a list has gone. The one drawing of it: a slider, the OSD
// and a scroll mark all look as `[part.slider]` of the style says. A tick is a value that can be chosen: a ruler of them
// is drawn only where the style has ticks, `steps` is given and they fit; else the track is solid.
//     TickRuler { width: 300; value: Audio.volume }
//     TickRuler { vertical: true; from: list.visibleArea.yPosition; value: from + list.visibleArea.heightRatio; marked: false }
// The ticks (TickScale) are painted once; a new value only moves the mark and the edge of the lit part, so it may be
// animated or dragged for nothing.
Item {
    id: root
    property real value: 0
    property real from: 0                    // where the lit part begins
    property bool vertical: false
    property bool up: false                  // a vertical one that is filled from below
    property bool marked: true
    property bool lively: false              // under the pointer: a larger mark
    property bool held: false                // being dragged: a mark of glass, where the style has one
    property int steps: 0                    // from one end to the other, where values come only in steps; 0 = any value
    property real gap: Style.slider.gap      // the closest two ticks may stand
    property int major: 0                    // every n-th tick is longer; 0 = all alike
    readonly property bool ticked: Style.slider.ticks && steps > 0 && line.room / steps >= gap
    // the solid track of a style with ticks is thinner than they are long
    readonly property real thick: Style.slider.ticks ? Math.max(2, Math.round(tick / 2)) : tick
    property real tick: Style.slider.track   // their length, or the thickness of a solid track
    property color color: Style.slider.fill      // the lit part,
    property color track: Style.slider.off.line  // the rest; of one that can be moved it is `Style.slider.line`
    property color markColor: Style.slider.thumb_color
    readonly property string thumb: marked ? Style.slider.thumb : "none"
    readonly property bool long: thumb === "bar" || thumb === "pill"
    // a thicker track than usual has a taller mark
    readonly property real thumbSize: Math.max((lively ? Style.slider.hover : Style.slider).thumb_size, Style.slider.ticks || tick <= Style.slider.track ? 0 : tick + (thumb === "bar" ? 12 : 0))
    readonly property real reached: line.end        // how far the lit part goes, along the track
    // the room it needs along the track; the larger one of the two states, so that it does not push the ends about
    readonly property real markWidth: thumb === "none" && !Style.slider.ticks ? 0 : thumb === "none" ? 3 : long ? Style.slider.thumb_width : Math.min(line.height, Math.max(Style.slider.thumb_size, Style.slider.hover.thumb_size))
    implicitWidth: vertical ? 16 : 120
    implicitHeight: vertical ? 120 : 16

    Item {
        id: line
        // drawn lying down; a vertical one is turned as a whole
        width: root.vertical ? root.height : root.width
        height: root.vertical ? root.width : root.height
        transform: [Rotation { angle: !root.vertical ? 0 : root.up ? -90 : 90 }, Translate { x: root.vertical && !root.up ? root.width : 0; y: root.vertical && root.up ? root.height : 0 }]
        readonly property real room: width - root.markWidth
        function at(v) { return room * Math.max(0, Math.min(1, v || 0)) }
        // where the lit part begins and ends
        readonly property real begin: root.from > 0 ? at(root.from) : 0
        readonly property real end: at(root.value) + root.markWidth / 2 + (root.ticked ? 0.5 : 0)

        Loader {
            id: way
            anchors.fill: parent
            sourceComponent: root.ticked ? ticks : solid
        }
        Component {
            id: ticks
            Item {
                TickScale {
                    id: rest
                    x: Math.floor((root.markWidth - 1) / 2); y: Math.floor((parent.height - root.tick) / 2); width: line.room + 1; height: root.tick
                    thickness: 1; steps: root.steps; major: root.major; track: root.track
                }
                Item {
                    x: line.begin; width: Math.max(0, line.end - x); height: parent.height; clip: true
                    TickScale {
                        x: rest.x - parent.x; y: rest.y; width: rest.width; height: rest.height
                        thickness: 1; steps: root.steps; major: root.major; value: 1; color: root.color
                    }
                }
            }
        }
        Component {
            id: solid
            Track {
                // half of the mark and the gap beside it
                readonly property real away: root.thumb !== "none" && Style.slider.split > 0 ? mark.width / 2 + Style.slider.split : 0
                readonly property real middle: line.at(root.value) + root.markWidth / 2
                tall: root.thick; begin: line.begin; color: root.color; track: root.track; round: Style.slider.round; inner: Math.min(2, tall / 2)
                end: away ? middle - away : line.end; next: away ? middle + away : 0
            }
        }
        Knob {
            id: mark
            visible: root.thumb !== "none"
            property real tall: Math.min(line.height, root.thumbSize)
            Behavior on tall { NumberAnimation { duration: Anim.fast } }
            width: root.long ? Style.slider.thumb_width : tall; height: tall
            x: Math.round(line.at(root.value) + (root.markWidth - width) / 2)
            y: Math.round((line.height - tall) / 2)
            radius: root.thumb === "round" || root.thumb === "pill" || root.thumb === "bar" && Style.slider.round ? Math.min(width, height) / 2 : 0
            color: root.markColor
            lens: Style.slider.lens && root.thumb !== "bar"; held: root.held; over: way
        }
    }
}
