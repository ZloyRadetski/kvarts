import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the notification history applet: do not disturb, then the kept notifications, newest first
MenuColumn {
    id: root

    function when(time) {
        const d = new Date(time * 1000)
        const today = d.toDateString() === new Date().toDateString()
        return Qt.formatDateTime(d, today ? "hh:mm" : "d MMM hh:mm")
    }

    SwitchRow {
        text: I18n.tr("Do not disturb"); icon: Notifications.dnd ? "notifications-disabled-symbolic" : "notifications-symbolic"
        sub: Notifications.dnd ? I18n.tr("Notifications are kept here without popping up") : ""
        checked: Notifications.dnd; onToggled: on => Notifications.setDnd(on)
    }
    SectionLabel {
        text: I18n.tr("History"); note: Notifications.history.length > 0 ? String(Notifications.history.length).padStart(2, "0") : ""
        action: Notifications.history.length > 0 ? I18n.tr("Clear") : ""
        onActed: Notifications.clearHistory()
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
    MenuNote { visible: Notifications.history.length === 0; icon: "notifications-symbolic"; text: I18n.tr("No notifications") }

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
            Row {
                id: inner
                x: 10; y: 10
                width: parent.width - 20
                spacing: 12
                NotePicture { id: pic; note: card.modelData; size: 32; wide: true }
                Column {
                    width: parent.width - pic.width - 12
                    spacing: 3
                    Item {
                        width: parent.width; height: meta.implicitHeight
                        Text { id: meta; width: parent.width - 30; elide: Text.ElideRight; color: Theme.dim
                               text: [card.modelData.app, root.when(card.modelData.time)].filter(t => t).join(" · ")
                               font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                    }
                    Text { width: parent.width - 24; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight
                           text: card.modelData.summary; textFormat: Text.PlainText; color: Theme.inkBright
                           font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.DemiBold }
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
            }
            Item {
                anchors { right: parent.right; rightMargin: 6; top: parent.top; topMargin: 6 }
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
