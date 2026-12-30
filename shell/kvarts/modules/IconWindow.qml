import Quickshell
import Quickshell.Io
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The icon window: the names of the icon theme in a grid, with a search; "File…" takes a picture of one's own.
// A click tries an icon, a double click or OK keeps it.
PickWindow {
    id: win
    title: "kvarts-iconpicker"
    heading: I18n.tr("Icon")
    property var names: []
    readonly property var shown: query ? names.filter(n => n.toLowerCase().includes(query)) : names
    readonly property int columns: Math.max(1, Math.floor((implicitWidth - 2 * Theme.s3) / 45))
    property string filing: ""
    found: shown
    onMoved: by => step(shown, grid, by * columns)
    onAside: by => step(shown, grid, by)
    Component.onDestruction: if (filing !== "") FilePick.cancel(filing)

    Process {
        running: true
        command: ["kvarts-ctl", "icon", "--list"]
        stdout: StdioCollector {
            onStreamFinished: {
                win.names = text.split("\n").filter(n => n !== "")
                win.failed = win.names.length === 0
                grid.positionViewAtIndex(Math.max(0, win.shown.indexOf(win.current)), GridView.Center)
            }
        }
    }

    content: GridView {
        id: grid
        anchors.fill: parent
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        cellWidth: Math.floor(width / win.columns); cellHeight: cellWidth
        model: win.shown
        delegate: Cut {
            id: cell
            required property string modelData
            width: grid.cellWidth; height: grid.cellHeight
            size: Theme.radius * Style.row.radius
            fill: (modelData === win.current ? Style.row.on : hit.containsMouse ? Style.row.hover : Style.row).fill
            Glide { on: hit.containsMouse }
            lineWidth: Style.tile.on.line_width; line: modelData === win.current ? Style.tile.on.line : "transparent"
            Image {
                anchors.centerIn: parent; width: 28; height: 28
                sourceSize: Qt.size(56, 56); asynchronous: Icons.apart(source); smooth: true
                readonly property string viaQt: Quickshell.iconPath(cell.modelData, true)
                source: viaQt || (Icons.path(cell.modelData) ? "file://" + Icons.path(cell.modelData) : "")
            }
            MouseArea {
                id: hit
                anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
                onClicked: win.take(cell.modelData)
                onDoubleClicked: { win.take(cell.modelData); win.finish("accept") }
            }
        }
    }
    footer: Text {
        width: parent.width; height: 20; elide: Text.ElideMiddle; verticalAlignment: Text.AlignVCenter
        text: win.current
        color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
    }
    extra: TextButton {
        text: I18n.tr("File…")
        onClicked: if (win.filing === "") win.filing = FilePick.open({ what: "image" }, {
            accepted: path => { win.filing = ""; win.take(path); win.finish("accept") },
            canceled: () => win.filing = ""
        })
    }
}
