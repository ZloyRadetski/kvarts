import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The kept notifications, newest first. A click leads to what one is about, the cross forgets it. The texts can be hidden
// for a desktop that others look at.
Item {
    id: root
    readonly property int cols: 15
    readonly property int rows: 12
    readonly property int minCols: 11
    readonly property int minRows: 6
    readonly property bool front: true
    readonly property bool freeResize: true
    property var cfg: ({})
    property bool covered: false
    property date now: new Date()
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    readonly property var items: preview ? [1, 2, 3].map(n => ({ id: n, app: I18n.tr("Program"), summary: I18n.tr("Notification title"), body: I18n.tr("Notification text"),
        time: now.getTime() / 1000 - n * 600, seen: n > 1, urgency: 1 })) : Notifications.history
    Timer { interval: 30000; repeat: true; running: root.visible && !root.covered && root.items.length > 0; triggeredOnStart: true; onTriggered: root.now = new Date() }
    function when(at) {
        const d = new Date(at * 1000)
        return d.toDateString() === now.toDateString() ? Qt.formatTime(d, "HH:mm") : d.toLocaleDateString(Qt.locale(I18n.lang), "d MMM")
    }

    WidgetCard { id: card; anchors.fill: parent; title: I18n.tr("Notifications"); note: root.items.length || "" }
    ListView {
        id: list
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: foot.top; margins: card.pad - 8; topMargin: card.bodyY - 4; bottomMargin: 8 }
        clip: true; interactive: contentHeight > height; boundsBehavior: Flickable.StopAtBounds
        model: root.items
        delegate: MenuRow {
            id: row
            required property var modelData
            width: list.width
            text: root.cfg.texts === false ? modelData.app : modelData.summary || modelData.app
            sub: root.cfg.texts === false ? " " : String(modelData.body || modelData.app || " ").replace(/<[^>]*>/g, "").replace(/\s+/g, " ")
            trail: row.hovered || own.hovered ? "" : root.when(modelData.time)
            fg: modelData.urgency === 2 ? Theme.redBright : modelData.seen ? Theme.ink : Theme.inkBright
            onClicked: Notifications.open(modelData, false)
            AppIcon { size: 20; app: row.modelData.desktop || ""; icon: row.modelData.icon || "" }
            TextButton {
                parent: row               // what is written into a MenuRow goes into its icon place
                anchors { right: parent.right; rightMargin: 6; verticalCenter: parent.verticalCenter }
                // there for the keyboard also when it is not seen
                opacity: row.hovered || own.hovered || activeFocus ? 1 : 0
                text: "×"; tip: I18n.tr("Remove")
                HoverHandler { id: own }
                onClicked: { Notifications.forget(row.modelData.id); notice.say(I18n.tr("Notification removed"), I18n.tr("Undo")) }
            }
        }
    }
    ScrollFade { of: list }
    Text {
        anchors.centerIn: list; visible: root.items.length === 0
        text: I18n.tr("Nothing new"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
    }
    Item {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: card.pad }
        height: Theme.ctlH
        Toggle { id: quiet; framed: true; name: I18n.tr("Do not disturb"); anchors.verticalCenter: parent.verticalCenter; checked: !root.preview && Notifications.dnd; onToggled: on => Notifications.setDnd(on) }
        Text {
            anchors { left: quiet.right; leftMargin: 8; right: clear.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            text: I18n.tr("Do not disturb"); elide: Text.ElideRight; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        TextButton { id: clear; anchors.right: parent.right; visible: root.items.length > 0; text: I18n.tr("Clear"); onClicked: { Notifications.clearHistory(); notice.say(I18n.tr("Notifications cleared"), I18n.tr("Undo")) } }
    }
    Notice {
        id: notice
        anchors { horizontalCenter: parent.horizontalCenter; bottom: foot.top; bottomMargin: 6 }
        onActed: Notifications.undo()
    }
}
