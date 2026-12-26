import QtQuick
import Kvarts 1.0

// A desktop widget: the desktop gives it a size (in cells of its grid) and the widget fills it.
// cols/rows: the size it is added with; minCols/minRows: the smallest it can be resized to.
Item {
    readonly property int cols: 16
    readonly property int rows: 6
    readonly property int minCols: 6
    readonly property int minRows: 3
    property var cfg: ({})          // the widget's settings (options.toml), set by the desktop
    readonly property bool bare: true       // text on the wallpaper: the desktop picks its colour
    property date now: new Date()
    Timer { interval: 1000; running: parent.visible; repeat: true; onTriggered: parent.now = new Date() }

    readonly property var zones: cfg.zones || []
    readonly property string format: cfg.seconds ? "HH:mm:ss" : "HH:mm"

    Text {
        width: parent.width; height: parent.height * (parent.zones.length ? 0.66 : 1)
        text: parent.now.toLocaleTimeString(Qt.locale(I18n.lang), parent.format)
        color: cfg.color || Theme.inkBright
        font.family: cfg.font || Theme.fontUi
        font.weight: Font.Bold
        font.pixelSize: 400
        minimumPixelSize: 8
        fontSizeMode: Text.Fit
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
    // the other places, side by side under the clock
    Row {
        id: others
        anchors.bottom: parent.bottom
        width: parent.width; height: parent.height * 0.3
        Repeater {
            model: others.parent.zones
            delegate: Text {
                required property string modelData
                readonly property var there: TimeZones.time(modelData, others.parent.now)
                width: others.width / others.parent.zones.length; height: others.height
                text: TimeZones.city(modelData) + "\n" + (there ? there.toLocaleTimeString(Qt.locale(I18n.lang), others.parent.format) : "—")
                color: others.parent.cfg.color || Theme.inkBright
                font.family: others.parent.cfg.font || Theme.fontUi
                font.pixelSize: 100
                minimumPixelSize: 6
                fontSizeMode: Text.Fit
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
        }
    }
}
