import QtQuick
import Kvarts 1.0

// A square button with the chosen icon; a click opens the icon window (names of the theme, or a picture of one's own):
//
//   IconButton {
//       value: store.data.icon || ""                  // a name or a path, "" = none yet
//       fallback: "firefox"                           // shown faded while `value` is empty
//       onPreviewed: v => root.icon = v               // while the user is choosing
//       onPicked: v => store.set({ icon: v })         // kept
//       onCanceled: old => root.icon = old            // given up: put the old one back
//   }
Surface {
    id: root
    property string value: ""
    property string fallback: ""
    property string title: ""
    signal previewed(string icon)
    signal picked(string icon)
    signal canceled(string old)
    property string tag: ""
    readonly property bool picking: tag !== ""

    implicitWidth: 40; implicitHeight: 40
    readonly property var look: ma.pressed ? Style.button.press : ma.containsMouse || picking ? Style.button.hover : Style.button
    radius: Theme.radius * Style.button.radius
    color: look.fill
    border.color: picking ? Theme.accent : look.line
    activeFocusOnTab: true
    Keys.onSpacePressed: open()
    Keys.onReturnPressed: open()

    readonly property bool onScreen: visible && (Window.window ? Window.window.visible : true)
    onOnScreenChanged: if (!onScreen) close()
    Component.onDestruction: close()

    function open() {
        if (picking) return
        const old = value
        const mine = IconPick.open({ icon: value || fallback, title: title }, {
            live: v => root.previewed(v),
            accepted: v => { if (root.tag === mine) root.tag = ""; root.picked(v) },
            canceled: () => { if (root.tag === mine) root.tag = ""; root.canceled(old) }
        })
        tag = mine
    }
    function close() { if (tag !== "") IconPick.cancel(tag) }

    skin: look
    ring: picking
    covered: own.drawn
    PartCode {
        id: own
        code: Style.button.code
        api: Component { QtObject {
            readonly property bool pressed: ma.pressed
            readonly property bool hovered: ma.containsMouse
            readonly property bool on: root.picking
            readonly property bool chosen: false
            readonly property bool focused: root.activeFocus
            readonly property bool enabled: root.enabled
        } }
    }
    AppIcon {
        anchors.centerIn: parent; size: 28
        visible: icon !== ""
        icon: root.value || root.fallback
        opacity: root.value ? 1 : 0.4
    }
    Text { anchors.centerIn: parent; visible: !root.value && !root.fallback; text: "…"; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
    Glide { on: ma.containsMouse; radius: root.radius }
    Corners { shown: root.activeFocus }
    Press { down: ma.pressed }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.open() }
}
