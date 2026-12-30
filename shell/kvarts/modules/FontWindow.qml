import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The font window: the installed families, each with a sample in it, with a search.
// A click tries the family at the asker, a double click or OK keeps it.
PickWindow {
    id: win
    title: "kvarts-fontpicker"
    heading: I18n.tr("Font")
    readonly property var families: Qt.fontFamilies()
    readonly property var shown: query ? families.filter(f => f.toLowerCase().includes(query)) : families
    found: shown
    onMoved: by => step(shown, list, by)

    content: ListView {
            id: list
            anchors.fill: parent
            clip: true
            boundsBehavior: Flickable.StopAtBounds
            model: win.shown
            Component.onCompleted: positionViewAtIndex(Math.max(0, win.shown.indexOf(win.current)), ListView.Center)
            delegate: Cut {
                id: entry
                required property string modelData
                width: list.width; height: Theme.itemH
                size: Theme.radius * Style.row.radius
                fill: (modelData === win.current ? Style.row.on : hit.containsMouse ? Style.row.hover : Style.row).fill
                Glide { on: hit.containsMouse }
                lineWidth: Style.tile.on.line_width; line: modelData === win.current ? Style.tile.on.line : "transparent"
                // the name in the interface font (a symbol font cannot write its own), the sample in the family
                Text {
                    x: 10; width: parent.width - sampleIn.width - 28; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight
                    text: entry.modelData; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                    color: entry.modelData === win.current ? Theme.inkBright : Theme.ink
                }
                Text {
                    id: sampleIn
                    anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
                    width: 72; horizontalAlignment: Text.AlignRight; elide: Text.ElideRight
                    text: "Aa Бб 12"; font.family: entry.modelData; font.pixelSize: Theme.fRow
                    color: entry.modelData === win.current ? Theme.ink : Theme.dim
                }
                MouseArea {
                    id: hit
                    anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                    onClicked: win.take(entry.modelData)
                    onDoubleClicked: { win.take(entry.modelData); win.finish("accept") }
                }
            }
    }
    footer: Text {
        width: parent.width; height: 28; elide: Text.ElideRight; verticalAlignment: Text.AlignVCenter
        text: "AaBbCc АаБбВв 0123456789"
        font.family: win.current || Theme.fontUi; font.pixelSize: Theme.fTitle
        color: Theme.ink
    }
}
