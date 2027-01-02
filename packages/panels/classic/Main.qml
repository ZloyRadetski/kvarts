import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// An example panel package: a classic full-width taskbar. Copy this folder to
// ~/.local/share/kvarts/panels/<your-id>/, change the id in kvarts.toml and this file, pick it in Settings.
// Everything the shell knows is in `import Kvarts 1.0` (Windows, Apps, Config, Theme, Anim, Shell, Notifications)
// and the ready-made widgets in `import Kvarts.Controls 1.0` (AppIcon, TaskMenu, TrayItem, AppletHost, KbLayout, Player…).
PanelWindow {
    id: win
    readonly property string pos: "bottom"            // TaskMenu / TrayItem read these two
    property bool menuOpen: false
    anchors { bottom: true; left: true; right: true }
    implicitHeight: 40
    exclusiveZone: 40
    color: Theme.sheet
    WlrLayershell.namespace: "dock"
    // Meta+1…9: the key actions task1…task9 (their keys are the user's, Settings → Shortcuts) raise the n-th group
    Instantiator {
        model: 9
        delegate: KeyAction {
            required property int index
            name: "task" + (index + 1)
            screen: win.screen
            onTriggered: { const g = Windows.groups[index]; if (g) Windows.toggleGroup(g) }
        }
    }
    TaskMenu { id: taskMenu; bar: win; hideable: true }

    Rectangle { width: parent.width; height: 1; color: Theme.line }
    BarMenu { id: barMenu; anchors.fill: parent; bar: win }
    WlrLayershell.keyboardFocus: barMenu.focusMode
    Row {
        id: left
        height: parent.height
        // start button
        Item {
            width: 52; height: win.height
            Cut { anchors { fill: parent; margins: 4 } size: Theme.radius * Style.button.radius
                  fill: sm.pressed ? Style.quiet.press.fill : sm.hovered || Shell.isOpen("launcher") ? Style.quiet.hover.fill : Style.quiet.fill; Glide { on: sm.hovered } }
            Image { anchors.centerIn: parent; width: 22; height: 22; sourceSize: Qt.size(44, 44)
                    source: "file://" + Quickshell.shellPath("assets/kvarts-logo.svg") }
            Press { down: sm.pressed }
            HitArea { id: sm; anchors.fill: parent; name: I18n.tr("Apps"); gap: -3; onClicked: Shell.toggle("launcher") }
        }
        // one button per window, with its title; many windows share the room there is, so the bar never runs over
        Repeater {
            model: Windows.taskbar
            delegate: Item {
                id: btn
                required property var modelData
                readonly property bool active: modelData.id === Windows.active
                width: Math.max(1, Math.min(180, (win.width - 52 - rightParts.width - 16) / Math.max(1, Windows.taskbar.length)))
                height: win.height
                // the active window: a raised plate and a short bright mark; one that asks for attention: both in red
                Cut { anchors { fill: parent; topMargin: 5; bottomMargin: 4; leftMargin: btn.width >= 24 ? 1 : 0; rightMargin: anchors.leftMargin }
                      size: Theme.radius * Style.row.radius
                      fill: bm.pressed ? Style.row.press.fill : btn.active ? Style.row.on.fill : bm.hovered ? Style.row.hover.fill : Style.row.fill
                      Glide { on: bm.hovered }
                      line: btn.modelData.attention ? Theme.red : btn.active ? Theme.plate : "transparent"
                      Behavior on fill { ColorAnimation { duration: Anim.ms(120) } } }
                Rectangle { visible: btn.active || !!btn.modelData.attention; anchors { bottom: parent.bottom; bottomMargin: 4; horizontalCenter: parent.horizontalCenter }
                            width: Math.min(16, btn.width - 2); height: 2; color: btn.modelData.attention ? Theme.redBright : Theme.inkBright }
                AppIcon { x: Math.min(8, (btn.width - width) / 2); anchors.verticalCenter: parent.verticalCenter; app: btn.modelData.app; icon: btn.modelData.icon || ""
                          size: Math.max(1, Math.min(20, btn.width - 2))
                          opacity: btn.modelData.minimized ? 0.5 : 1 }
                Icon { id: secret; visible: !!btn.modelData.hidden && btn.width >= 60; x: parent.width - width - 8; anchors.verticalCenter: parent.verticalCenter
                       size: 14; name: "view-hidden-symbolic"; color: btn.active ? Theme.inkBright : Theme.dim }
                Text { x: 36; visible: btn.width >= 60; width: Math.max(0, parent.width - (secret.visible ? 64 : 44)); anchors.verticalCenter: parent.verticalCenter
                       text: btn.modelData.title || btn.modelData.app; elide: Text.ElideRight
                       color: btn.active ? Theme.inkBright : btn.modelData.minimized ? Theme.dim : Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
                Rectangle {    // attention: a sign, not only a colour
                    visible: !!btn.modelData.attention
                    width: Theme.fMicro + 2; height: width; radius: width / 2; color: Theme.red
                    anchors { right: parent.right; top: parent.top; rightMargin: 2; topMargin: 6 }
                    Text { anchors.centerIn: parent; text: "!"; color: Theme.paper; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.weight: Font.Bold }
                }
                HitArea {
                    id: bm; anchors.fill: parent; least: 0; gap: -3
                    name: btn.modelData.title || btn.modelData.app; description: btn.modelData.attention ? I18n.tr("Needs attention") : ""
                    acceptedButtons: Qt.LeftButton | Qt.RightButton | Qt.MiddleButton
                    onClicked: btn.active ? Windows.minimize(btn.modelData.id) : Windows.activate(btn.modelData.id)
                    onMiddleClicked: Windows.launch(btn.modelData.app)    // a new window, as on the kvarts panel
                    onRightClicked: taskMenu.openFor(btn, Windows.norm(btn.modelData.app))
                }
            }
        }
    }
    Row {
        id: rightParts
        anchors.right: parent.right; anchors.rightMargin: 8
        height: parent.height; spacing: 0
        AppletHost { name: "privacy"; slot: win.height; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "tray"; slot: win.height; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "network"; slot: win.height; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "bluetooth"; slot: win.height; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "notifications"; slot: win.height; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "volume"; slot: win.height; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        AppletHost { name: "brightness"; slot: win.height; screen: win.screen; anchors.verticalCenter: parent.verticalCenter }
        Item {
            width: 78; height: win.height
            Column {
                anchors.centerIn: parent
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: Qt.formatTime(clock.now, "HH:mm")
                       color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fBody }
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: Qt.formatDate(clock.now, "dd.MM.yyyy")
                       color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro }
            }
            ClockArea { bar: win }
        }
    }
    Clock { id: clock }
}
