import Quickshell.Wayland
import QtQuick
import QtQuick.Window
import Kvarts 1.0

// The right-click menu of a panel's own background, and the panel from the keyboard. Put it behind the parts, filling
// the bar:
//     BarMenu { id: barMenu; anchors.fill: parent; bar: win }
//     WlrLayershell.keyboardFocus: barMenu.focusMode      // on the panel's window
// A panel with a BarEditor says so with `editable: true`, and the menu offers it.
// A part that does not take the right button lets the click through to it.
// The shortcut "panel_focus" takes the keyboard to the panel (`keys` is true then: a hiding panel stays out), the arrows
// go from part to part, Enter opens one, Esc or the shortcut gives the keyboard back. So does anything else that takes
// the focus: a window, the launcher. Without the shortcut the panel never takes the keyboard.
MouseArea {
    id: root
    property var bar: null               // the panel's `bar`, as for ContextMenu
    acceptedButtons: Qt.RightButton
    onClicked: mouse => { spot.x = mouse.x; spot.y = mouse.y; menu.toggle() }
    Item { id: spot; width: 1; height: 1 }     // the menu opens where the click was
    ContextMenu {
        id: menu
        item: spot; bar: root.bar
        rows: (root.bar && root.bar.editable === true ? [{ text: I18n.tr("Edit taskbar"), run: () => Shell.editPanel(root.bar.screen) }] : []).concat([{ text: I18n.tr("Taskbar settings…"), run: () => Shell.openSettings("dock") }])
    }

    property bool keys: false
    // asked for outright until it has arrived; then let go of as soon as something else wants it
    property bool arrived: false
    property string before: ""           // the window that had the keyboard
    readonly property bool menuUp: !!bar && bar.menuOpen === true
    readonly property int focusMode: !keys ? WlrKeyboardFocus.None : arrived || menuUp ? WlrKeyboardFocus.OnDemand : WlrKeyboardFocus.Exclusive
    readonly property bool active: Window.active

    function take() {
        arrived = false
        before = Windows.active
        keys = true
    }
    // Back to the window it was taken from. KWin keeps the keyboard on a panel that merely stops asking for it, so
    // that window is activated while the panel still asks; losing the keyboard then ends it (below).
    function release() {
        if (before && Windows.windows.some(w => w.id === before)) Windows.activate(before)
        else keys = false
    }
    onActiveChanged: {
        if (!keys) return
        if (active) {
            arrived = true
            if (!Window.activeFocusItem || Window.activeFocusItem === Window.contentItem) Qt.callLater(step, true)
        } else if (!menuUp) keys = false
    }
    onKeysChanged: if (!keys && Window.activeFocusItem) Window.activeFocusItem.focus = false
    // a window was chosen while a menu of the panel had the keyboard: it is not coming back here
    Connections {
        target: Windows
        enabled: root.keys
        function onActiveChanged() {
            const w = Windows.windows.find(w => w.id === Windows.active)     // the panel itself is skip_taskbar
            if (w && !w.skip_taskbar && w.id !== root.before && !root.active && !root.menuUp) root.keys = false
        }
    }
    // to the next part, or the one before
    function step(forward) {
        const from = Window.activeFocusItem || Window.contentItem
        const to = from ? from.nextItemInFocusChain(forward) : null
        if (to) to.forceActiveFocus(Qt.TabFocusReason)
    }
    KeyAction { name: "panel_focus"; screen: root.bar ? root.bar.screen : null; onTriggered: root.keys && root.active ? root.release() : root.take() }
    Shortcut { enabled: root.keys; sequences: ["Right", "Down"]; onActivated: root.step(true) }
    Shortcut { enabled: root.keys; sequences: ["Left", "Up"]; onActivated: root.step(false) }
    Shortcut { enabled: root.keys; sequences: ["Escape"]; onActivated: root.release() }
}
