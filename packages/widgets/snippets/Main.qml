import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Only what was pinned is shown: the rest of the clipboard history may hold passwords and does not belong on a desktop.
Item {
    id: root
    readonly property int cols: 13
    readonly property int rows: 9
    readonly property int minCols: 8
    readonly property int minRows: 5
    readonly property bool front: true
    readonly property bool freeResize: true
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    readonly property var pinned: preview ? [1, 2, 3, 4].map(n => ({ id: n, kind: "text", text: I18n.tr("Pinned text {n}", { n: n }) }))
        : Clipboard.items.filter(i => i.pinned && i.kind !== "image")
    property int copied: -1
    Timer { id: said; interval: 1500; onTriggered: root.copied = -1 }

    WidgetCard { id: card; anchors.fill: parent; title: I18n.tr("Pinned clips"); note: root.pinned.length || "" }
    ListView {
        id: list
        anchors { fill: parent; margins: card.pad - 8; topMargin: card.bodyY - 4 }
        clip: true; interactive: contentHeight > height; boundsBehavior: Flickable.StopAtBounds
        model: root.pinned
        delegate: MenuRow {
            required property var modelData
            width: list.width
            text: modelData.kind === "files" ? modelData.text.trim().split(/\s+/).map(u => decodeURIComponent(u.split("/").pop())).join(", ") : modelData.text.replace(/\s+/g, " ").trim()
            trail: root.copied === modelData.id ? I18n.tr("Copied") : ""
            onClicked: { Clipboard.copy(modelData); root.copied = modelData.id; said.restart() }
        }
    }
    Text {
        anchors.centerIn: list; width: list.width - 16; visible: root.pinned.length === 0
        horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
        text: I18n.tr("Pin something in the clipboard history and it will be here"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
    }
}
