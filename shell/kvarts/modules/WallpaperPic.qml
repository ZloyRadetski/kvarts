import QtQuick
import QtQuick.Effects

// One of the two pictures of the wallpaper (Wallpaper.qml): the picture, and how it comes in or goes out
// while the change runs. `host` is the Wallpaper window (it owns the progress and the effect).
Item {
    id: pic
    required property var host
    property alias source: img.source
    property alias status: img.status
    readonly property alias picture: img       // the decoded picture, for what draws it anew (DepthShift)
    property bool incoming: false
    property bool outgoing: false
    // 0 → 1 while the picture comes in; 1 otherwise
    readonly property real p: incoming ? pic.host.prog : 1
    readonly property string fx: pic.host.playing
    anchors.fill: parent
    visible: source.toString() !== ""
    Item {
        id: strip                                  // wipe: the new picture is uncovered from the left edge
        width: pic.incoming && pic.fx === "wipe" ? pic.width * pic.p : pic.width
        height: pic.height
        clip: pic.incoming && pic.fx === "wipe"
        Item {
            id: box
            width: pic.width; height: pic.height
            x: pic.incoming && pic.fx === "slide" ? pic.width * (1 - pic.p) : 0
            layer.enabled: pic.incoming && pic.fx === "circle"
            layer.effect: MultiEffect { maskEnabled: true; maskSource: disc; maskThresholdMin: 0.5; maskSpreadAtMin: 0.2 }
            Image {
                id: img
                anchors.fill: parent
                fillMode: Image.PreserveAspectCrop
                asynchronous: true
                cache: false               // the decoded picture (14 MB at 2560x1440) is not kept in the pixmap cache after it is replaced
                // of the screen, not the window: the window has its size only once it is shown, and a new size decodes again
                sourceSize: Qt.size(pic.host.screen.width, pic.host.screen.height)
                onStatusChanged: { if (status === Image.Ready) pic.host.go(); else if (status === Image.Error) pic.host.failed(source.toString()) }
                opacity: pic.incoming && (pic.fx === "fade" || pic.fx === "zoom") ? pic.p : 1
                // zoom: the new picture settles from a little larger while the old one recedes
                scale: pic.incoming && pic.fx === "zoom" ? 1.12 - 0.12 * pic.p : (pic.outgoing && pic.fx === "zoom" ? 1 - 0.04 * pic.host.prog : 1)
            }
        }
    }
    // circle: a disc growing from the middle of the screen until it covers the corners
    Item {
        id: disc
        width: pic.width; height: pic.height
        layer.enabled: pic.incoming && pic.fx === "circle"; visible: false
        readonly property real r: Math.sqrt(width * width + height * height) / 2 * pic.p
        Rectangle { width: 2 * disc.r; height: width; radius: width / 2; x: disc.width / 2 - disc.r; y: disc.height / 2 - disc.r; color: "black" }   // data: a mask
    }
}
