import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// What is seen while the screen is recorded: a pill with the time, the microphone, pause and stop, and four corners
// around a recorded region. After three seconds pause goes away; the pointer brings it back.
// None of it is in the recording: the KWin script keeps windows of the scope "splash" out of every capture.
Scope {
    id: root
    readonly property var what: Capture.what
    readonly property string output: what ? what.output || what.name || "" : ""
    readonly property var screen: Quickshell.screens.find(s => s.name === output) || Quickshell.screens[0] || null
    // a game or a film: the time over it is in the way, the shortcut and Super+Alt+R still stop it
    readonly property bool covered: !Config.get("record.pill_fullscreen", false) && Boolean(screen)
        && Windows.windows.some(w => w.fullscreen && !w.minimized && w.output === screen.name && (w.id === Windows.active || w.game))
    readonly property bool shown: Capture.recording && Config.get("record.pill", true) && !covered

    Binding { target: Capture; property: "counting"; value: true; when: root.shown && !Capture.paused }
    // what it shows stays while it goes away
    property string time: "0:00"
    property bool paused: false
    property bool mic: false
    property bool muted: false
    function look() {
        if (!Capture.recording) return
        time = Capture.clock(Capture.elapsed); paused = Capture.paused; mic = Capture.hasMic; muted = Capture.muted
    }
    Connections {
        target: Capture
        function onElapsedChanged() { root.look() }
        function onStateChanged() { root.look() }
    }

    property bool fresh: false
    onShownChanged: { fresh = shown; if (shown) { look(); calm.restart() } }
    Timer { id: calm; interval: 3000; onTriggered: root.fresh = false }
    // a moment longer than the pointer: it may only cross the edge
    property bool near: false
    Connections {
        target: float
        function onHoveredChanged() { if (float.hovered) { leave.stop(); root.near = true } else leave.restart() }
    }
    Timer { id: leave; interval: 600; onTriggered: root.near = false }
    function keysOf(id) { const k = Config.get("keys." + id, []); return Array.isArray(k) && k.length ? k[0].replace("Meta", "Super") : "" }
    property real wide: fresh || near || !Config.get("record.pill_shrink", true) ? 1 : 0
    Behavior on wide { NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }

    EdgeFloat {
        id: float
        screen: root.screen
        shown: root.shown
        scope: "splash"
        edge: Config.get("record.pill_edge", "top")
        at: Math.max(0, Math.min(1, Number(Config.get("record.pill_at", 0.5))))
        onPlaced: (edge, at) => { Config.set("record.pill_edge", edge); Config.set("record.pill_at", at) }
        room: Qt.size(340, 40)
        delegate: Surface {
            material: "panel"
            id: pill
            width: Math.round(lead.width + acts.width + 2 * Theme.s3 + 6); height: 40
            Item {
                anchors { fill: parent; margins: 1 }
                clip: true
                Row {
                    id: lead
                    x: Theme.s3 - 1; height: parent.height; spacing: 10
                    Rectangle {     // own: the sign of recording
                        anchors.verticalCenter: parent.verticalCenter
                        width: 10; height: 10
                        color: root.paused ? "transparent" : Theme.red
                        border { width: 2; color: root.paused ? Theme.dim : Theme.red }
                    }
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        text: root.time; textFormat: Text.PlainText; color: root.paused ? Theme.dim : Theme.inkBright
                        font.family: Theme.fontMono; font.pixelSize: Theme.fBody; font.weight: Font.DemiBold
                    }
                }
                Row {
                    id: acts
                    x: lead.x + lead.width + Theme.s3; spacing: Theme.s1
                    anchors.verticalCenter: parent.verticalCenter
                    GlyphButton { id: micBtn; visible: root.mic; activeFocusOnTab: false
                                  icon: root.muted ? "microphone-sensitivity-muted" : "audio-input-microphone"; onClicked: { micTip.dismiss(); Capture.mute(!root.muted) } }
                    GlyphButton { id: pauseBtn; activeFocusOnTab: false
                                  visible: root.wide > 0; enabled: root.wide > 0.5; opacity: root.wide; width: implicitWidth * root.wide
                                  icon: root.paused ? "media-playback-start" : "media-playback-pause"; onClicked: { pauseTip.dismiss(); Capture.pause(!root.paused) } }
                    TextButton { id: stopBtn; activeFocusOnTab: false; on: true; text: I18n.tr("Stop"); onClicked: { stopTip.dismiss(); Capture.stop() } }
                }
            }
            // the pill's window is too low for a hint inside it: each is a window of its own, away from the edge
            BarTip { id: micTip; item: micBtn; bar: ({ pos: float.edge }); hovered: micBtn.lit; sub: root.keysOf("record_mic")
                     title: root.muted ? I18n.tr("Unmute the microphone") : I18n.tr("Mute the microphone") }
            BarTip { id: pauseTip; item: pauseBtn; bar: ({ pos: float.edge }); hovered: pauseBtn.lit; sub: root.keysOf("record_pause")
                     title: root.paused ? I18n.tr("Go on recording") : I18n.tr("Pause the recording") }
            BarTip { id: stopTip; item: stopBtn; bar: ({ pos: float.edge }); hovered: stopBtn.lit; sub: root.keysOf("record"); title: I18n.tr("Stop the recording") }
        }
    }

    // a window per corner: one over the whole region would be composed with every frame of what is recorded
    readonly property bool framed: Capture.recording && Boolean(screen) && Boolean(what) && what.kind === "region" && Config.get("record.region_corners", true)
    readonly property int arm: 18
    readonly property int off: 4
    Variants {
        model: root.framed ? [0, 1, 2, 3] : []
        PanelWindow {
            id: corner
            required property int modelData
            readonly property var r: root.what || ({ x: 0, y: 0, w: 0, h: 0 })
            readonly property real px: modelData % 2 ? r.w + root.off - root.arm : -root.off
            readonly property real py: modelData > 1 ? r.h + root.off - root.arm : -root.off
            screen: root.screen
            anchors { top: true; left: true }
            margins { left: r.x - (screen ? screen.x : 0) + px; top: r.y - (screen ? screen.y : 0) + py }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "splash"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            implicitWidth: root.arm; implicitHeight: root.arm
            color: "transparent"
            mask: Region {}
            Item {
                x: -corner.px; y: -corner.py; width: corner.r.w; height: corner.r.h
                Corners { gap: root.off; arm: root.arm; thick: 2; color: Capture.paused ? Theme.dim : Theme.redBright }
            }
        }
    }
}
