import QtQuick
import Kvarts 1.0

// A sparse grid of small crosses for the empty background of a large window: one small picture, repeated.
//     CrossGrid { anchors.fill: parent }       // under everything else; never under text or in a menu
Image {
    id: root
    property int cell: 80
    property int arm: 3                      // from the middle of a cross to its end
    property color color: Theme.line
    fillMode: Image.Tile
    horizontalAlignment: Image.AlignLeft; verticalAlignment: Image.AlignTop
    sourceSize: Qt.size(cell, cell)
    source: {
        const m = cell / 2
        return "data:image/svg+xml;utf8," + encodeURIComponent(
            `<svg xmlns="http://www.w3.org/2000/svg" width="${cell}" height="${cell}"><path d="M${m - arm} ${m}h${2 * arm + 1}v1h${-2 * arm - 1}zM${m} ${m - arm}h1v${2 * arm + 1}h-1z" fill="${color}"/></svg>`)
    }
}
