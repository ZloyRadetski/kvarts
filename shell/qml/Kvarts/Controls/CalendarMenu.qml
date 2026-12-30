import QtQuick
import Kvarts 1.0

// The body of the calendar's menu. Its picture is the day in grain, its weekday, and how far the year has come; below it
// the month. A day that is pressed takes the place in the picture.
//     PanelPopup { title: ""; content: Component { CalendarMenu {} } }
MenuColumn {
    id: root
    spacing: Theme.s2
    property date today: new Date()
    property date day: today             // the one in the picture
    property int shift: 0                // months from the current one
    readonly property date month: new Date(today.getFullYear(), today.getMonth() + shift, 1)
    readonly property var loc: Qt.locale(I18n.lang)
    Timer { interval: 60000; repeat: true; running: root.visible
            onTriggered: { const now = new Date(); if (now.toDateString() === root.today.toDateString()) return
                           const same = root.day.toDateString() === root.today.toDateString(); root.today = now; if (same) root.day = now } }
    function show(date) { day = date; shift = (date.getFullYear() - today.getFullYear()) * 12 + date.getMonth() - today.getMonth() }
    // whole days: the clocks may be turned in between
    function between(a, b) { return Math.round((Date.UTC(b.getFullYear(), b.getMonth(), b.getDate()) - Date.UTC(a.getFullYear(), a.getMonth(), a.getDate())) / 86400000) }
    readonly property int far: between(today, day)
    readonly property int ofYear: between(new Date(day.getFullYear(), 0, 1), day)
    readonly property int long_: between(new Date(day.getFullYear(), 0, 1), new Date(day.getFullYear(), 11, 31))
    // ISO 8601: the week belongs to the year its Thursday is in
    readonly property int week: {
        const thursday = new Date(day.getFullYear(), day.getMonth(), day.getDate() + 3 - (day.getDay() + 6) % 7)
        return Math.floor(between(new Date(thursday.getFullYear(), 0, 1), thursday) / 7) + 1
    }
    function cap(s) { return s.charAt(0).toUpperCase() + s.slice(1) }

    property Component hero: Component {
        Item {
            id: top
            implicitHeight: 274
            function play() { digits.play() }
            readonly property real side: Theme.s3 + Theme.s1
            GrainDigits { id: digits; x: top.side; y: Theme.s4; dot: 21; fine: 3; replays: true; text: String(root.day.getDate()) }
            Column {
                anchors { left: digits.right; leftMargin: Theme.s2; right: parent.right; rightMargin: top.side; top: digits.top }
                spacing: Theme.s1
                Text { width: parent.width; horizontalAlignment: Text.AlignRight; fontSizeMode: Text.HorizontalFit; minimumPixelSize: Theme.fBody
                       text: root.cap(root.loc.standaloneDayName(root.day.getDay(), Locale.LongFormat)); color: Theme.inkBright
                       font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold }
                Text { width: parent.width; horizontalAlignment: Text.AlignRight; wrapMode: Text.Wrap; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                       text: root.far === 0 ? I18n.tr("today") : root.far === 1 ? I18n.tr("tomorrow") : root.far === -1 ? I18n.tr("yesterday")
                           : root.far > 0 ? I18n.trn("in {n} day", "in {n} days", root.far) : I18n.trn("{n} day ago", "{n} days ago", -root.far) }
            }
            Column {
                anchors { right: parent.right; rightMargin: top.side; bottom: digits.bottom }
                spacing: Theme.s1
                Repeater {
                    model: [I18n.tr("day %1").arg(root.ofYear + 1), I18n.tr("week %1").arg(root.week)]
                    Text { required property string modelData; anchors.right: parent.right; text: modelData; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fNote }
                }
            }
            MarkedScale {
                id: year
                x: top.side; width: parent.width - 2 * x; anchors { bottom: names.top; bottomMargin: Theme.s1 }
                steps: 52; major: 13; value: root.ofYear / root.long_
                Behavior on value { enabled: Anim.on; NumberAnimation { duration: Anim.ms(400); easing.type: Easing.OutCubic } }
            }
            Item {
                id: names
                x: top.side; width: parent.width - 2 * x; height: Theme.s3; anchors { bottom: parent.bottom; bottomMargin: Theme.s2 }
                Repeater {
                    model: 5
                    Text { required property int index; x: index === 4 ? names.width - width : Math.round(names.width * index / 4); color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                           text: index === 4 ? root.day.getFullYear() : root.loc.standaloneMonthName(index * 3, Locale.ShortFormat).replace(".", "") }
                }
            }
        }
    }

    Item {
        width: parent.width; height: 36
        Row {
            anchors { left: parent.left; verticalCenter: parent.verticalCenter }
            spacing: Theme.s2
            Text { text: root.cap(root.loc.standaloneMonthName(root.month.getMonth(), Locale.LongFormat)); color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold }
            Text { text: root.month.getFullYear(); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle }
        }
        Row {
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            spacing: Theme.s1
            GlyphButton { icon: "go-previous-symbolic"; tip: I18n.tr("Previous month"); onClicked: root.shift-- }
            TextButton { text: I18n.tr("Today"); tip: I18n.tr("This month"); onClicked: root.show(root.today) }
            GlyphButton { icon: "go-next-symbolic"; tip: I18n.tr("Next month"); onClicked: root.shift++ }
        }
    }
    Calendar { width: parent.width; dayHeight: 42; picks: true; picked: root.day; month: root.month; today: root.today
               onTurned: n => root.shift += n; onChose: date => root.show(date) }
}
