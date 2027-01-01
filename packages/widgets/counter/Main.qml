import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A number that a click makes larger. With a goal there is a scale under it; it can start from nothing every day.
Item {
    id: root
    readonly property int cols: 9
    readonly property int rows: 8
    readonly property int minCols: 7
    readonly property int minRows: 6
    readonly property bool front: true
    readonly property bool freeResize: true
    property var cfg: ({})
    property var store: null
    // what a preset's picture shows in the place of what is kept
    readonly property var sample: ({ count: 5, day: Qt.formatDate(new Date(), "yyyy-MM-dd") })
    property int count: 0
    property string day: ""
    property string today: Qt.formatDate(new Date(), "yyyy-MM-dd")
    readonly property int shown: cfg.daily === true && day !== today ? 0 : count
    readonly property int goal: cfg.goal ?? 0
    property bool covered: false
    Timer { interval: 60000; repeat: true; running: root.visible && !root.covered && root.cfg.daily === true; triggeredOnStart: true; onTriggered: { const s = Qt.formatDate(new Date(), "yyyy-MM-dd"); if (s !== root.today) root.today = s } }
    onStoreChanged: take()
    Connections { target: root.store; ignoreUnknownSignals: true; function onReread() { root.take() } }
    function take() { if (store) { count = store.data.count || 0; day = store.data.day || "" } }
    function put(n) {
        today = Qt.formatDate(new Date(), "yyyy-MM-dd")
        count = Math.max(0, n); day = today
        if (store) store.set({ count: count, day: day })
    }
    property int before: 0       // the number that Reset took away
    function action(key) {
        if (key !== "reset" || shown === 0) return
        before = shown
        put(0)
        notice.say(I18n.tr("Counter reset"), I18n.tr("Undo"))
    }

    WidgetCard { id: card; anchors.fill: parent; title: root.cfg.title || I18n.tr("Counter"); note: root.goal > 0 ? "/ " + root.goal : "" }
    Figure {
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: scale.visible ? scale.top : buttons.top; margins: card.pad; topMargin: card.bodyY; bottomMargin: 12 }
        text: root.shown; sample: "0".repeat(Math.max(2, String(root.shown).length)); align: Qt.AlignHCenter
    }
    TickScale {
        id: scale
        visible: root.goal > 0
        anchors { left: parent.left; right: parent.right; bottom: buttons.top; margins: card.pad; bottomMargin: 10 }
        value: root.goal > 0 ? root.shown / root.goal : 0
    }
    Row {
        id: buttons
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: card.pad }
        spacing: 6
        TextButton { id: less; width: 40; text: "−"; tip: I18n.tr("Less"); enabled: root.shown > 0; onClicked: root.put(root.shown - (root.cfg.step ?? 1)) }
        TextButton { width: parent.width - less.width - 6; text: "+" + (root.cfg.step ?? 1); on: true; onClicked: root.put(root.shown + (root.cfg.step ?? 1)) }
    }
    Notice {
        id: notice
        anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 6 }
        onActed: root.put(root.shown + root.before)
    }
}
