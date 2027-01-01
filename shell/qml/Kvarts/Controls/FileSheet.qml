import QtQuick
import QtQuick.Shapes
import Kvarts 1.0

// A file that has no picture, as a sheet of paper with a folded corner: how it begins, and its extension.
//     FileSheet { width: 109; ext: "md"; lines: ["# Plan", "- boxes"] }
//     FileSheet { width: 109; ext: "flac"; kind: "audio" }      // rings of a record
//     FileSheet { width: 109; ext: "zip"; kind: "archive" }     // a zip
// The height follows the width.
Item {
    id: root
    property string ext: ""
    property string kind: ""               // "audio" | "archive"; everything else is a text
    property var lines: []
    implicitWidth: 109
    implicitHeight: Math.round(width * 1.3)
    readonly property real k: width / 120           // it is drawn on a field of 120 x 156

    Shape {
        anchors.fill: parent
        ShapePath {
            fillColor: Theme.button; strokeColor: Theme.plate; strokeWidth: 1
            PathSvg { path: `M${root.k} ${root.k}h${88 * root.k}l${30 * root.k} ${30 * root.k}v${124 * root.k}h${-118 * root.k}z` }
        }
        ShapePath {
            fillColor: "transparent"; strokeColor: Theme.plate; strokeWidth: 1
            PathSvg { path: `M${89 * root.k} ${root.k}v${30 * root.k}h${30 * root.k}M${13 * root.k} ${122 * root.k}h${94 * root.k}${root.drawing()}` }
        }
    }
    function drawing() {
        if (kind === "audio")
            return [34, 26, 18, 6].map(r => `M${(60 - r) * k} ${70 * k}a${r * k} ${r * k} 0 1 0 ${2 * r * k} 0a${r * k} ${r * k} 0 1 0 ${-2 * r * k} 0`).join("")
        if (kind === "archive")
            return [0, 1, 2, 3, 4, 5, 6, 7, 8].map(i => `M${(i % 2 ? 60 : 52) * k} ${(10 + i * 10) * k}h${8 * k}v${6 * k}h${-8 * k}z`).join("")
        return ""
    }
    readonly property int lineCount: root.kind === "audio" || root.kind === "archive" ? 0 : Math.min(9, (root.lines || []).length)
    Column {
        x: 13 * root.k; y: 16 * root.k; width: 94 * root.k; height: 100 * root.k
        clip: true
        Repeater {
            model: Slots { wanted: root.lineCount }
            Text {
                required property int index
                visible: index < root.lineCount
                // the first lines go around the folded corner
                width: (index < 2 ? 70 : 94) * root.k; height: 10.5 * root.k
                text: visible ? root.lines[index].replace(/\t/g, "  ") : ""; textFormat: Text.PlainText; elide: Text.ElideRight
                color: Theme.dim; font.family: Theme.fontMono
                font.pixelSize: Math.max(5, Math.round(7 * root.k))     // own: a picture of the page, as large as the page is
            }
        }
    }
    Text {
        x: 13 * root.k; y: 122 * root.k; width: 94 * root.k; height: 34 * root.k
        verticalAlignment: Text.AlignVCenter; elide: Text.ElideRight
        text: root.ext.toUpperCase(); textFormat: Text.PlainText; color: Theme.inkBright
        font.family: Theme.fontMono; font.weight: Font.DemiBold; font.pixelSize: root.k < 0.8 ? Theme.fMicro : Theme.fBody
    }
}
