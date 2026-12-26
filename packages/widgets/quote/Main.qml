import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// One of the user's own lines at a time, as large as fits. What stands after the last " — " is written small under it: an
// author, a translation. A click shows the next one.
Item {
    id: root
    readonly property int cols: 16
    readonly property int rows: 7
    readonly property int minCols: 8
    readonly property int minRows: 4
    readonly property bool front: true
    readonly property bool freeResize: true
    property var cfg: ({})
    readonly property bool bare: true       // text on the wallpaper: the desktop picks its colour
    property bool covered: false
    property date now: new Date()
    property int ahead: 0                    // clicks since the last change by the clock
    readonly property bool hourly: cfg.change === "hour"
    readonly property var lines: (cfg.lines || []).filter(l => String(l).trim() !== "")
    // counted from the clock, so the same line is there after a restart; local time, or the day would change at night
    readonly property int turn: Math.floor((now.getTime() / 60000 - now.getTimezoneOffset()) / (hourly ? 60 : 1440))
    onTurnChanged: ahead = 0
    readonly property string line: lines.length ? String(lines[(turn + ahead) % lines.length]) : I18n.tr("Add your lines in the widget's settings")
    readonly property int cut: lines.length ? line.lastIndexOf(" — ") : -1
    Timer { interval: 30000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true; onTriggered: root.now = new Date() }

    WidgetCard { id: card; anchors.fill: parent; visible: root.cfg.plate !== false }
    Text {
        id: words
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: under.visible ? under.top : parent.bottom; margins: card.pad; bottomMargin: under.visible ? 8 : card.pad }
        text: root.cut > 0 ? root.line.slice(0, root.cut) : root.line
        textFormat: Text.PlainText; wrapMode: Text.WordWrap; elide: Text.ElideRight
        verticalAlignment: Text.AlignVCenter; horizontalAlignment: root.cfg.align === "center" ? Text.AlignHCenter : Text.AlignLeft
        fontSizeMode: Text.Fit; minimumPixelSize: 11; font.pixelSize: 64
        font.family: root.cfg.font || Theme.fontUi; font.weight: Font.Bold
        color: root.cfg.color || Theme.inkBright
    }
    Text {
        id: under
        visible: root.cut > 0
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: card.pad }
        horizontalAlignment: words.horizontalAlignment; elide: Text.ElideRight; textFormat: Text.PlainText
        text: root.cut > 0 ? root.line.slice(root.cut + 3) : ""
        color: card.visible ? Theme.dim : words.color; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
    }
    MouseArea { anchors.fill: parent; enabled: root.lines.length > 1; cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor; onClicked: root.ahead++ }
}
