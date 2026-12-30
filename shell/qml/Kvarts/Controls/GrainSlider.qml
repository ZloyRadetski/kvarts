import QtQuick
import Kvarts 1.0

// A LevelSlider drawn in grain: the picture itself is what is dragged. `cell`, `grain` and `of` as in Grain.
//     GrainSlider { width: 300; height: 120; name: "Volume"; value: Audio.volume; grain: 10
//                   cell: (x, y, w, h) => y > h * (1 - x / w) ? [5, 1.5, x / w] : null
//                   onMoved: v => Audio.setVolume(v) }
LevelSlider {
    id: root
    property int grain: 8
    property var cell: null
    property var of: null
    property color color: Theme.inkBright
    property color endColor: color
    property color offColor: Theme.plate
    property bool arrives: true
    face: Component {
        Grain { grain: root.grain; cell: root.cell; of: root.of; level: root.shown; arrives: root.arrives
                color: root.dim ? Theme.faint : root.color; endColor: root.dim ? Theme.faint : root.endColor; offColor: root.offColor }
    }
}
