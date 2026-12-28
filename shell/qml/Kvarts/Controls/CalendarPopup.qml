import QtQuick
import Kvarts 1.0

// The calendar card beside the panel: month and year in the header, ‹ today › at its right, each with a hint and reached by Tab.
PanelPopup {
    id: root
    property date today: new Date()
    property int shift: 0                // months from the current one
    readonly property date month: new Date(today.getFullYear(), today.getMonth() + shift, 1)
    onOpenChanged: if (open) { today = new Date(); shift = 0 }
    Timer { interval: 60000; repeat: true; running: root.open; onTriggered: root.today = new Date() }

    menuWidth: 340
    menuHeight: Theme.headH + 22 + 24 + 6 * Theme.itemH
    title: Qt.locale(I18n.lang).standaloneMonthName(month.getMonth(), Locale.LongFormat) + " " + month.getFullYear()

    component Step: Cut {
        property alias glyph: t.text
        property string name: ""
        property string hint: ""          // the gesture that does the same
        signal clicked()
        width: Theme.ctlH; height: Theme.ctlH; size: Theme.rCtl
        fill: ma.pressed ? Style.quiet.press.fill : ma.hovered ? Style.quiet.hover.fill : Style.quiet.fill
        Text { id: t; anchors.centerIn: parent; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fRow }
        Press { down: ma.pressed }
        HitArea { id: ma; anchors.fill: parent; name: parent.name; tip: parent.hint ? parent.name + " · " + parent.hint : parent.name; gap: -1; onClicked: parent.clicked() }
    }
    actions: Component {
        Row {
            Step { glyph: "‹"; name: I18n.tr("Previous month"); hint: I18n.tr("or the wheel over the days"); onClicked: root.shift-- }
            Step { glyph: "•"; name: I18n.tr("This month"); onClicked: root.shift = 0 }
            Step { glyph: "›"; name: I18n.tr("Next month"); hint: I18n.tr("or the wheel over the days"); onClicked: root.shift++ }
        }
    }
    content: Component { Calendar { month: root.month; today: root.today; onTurned: n => root.shift += n } }
}
