import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0

// Android/iOS-style privacy indicator dots in a corner of the screen, rendered on WlrLayer.Overlay
// above all windows (including fullscreen) with an empty input mask so clicks pass straight through.
PanelWindow {
    id: win
    readonly property bool enabled: Config.get("privacy.dots", true)
    readonly property string screensMode: Config.get("privacy.screens", "all")
    readonly property string targetOutput: Config.get("privacy.output", "")
    readonly property bool screenAllowed: {
        if (screensMode === "primary") return screen === Quickshell.screens[0]
        if (screensMode === "one") return Boolean(screen && targetOutput !== "" && screen.name === targetOutput)
        return true
    }
    readonly property string corner: Config.get("privacy.corner", "top-right")
    readonly property int dotSize: Math.max(6, Math.min(20, Number(Config.get("privacy.size", 10)) || 10))
    readonly property color micColor: Config.get("privacy.mic_color", "#ff9500") || "#ff9500"   // data: the user's setting, the usual colour of this sign
    readonly property color camColor: Config.get("privacy.cam_color", "#34c759") || "#34c759"   // data: the user's setting, the usual colour of this sign
    readonly property bool micOn: Privacy.microphone
    readonly property bool camOn: Privacy.camera
    readonly property color screenColor: Config.get("privacy.screen_color", "#af52de") || "#af52de"   // data: the user's setting, the usual colour of this sign
    readonly property bool screenOn: Config.get("privacy.screen", true) && Privacy.screen
    readonly property bool active: enabled && screenAllowed && (micOn || camOn || screenOn)

    visible: active
    color: "transparent"
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kvarts-privacy-dots"
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
    mask: Region {}

    anchors {
        top: corner === "top-left" || corner === "top-right"
        bottom: corner === "bottom-left" || corner === "bottom-right"
        left: corner === "top-left" || corner === "bottom-left"
        right: corner === "top-right" || corner === "bottom-right"
    }
    margins {
        top: 10
        bottom: 10
        left: 10
        right: 10
    }

    implicitWidth: row.implicitWidth
    implicitHeight: win.dotSize

    Row {
        id: row
        anchors.centerIn: parent
        spacing: Math.max(5, Math.round(win.dotSize * 0.6))

        // told apart by shape, not by colour alone: a square for the screen, a round dot for the camera,
        // a diamond for the microphone
        Rectangle {     // own: square and round tell the two dots apart
            visible: win.screenOn
            width: win.dotSize
            height: win.dotSize
            radius: Math.round(win.dotSize / 8)
            color: win.screenColor
            antialiasing: true
        }
        Rectangle {     // own: square and round tell the two dots apart
            visible: win.camOn
            width: win.dotSize
            height: win.dotSize
            radius: win.dotSize / 2
            color: win.camColor
            antialiasing: true
        }
        Item {
            visible: win.micOn
            width: win.dotSize
            height: win.dotSize
            Rectangle {
                anchors.centerIn: parent
                width: win.dotSize / Math.SQRT2
                height: width
                rotation: 45
                color: win.micColor
                antialiasing: true
            }
        }
    }
}
