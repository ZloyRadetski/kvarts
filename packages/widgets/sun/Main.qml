import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The height of the sun over today, worked out from the place in the settings (no internet): right to within a minute or two.
// What is above the line is day; the red mark is now.
Item {
    id: root
    readonly property int cols: 14
    readonly property int rows: 9
    readonly property int minCols: 10
    readonly property int minRows: 7
    property var cfg: ({})
    property bool covered: false
    property date now: new Date()
    // where: the chosen city, else a place of one's own (the sliders moved off their start), else the city of the
    // computer's time zone. With none of these the widget asks for one and counts nothing
    readonly property string city: (cfg.city || [])[0] || ""
    readonly property bool own: !city && cfg.latitude !== undefined && (cfg.latitude !== 55.5 || cfg.longitude !== 37.5)
    readonly property string from: city || (own ? "" : TimeZones.system)
    readonly property var place: from ? TimeZones.place(from) : null
    readonly property bool known: own || place !== null
    readonly property real lat: own ? cfg.latitude : place ? place[0] : 0
    readonly property real lon: own ? cfg.longitude : place ? place[1] : 0
    // another time zone moves the clock's distance from UTC: the name is read again then
    onZoneChanged: TimeZones.look()
    Timer { interval: 30000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true; onTriggered: root.now = new Date() }

    readonly property real rad: Math.PI / 180
    readonly property int minute: now.getHours() * 60 + now.getMinutes()
    readonly property int zone: -now.getTimezoneOffset()
    // the year as an angle at local noon: declination of the sun and how far its noon is from the clock's, minutes (NOAA)
    readonly property real year: { const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 12); return 2 * Math.PI / 365 * ((d - new Date(now.getFullYear(), 0, 1, 12)) / 86400000) }
    readonly property real decl: 0.006918 - 0.399912 * Math.cos(year) + 0.070257 * Math.sin(year) - 0.006758 * Math.cos(2 * year) + 0.000907 * Math.sin(2 * year) - 0.002697 * Math.cos(3 * year) + 0.00148 * Math.sin(3 * year)
    readonly property real shift: 229.18 * (0.000075 + 0.001868 * Math.cos(year) - 0.032077 * Math.sin(year) - 0.014615 * Math.cos(2 * year) - 0.040849 * Math.sin(2 * year))
    readonly property real noon: 720 - 4 * lon - shift + zone          // minutes of the local day
    // sine of the height at a minute of the day
    function high(m) { return Math.sin(lat * rad) * Math.sin(decl) + Math.cos(lat * rad) * Math.cos(decl) * Math.cos((m - noon) / 4 * rad) }
    // half of the day in minutes: 0 = the sun does not rise, 720 = it does not set
    readonly property real halfDay: {
        const c = (Math.cos(90.833 * rad) - Math.sin(lat * rad) * Math.sin(decl)) / Math.max(1e-6, Math.cos(lat * rad) * Math.cos(decl))
        return c >= 1 ? 0 : c <= -1 ? 720 : 4 * Math.acos(c) / rad
    }
    readonly property bool ordinary: halfDay > 0 && halfDay < 720
    function clock(m) { const t = ((Math.round(m) % 1440) + 1440) % 1440; return String(Math.floor(t / 60)).padStart(2, "0") + ":" + String(t % 60).padStart(2, "0") }

    WidgetCard {
        id: card
        anchors.fill: parent
        title: root.from ? TimeZones.city(root.from) : I18n.tr("Sun")
        note: !root.known ? "" : root.halfDay === 0 ? I18n.tr("polar night") : root.halfDay === 720 ? I18n.tr("polar day")
            : I18n.tr("{h} h {m} min", { h: Math.floor(root.halfDay * 2 / 60), m: Math.floor(root.halfDay * 2 % 60) })
    }
    Text {
        anchors.centerIn: parent; width: parent.width - 2 * card.pad; visible: !root.known
        horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
        text: I18n.tr("Choose a city in the widget's settings"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
    }
    Canvas {
        visible: root.known
        id: path
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: words.top; margins: card.pad; topMargin: card.bodyY; bottomMargin: 10 }
        readonly property string key: [root.minute, root.lat, root.lon, root.year, Theme.accent, Theme.line, Theme.faint, Theme.red].join()
        onKeyChanged: requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.reset()
            if (width < 10 || height < 10) return
            const mid = height / 2, tall = height / 2 - 5
            const y = m => mid - root.high(m) * tall
            c.fillStyle = Theme.line
            c.fillRect(0, Math.round(mid), width, 1)
            // a tick for every quarter of an hour, from the horizon to the sun
            const n = Math.max(24, Math.min(96, Math.floor(width / 5)))
            for (let i = 0; i <= n; i++) {
                const m = i / n * 1440, h = root.high(m), x = Math.round(i / n * (width - 2))
                c.fillStyle = h <= 0 ? Theme.line : m <= root.minute ? Theme.accent : Theme.faint
                c.fillRect(x, h > 0 ? y(m) : mid, 2, Math.max(1, Math.abs(y(m) - mid)))
            }
            const x = root.minute / 1440 * (width - 2)
            c.fillStyle = Theme.red
            c.fillRect(Math.round(x), 0, 2, height)
            c.beginPath(); c.arc(x + 1, y(root.minute), 4, 0, 2 * Math.PI); c.fill()
        }
    }
    Item {
        id: words
        visible: root.known
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: card.pad }
        height: 38
        component Moment: Column {
            property string name
            property real at
            property int side: Text.AlignLeft
            width: words.width / 3
            Text { width: parent.width; horizontalAlignment: parent.side; elide: Text.ElideRight; text: parent.name; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
            Text { width: parent.width; horizontalAlignment: parent.side; text: root.ordinary || parent.side === Text.AlignHCenter ? root.clock(parent.at) : "—"; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fRow }
        }
        Row {
            Moment { name: I18n.tr("Sunrise"); at: root.noon - root.halfDay }
            Moment { name: I18n.tr("Noon"); at: root.noon; side: Text.AlignHCenter }
            Moment { name: I18n.tr("Sunset"); at: root.noon + root.halfDay; side: Text.AlignRight }
        }
    }
}
