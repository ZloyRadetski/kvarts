import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The month: the wheel or the arrows turn it, a click on its name comes back to today.
Item {
    id: root
    readonly property int cols: 12
    readonly property int rows: 12
    readonly property int minCols: 12
    readonly property int minRows: 12
    readonly property bool front: true
    property bool covered: false
    property date today: new Date()
    property int away: 0
    readonly property date month: new Date(today.getFullYear(), today.getMonth() + away, 1)
    Timer {
        interval: 60000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true
        onTriggered: { const d = new Date(); if (d.getDate() !== root.today.getDate() || d.getMonth() !== root.today.getMonth()) root.today = d }
    }

    WidgetCard { anchors.fill: parent }

    Column {
        anchors { fill: parent; margins: 10 }
        spacing: 4
        Item {
            width: parent.width; height: Theme.ctlH
            TextButton { anchors.left: parent.left; text: "‹"; tip: I18n.tr("Previous month"); onClicked: root.away-- }
            Text {
                anchors.centerIn: parent
                color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.capitalization: Font.Capitalize
                text: Qt.locale(I18n.lang).standaloneMonthName(root.month.getMonth()) + " " + root.month.getFullYear()
                HitArea { anchors.fill: parent; anchors.margins: -6; tip: I18n.tr("Back to this month; the wheel turns the months"); onClicked: root.away = 0 }
            }
            TextButton { anchors.right: parent.right; text: "›"; tip: I18n.tr("Next month"); onClicked: root.away++ }
        }
        Calendar { width: parent.width; month: root.month; today: root.today; onTurned: months => root.away += months }
    }
}
