import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the notification history applet. Its picture is the day with a mark at every hour one came; then the kept
// notifications, newest first; do not disturb and "Clear" stay at the foot
MenuColumn {
    id: root

    function when(time) {
        const d = new Date(time * 1000)
        const today = d.toDateString() === new Date().toDateString()
        return Qt.formatDateTime(d, today ? "hh:mm" : "d MMM\nhh:mm")
    }

    property date now: new Date()
    Timer { interval: 60000; repeat: true; running: root.visible; onTriggered: root.now = new Date() }
    readonly property double dawn: new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime() / 1000
    readonly property var fromToday: Notifications.history.filter(n => n.time >= dawn)
    readonly property int count: fromToday.length || Notifications.history.length

    // how many there are, and at what hours of the day they came
    property Component hero: Component {
        Item {
            id: top
            implicitHeight: 232
            readonly property real side: Theme.s3 + Theme.s1
            Figure { id: number; x: top.side; y: Theme.headH + Theme.s2; height: Math.round(Theme.fHero * 2.2); width: Math.min(height * aspect, parent.width * 0.6); weight: Font.ExtraBold
                     sample: "0".repeat(text.length); text: String(root.count); color: root.count ? Theme.inkBright : Theme.faint }
            Column {
                anchors { left: number.right; leftMargin: Theme.s3; right: parent.right; rightMargin: top.side; bottom: number.bottom }
                Text { width: parent.width; elide: Text.ElideRight; text: root.count ? I18n.trn("notification", "notifications", root.count) : I18n.tr("All clear")
                       color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
                Text { width: parent.width; elide: Text.ElideRight; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                       text: Notifications.dnd ? I18n.tr("Kept here without popping up") : root.fromToday.length ? I18n.tr("today") : root.count ? I18n.tr("from earlier days") : I18n.tr("New ones will appear here") }
            }
            Item {
                id: day
                x: top.side; width: parent.width - 2 * x; height: 44; anchors { bottom: hours.top; bottomMargin: Theme.s1 }
                TickScale { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 14; thickness: 1; steps: 96; major: 24; track: Theme.faint }
                Repeater {
                    model: root.fromToday
                    Item {
                        id: mark
                        required property var modelData; required property int index
                        readonly property bool newest: index === 0
                        readonly property color tone: modelData.urgency === 2 ? Theme.redBright : newest ? Theme.inkBright : Theme.ink
                        x: Math.round((modelData.time - root.dawn) / 86400 * (day.width - 1)); height: day.height; z: newest ? 1 : 0
                        Rectangle { x: 0; y: 10; width: 1; height: parent.height - 10; color: mark.tone }
                        Rectangle { // own: lightweight 6/9px timeline dot (replaces per-notification Grain)
                            readonly property real dot: mark.newest ? 9 : 6
                            x: 0.5 - width / 2; y: 10 - height / 2; width: dot; height: dot
                            radius: Theme.cutCorners ? 0 : dot / 2
                            rotation: Theme.cutCorners ? 45 : 0
                            color: mark.tone
                        }
                    }
                }
            }
            Item {
                id: hours
                x: top.side; width: parent.width - 2 * x; height: Theme.s3; anchors { bottom: parent.bottom; bottomMargin: Theme.s2 }
                Repeater { model: ["00", "06", "12", "18", "24"]
                           Text { required property string modelData; required property int index; x: index === 0 ? 0 : index === 4 ? hours.width - width : hours.width * index / 4 - width / 2
                                  text: modelData; color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel } }
            }
        }
    }
    property Component foot: Component {
        Item {
            implicitHeight: 52
            SwitchRow { anchors { left: parent.left; right: clear.visible ? clear.left : parent.right; rightMargin: clear.visible ? Theme.s2 : 0; verticalCenter: parent.verticalCenter }
                        text: I18n.tr("Do not disturb"); icon: Notifications.dnd ? "notifications-disabled-symbolic" : "notifications-symbolic"
                        checked: Notifications.dnd; onToggled: on => Notifications.setDnd(on) }
            TextButton { id: clear; visible: Notifications.history.length > 0; anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                         text: I18n.tr("Clear"); onClicked: Notifications.clearHistory() }
        }
    }

    // the way back from "Clear" and from the cross of one entry
    // in an Item of its own: MenuColumn owns the opacity of its rows
    Item {
        width: root.width; height: notice.visible ? notice.height : 0; visible: notice.visible
        Notice {
            id: notice
            anchors.horizontalCenter: parent.horizontalCenter
            onActed: Notifications.undo()
            // the daemon keeps it no longer than this
            Timer { id: late; onTriggered: notice.dismiss() }
        }
    }
    function offer() {
        const left = 30000 - (Date.now() - Notifications.removedAt)
        // from the panel's menu, or from here
        if (left <= 22000) return
        notice.say(Notifications.removedAll ? I18n.tr("History cleared") : I18n.tr("Removed"), I18n.tr("Undo"))
        late.interval = left; late.restart()
    }
    Component.onCompleted: offer()
    Connections { target: Notifications; function onRemovedAtChanged() { if (Notifications.removedAt) root.offer(); else notice.dismiss() } }

    // every change builds the list anew: the keyboard goes back to the place it was at
    property int back: -1
    Repeater {
        id: entries
        model: Notifications.history
        onItemAdded: (i, item) => { if (i === Math.min(root.back, count - 1)) { root.back = -1; item.forceActiveFocus(Qt.TabFocusReason) } }
        // a notification: the icon, the program and the time, what it says; hairlines between them, no boxes
        Surface {
            id: card
            required property var modelData
            required property int index
            width: root.width
            height: inner.implicitHeight + 20
            radius: Theme.radius * Style.row.radius; border.width: 0
            color: hover.hovered ? Style.row.hover.fill : Style.row.fill
            Behavior on color { ColorAnimation { duration: Anim.fast } }
            HoverHandler { id: hover }
            // the keyboard is on it or on one of its buttons
            readonly property bool within: { let i = Window.activeFocusItem; while (i && i !== card) i = i.parent; return i === card }
            function keepPlace() { if (within) root.back = index }
            function open() { keepPlace(); Notifications.open(modelData, false) }
            function forget() { keepPlace(); Notifications.forget(modelData.id) }
            activeFocusOnTab: true
            Accessible.role: Accessible.Button
            Accessible.name: [modelData.app, modelData.summary].filter(t => t).join(": ")
            Accessible.onPressAction: open()
            Keys.onReturnPressed: open()
            Keys.onEnterPressed: open()
            Keys.onSpacePressed: open()
            Keys.onDeletePressed: forget()
            Corners { shown: card.activeFocus; gap: -2 }
            Rectangle { visible: card.index > 0; y: -3; x: 8; width: parent.width - 16; height: 1; color: Theme.line }
            Rectangle { visible: card.modelData.urgency === 2; x: 0; y: 10; width: 2; height: parent.height - 20; color: Theme.red }
            // under the row, so that its close button keeps its own click
            FileArea {
                anchors.fill: parent
                paths: card.modelData.files || []; picture: card.modelData.image_w > 0 ? card.modelData.image : ""
                onClicked: if (!moved) card.open()
            }
            Text { id: hour; x: 8; y: 10; width: 48; text: root.when(card.modelData.time); color: Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fNote; font.weight: Font.DemiBold }
            Row {
                id: inner
                x: 64; y: 10
                width: parent.width - x - 10
                spacing: 12
                Column {
                    width: parent.width - pic.width - 12
                    spacing: 3
                    Item {
                        width: parent.width; height: meta.implicitHeight
                        Text { id: meta; width: parent.width - 30; elide: Text.ElideRight; color: Theme.dim
                               text: card.modelData.app || ""; textFormat: Text.PlainText
                               font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                    }
                    Text { width: parent.width - 24; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                           text: card.modelData.summary; textFormat: Text.PlainText; color: Theme.inkBright
                           font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
                    Text { visible: text !== ""; width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 3; elide: Text.ElideRight
                           text: card.modelData.body; textFormat: Text.StyledText; color: Theme.ink
                           font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
                    // what its program still answers to
                    Flow {
                        width: parent.width
                        topPadding: Theme.s1; spacing: Theme.s2; visible: (card.modelData.actions || []).length > 0
                        Repeater {
                            model: card.modelData.actions || []
                            TextButton {
                                required property var modelData
                                width: Math.min(implicitWidth, parent.width)
                                text: modelData.label; asWritten: true
                                onClicked: { card.keepPlace(); Notifications.invoke(card.modelData.id, modelData.key) }
                            }
                        }
                    }
                }
                NotePicture { id: pic; note: card.modelData; size: 32; wide: true }
            }
            Item {
                anchors { right: parent.right; rightMargin: pic.width + 18; top: parent.top; topMargin: 6 }
                width: 24; height: 24
                opacity: hover.hovered || card.within ? 1 : 0; visible: opacity > 0
                Behavior on opacity { NumberAnimation { duration: Anim.fast } }
                AppletButton { anchors.fill: parent; bar: ({ slot: 24, vertical: false }); icon: "window-close-symbolic"
                               tip: I18n.tr("Remove")
                               onClicked: card.forget() }
            }
        }
    }
}
