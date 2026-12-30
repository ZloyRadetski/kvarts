import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The switcher's window: the dimmed screen, the keyboard and the ways out (Esc, a click beside, KWin's close) are
// here; what it looks like is a package (slot `looks`), so there is always a way out of a broken one.
PanelWindow {
    id: win
    property string builtin
    property var pictures
    signal gone()

    // where the shortcut was pressed, else where the pointer is; chosen once, the window does not move
    property var at: null
    screen: at
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kvarts-looks"
    WlrLayershell.keyboardFocus: opened ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: Qt.rgba(0, 0, 0, Config.get("looks.dim", 60) / 100 * fx.p)   // data: black, as dark as the user set

    property bool ready: false
    readonly property bool opened: ready && Shell.isOpen("looks")
    Component.onCompleted: {
        const name = Shell.output || Windows.pointerOutput
        at = Quickshell.screens.find(s => s.name === name) ?? Quickshell.screens[0]
        Qt.callLater(() => { win.ready = true; keys.forceActiveFocus() })
    }
    function close() { Shell.close("looks") }
    onClosed: { close(); gone() }

    LookModel {
        id: looks
        screen: win.at
        shots: snapshots.urls
        onClose: win.close()
    }
    // the presets' widgets are pictured here, as this has to stand in a shown window; not while the window comes in
    DesktopSnapshot {
        id: snapshots
        kept: win.pictures
        grid: looks.grid
        screen: win.at
        active: win.opened && fx.p > 0.99 && looks.tab === "desktop"
        pixels: Math.round(Math.min(Config.get("looks.card_width", 640), win.width * 0.6) * Screen.devicePixelRatio)
        desktops: looks.pictured
    }
    Item {
        id: keys
        focus: true
        Keys.onLeftPressed: looks.step(-1)
        Keys.onRightPressed: looks.step(1)
        Keys.onTabPressed: looks.cycleTab(1)
        Keys.onBacktabPressed: looks.cycleTab(-1)
        Keys.onReturnPressed: event => { if (!event.isAutoRepeat && win.opened) looks.apply() }
        Keys.onEnterPressed: event => { if (!event.isAutoRepeat && win.opened) looks.apply() }
        Keys.onEscapePressed: win.close()
    }
    MouseArea {
        anchors.fill: parent
        onClicked: win.close()
        // a notch of the wheel is 120; a touchpad sends it in small pieces
        property real turned: 0
        onWheel: wheel => {
            turned += wheel.angleDelta.y || wheel.angleDelta.x
            while (Math.abs(turned) >= 120) { looks.step(turned > 0 ? -1 : 1); turned -= turned > 0 ? 120 : -120 }
        }
    }
    Item {
        id: holder
        anchors.fill: parent
    }
    Fx { id: fx; target: holder; shown: win.opened; event: "looks"; edge: "none" }
    // gone once the way out has played
    readonly property bool finished: ready && !fx.active
    onFinishedChanged: if (finished) gone()
    PackageHost {
        id: look
        slot: "looks"
        fallback: win.builtin + "look-switchers/kvarts/Main.qml"
        url: Config.get("pkg.looks", "") || fallback
        into: holder
        props: ({ model: looks })
        check: o => o instanceof Item ? "" : "its root is not an Item"
    }
    Binding { target: look.obj; when: look.obj !== null; property: "width"; value: holder.width }
    Binding { target: look.obj; when: look.obj !== null; property: "height"; value: holder.height }
}
