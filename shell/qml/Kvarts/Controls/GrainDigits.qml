import QtQuick
import Kvarts 1.0

// A number (digits and the colon) drawn in grain, five by seven dots a digit.
//     GrainDigits { text: "18:42"; dot: 14 }
// `fine`: into how many grains a side a dot falls apart. The size follows from the text.
Grain {
    id: root
    property string text: ""
    property int dot: 14
    property int fine: 2
    property bool replays: false       // a new text grows in again
    readonly property var _shapes: ({   // data: the dots of every sign, row by row
        "0": "01110100011000110001100011000101110", "1": "00100011000010000100001000010001110",
        "2": "01110100010000100110010001000011111", "3": "11110000010000101110000010000111110",
        "4": "00010001100101010010111110001000010", "5": "11111100001111000001000011000101110",
        "6": "01110100001000011110100011000101110", "7": "11111000010001000100010000100001000",
        "8": "01110100011000101110100011000101110", "9": "01110100011000101111000010000101110",
        ":": "00000001000010000000001000010000000" })
    // where every sign begins, in dots
    readonly property var _places: {
        const l = []; let at = 0
        for (const ch of text) { const wide = ch === ":" ? 3 : 5; l.push({ at: at, wide: wide, skip: ch === ":" ? 1 : 0, dots: _shapes[ch] || "" }); at += wide + 1 }
        return l
    }
    readonly property int _wide: _places.length ? _places[_places.length - 1].at + _places[_places.length - 1].wide : 0
    implicitWidth: _wide * dot; implicitHeight: 7 * dot
    width: implicitWidth; height: implicitHeight
    grain: Math.max(2, Math.round(dot / fine))
    of: text
    cell: (x, y) => {
        const cx = Math.floor(x / dot), cy = Math.floor(y / dot)
        const p = _places.find(p => cx >= p.at && cx < p.at + p.wide)
        return p && p.dots[cy * 5 + cx - p.at + p.skip] === "1" ? [grain * 0.52, 0, Math.min(1, (x / Math.max(1, width) + y / Math.max(1, height)) / 2)] : null
    }
    onTextChanged: if (replays && visible) play()
    Accessible.role: Accessible.StaticText
    Accessible.name: text
}
