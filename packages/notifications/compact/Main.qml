import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// An example notifications package: one-line pills at the top centre. Notifications.list holds what
// kvarts-notifyd shows right now ({id, app, summary, body, icon, image, urgency, actions,
// files, kind, image_w, image_h});
// Notifications.dismiss(id) / Notifications.invoke(id, key) answer them.
PanelWindow {
    id: win
    anchors.top: true
    margins.top: 8
    implicitWidth: 460
    implicitHeight: Math.max(1, col.implicitHeight)
    visible: Notifications.list.length > 0
    color: "transparent"
    exclusiveZone: 0
    // KWin makes the window type from this name, and by it leaves notifications out of screen shares
    WlrLayershell.namespace: "utility"
    WlrLayershell.layer: WlrLayer.Overlay
    // a long text that was opened, by id: the pills are rebuilt whenever another one comes or goes
    property var opened: ({})
    function unfold(id, on) { const o = Object.assign({}, opened); if (on) o[id] = true; else delete o[id]; opened = o }
    Column {
        id: col
        width: parent.width; spacing: Theme.s2
        add: Transition { NumberAnimation { properties: "opacity"; from: 0; to: 1; duration: Anim.dur("notify") } }
        move: Transition { NumberAnimation { properties: "y"; duration: Anim.ms(160); easing.type: Easing.OutCubic } }
        Repeater {
            model: Notifications.list
            delegate: Surface {
                material: "notice"
                id: pill
                required property var modelData
                readonly property bool expanded: win.opened[modelData.id] === true
                readonly property var actions: modelData.actions || []
                // with buttons or an opened text it takes the whole width, else only what its line needs
                readonly property bool wide: expanded || actions.length > 0
                anchors.horizontalCenter: parent.horizontalCenter
                width: wide ? col.width : Math.min(col.width, row.implicitWidth + 2 * Theme.s3)
                height: Math.max(36, inside.implicitHeight + Theme.s2);
                // a critical one is marked by a red hairline and says so in a word
                readonly property bool urgent: modelData.urgency === 2
                border.color: urgent ? Theme.red : Theme.line
                Accessible.role: urgent ? Accessible.AlertMessage : Accessible.Notification
                Accessible.name: [urgent ? I18n.tr("Urgent") : "", modelData.app, modelData.summary].filter(x => x).join(": ")
                Accessible.description: String(modelData.body || "").replace(/<[^>]*>/g, "")
                Accessible.onPressAction: Notifications.open(modelData, true)
                NoteTime { anchors.fill: parent; noteId: modelData.id; size: pill.radius }
                // a click opens it, the middle button closes, pulling it out gives the file it is about
                FileArea {
                    id: area
                    anchors.fill: parent; acceptedButtons: Qt.LeftButton | Qt.MiddleButton
                    paths: modelData.files || []; picture: modelData.image_w > 0 ? modelData.image : ""
                    onClicked: m => { if (!moved) { if (m.button === Qt.LeftButton) Notifications.open(modelData, true); else Notifications.dismiss(modelData.id) } }
                    onTaken: Notifications.dismiss(modelData.id)
                }
                Column {
                    id: inside
                    anchors.centerIn: parent
                    width: pill.width - 2 * Theme.s3; spacing: Theme.s1
                    Row {
                        id: row
                        anchors.horizontalCenter: parent.horizontalCenter
                        spacing: Theme.s2
                        NotePicture { id: pic; note: modelData; size: 24; wide: true; anchors.verticalCenter: parent.verticalCenter }
                        Tag { id: mark; visible: pill.urgent; text: I18n.tr("Urgent"); danger: true; anchors.verticalCenter: parent.verticalCenter }
                        Text { id: head; text: modelData.summary; textFormat: Text.PlainText; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.weight: Font.DemiBold
                               width: Math.min(implicitWidth, 190); elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter }
                        Text { id: words; text: modelData.body; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody; textFormat: Text.PlainText
                               visible: !pill.expanded && text !== ""; maximumLineCount: 1
                               // what is left of the widest pill, with room kept for both buttons
                               width: Math.min(implicitWidth, Math.max(0, col.width - 2 * Theme.s3 - pic.width - head.width - (mark.visible ? mark.width + Theme.s2 : 0) - 2 * close.width - 4 * Theme.s2))
                               elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter }
                        GlyphButton {
                            visible: pill.expanded || head.truncated || words.truncated
                            quiet: true; anchors.verticalCenter: parent.verticalCenter
                            icon: pill.expanded ? "pan-up" : "pan-down"; tip: pill.expanded ? I18n.tr("Show less") : I18n.tr("Show all")
                            onClicked: win.unfold(modelData.id, !pill.expanded)
                        }
                        GlyphButton {
                            id: close
                            quiet: true; anchors.verticalCenter: parent.verticalCenter
                            icon: "window-close-symbolic"; tip: I18n.tr("Close")
                            opacity: hover.hovered || activeFocus ? 1 : 0
                            onClicked: Notifications.dismiss(modelData.id)
                        }
                    }
                    Text {
                        visible: pill.expanded
                        width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 30; elide: Text.ElideRight
                        text: [head.truncated ? modelData.summary : "", modelData.body].filter(x => x).join("\n"); textFormat: Text.PlainText
                        color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                    }
                    Flow {
                        width: parent.width; spacing: Theme.s2; visible: pill.actions.length > 0
                        Repeater {
                            model: pill.actions
                            delegate: TextButton {
                                required property var modelData
                                width: Math.min(implicitWidth, parent.width)
                                text: modelData.label
                                onClicked: Notifications.invoke(pill.modelData.id, modelData.key)
                            }
                        }
                    }
                }
                NoteActs { note: modelData; anchors { right: parent.right; rightMargin: close.width + Theme.s3; top: parent.top; topMargin: 2 }
                           opacity: held ? 1 : 0 }
                HoverHandler { id: hover }
                readonly property bool held: hover.hovered || area.dragging
                onHeldChanged: Notifications.hold(modelData.id, held)
                // the list is rebuilt when another one comes or goes: the new pill hears of the pointer by itself
                Component.onDestruction: if (held) Notifications.hold(modelData.id, false)
            }
        }
    }
}
