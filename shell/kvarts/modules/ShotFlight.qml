import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0

// A saved screenshot shrinks from where it was taken into the corner the notifications come from. Only a decoration:
// it takes no clicks and nothing waits for it. What flies is `ScreenPickerHost.flight`: {screen, path, x, y, w, h}; the
// picture is read while this is being made, afterwards the file may go.
Scope {
    id: root
    readonly property var from: ScreenPickerHost.flight ?? ({ screen: null, path: "", x: 0, y: 0, w: 0, h: 0 })
    property real t: 0                      // 0 where it was taken, 1 in the corner
    NumberAnimation on t { from: 0; to: 1; duration: Anim.ms(480); easing.type: Easing.InOutCubic; onFinished: ScreenPickerHost.flight = null }

    PanelWindow {
        id: win
        screen: root.from.screen ?? Quickshell.screens[0]
        color: "transparent"
        // `utility`: neither a recording nor the next shot has it
        WlrLayershell.namespace: "utility"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
        exclusionMode: ExclusionMode.Ignore
        anchors { top: true; bottom: true; left: true; right: true }
        mask: Region {}

        readonly property string corner: Config.get("notifications." + Config.get("slot.notifications", "kvarts") + ".position", "top-right")
        readonly property real endW: Math.min(root.from.w, 200)
        readonly property real endH: root.from.w > 0 ? endW * root.from.h / root.from.w : 0
        readonly property real endX: corner.endsWith("left") ? 24 : width - endW - 24
        readonly property real endY: corner.startsWith("bottom") ? height - endH - 76 : 24

        Image {
            source: root.from.path ? FilePick.url(root.from.path) : ""
            cache: false; smooth: true; mipmap: true
            sourceSize.width: 1600
            x: root.from.x + (win.endX - root.from.x) * root.t
            y: root.from.y + (win.endY - root.from.y) * root.t
            width: root.from.w + (win.endW - root.from.w) * root.t
            height: root.from.h + (win.endH - root.from.h) * root.t
            opacity: root.t < 0.75 ? 1 : (1 - root.t) * 4
            Rectangle { anchors.fill: parent; anchors.margins: -1; color: "transparent"; border.width: 1; border.color: Theme.line }     // own: an outline, not a plate
        }
    }
}
