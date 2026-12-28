import QtQuick

// The picture a rice gave for the plate of a part (`picture` and `slice` of its style, already in the colours of the
// state): the corners keep their shape, the rest stretches. While `drawn` the control leaves its own plate out, so a
// picture that is missing or broken gives the standard one.
Loader {
    id: skin
    property var look: null     // the look of the part in its state
    readonly property string file: look && look.picture ? look.picture : ""
    readonly property bool drawn: status === Loader.Ready && item.status === Image.Ready
    anchors.fill: parent
    active: file !== ""
    sourceComponent: BorderImage {
        readonly property var slice: skin.look.slice || 0
        function side(i) { return typeof slice === "number" ? slice : slice[i] }
        source: skin.file ? "file://" + encodeURI(skin.file) : ""
        border { left: side(0); top: side(1); right: side(2); bottom: side(3) }
    }
}
