import QtQuick

// The grey squares behind a colour that is not opaque
Image {
    id: root
    property int cell: 6
    fillMode: Image.Tile
    smooth: false
    cache: true
    sourceSize: Qt.size(Math.max(2, cell * 2), Math.max(2, cell * 2))
    source: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 2 2' width='2' height='2'><rect width='2' height='2' fill='%23ffffff'/><rect x='1' width='1' height='1' fill='%23b0b0b0'/><rect y='1' width='1' height='1' fill='%23b0b0b0'/></svg>"   // data: the usual white and grey behind a see-through colour
}
