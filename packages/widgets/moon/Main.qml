import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The moon, made of squares. The phase is counted from a known new moon, which is right to within half a day.
Item {
    id: root
    readonly property int cols: 9
    readonly property int rows: 11
    readonly property int minCols: 7
    readonly property int minRows: 6
    property var cfg: ({})
    readonly property bool bare: true       // text on the wallpaper: the desktop picks its colour
    property date now: new Date()
    readonly property real month: 29.530588
    readonly property real phase: { const p = ((now.getTime() - Date.UTC(2000, 0, 6, 18, 14)) / 86400000 / month) % 1; return p < 0 ? p + 1 : p }
    readonly property int light: Math.round((1 - Math.cos(2 * Math.PI * phase)) * 50)
    readonly property int toFull: Math.round(((0.5 - phase + 1) % 1) * month)
    readonly property string name: {
        const n = [I18n.tr("New moon"), I18n.tr("Waxing crescent"), I18n.tr("First quarter"), I18n.tr("Waxing gibbous"),
                   I18n.tr("Full moon"), I18n.tr("Waning gibbous"), I18n.tr("Last quarter"), I18n.tr("Waning crescent")]
        return n[Math.round(phase * 8) % 8]
    }
    Timer { interval: 600000; repeat: true; running: true; onTriggered: root.now = new Date() }

    Canvas {
        id: disc
        anchors { top: parent.top; horizontalCenter: parent.horizontalCenter }
        width: Math.min(parent.width, parent.height - words.height - 12); height: width
        readonly property real phase: root.phase
        readonly property bool south: root.cfg.south === true
        readonly property color lit: root.cfg.color || Theme.inkBright
        readonly property color dark: Theme.line
        onPhaseChanged: requestPaint()
        onSouthChanged: requestPaint()
        onLitChanged: requestPaint()
        onDarkChanged: requestPaint()
        onWidthChanged: requestPaint()
        // the seas: x, y, radius within the disc of radius 1, as seen from the north
        readonly property var seas: [[-0.35, -0.42, 0.3], [0.22, -0.32, 0.2], [0.42, -0.08, 0.2], [-0.62, 0.02, 0.28], [-0.25, 0.3, 0.2], [0.7, -0.28, 0.12], [0.6, 0.18, 0.13], [-0.1, 0.72, 0.06]]
        onPaint: {
            const c = getContext("2d")
            c.reset()
            const n = 41, step = width / n, size = Math.max(1, step * 0.78), k = Math.cos(2 * Math.PI * phase)
            for (let i = 0; i < n; i++) for (let j = 0; j < n; j++) {
                let x = (i + 0.5) / n * 2 - 1, y = (j + 0.5) / n * 2 - 1
                if (x * x + y * y > 1) continue
                if (south) { x = -x; y = -y }
                const edge = k * Math.sqrt(1 - y * y)
                const on = phase < 0.5 ? x > edge : x < -edge
                const sea = seas.some(s => (x - s[0]) * (x - s[0]) + (y - s[1]) * (y - s[1]) < s[2] * s[2])
                c.globalAlpha = on ? (sea ? 0.55 : 1) : (sea ? 0.35 : 0.6)
                c.fillStyle = on ? lit : dark
                c.fillRect(i * step, j * step, size, size)
            }
        }
    }
    Column {
        id: words
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        spacing: 2
        Text {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
            text: root.name; color: root.cfg.color || Theme.inkBright
            font.family: Theme.fontMono; font.pixelSize: Theme.fLabel; font.weight: Font.DemiBold; font.capitalization: Font.AllUppercase; font.letterSpacing: Theme.track
        }
        Text {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
            text: root.light + "%  ·  " + (root.toFull === 0 ? I18n.tr("full today") : I18n.trn("full in {n} day", "full in {n} days", root.toFull))
            color: root.cfg.color || Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
        }
    }
}
