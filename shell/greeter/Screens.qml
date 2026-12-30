import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts.Controls 1.0

// The real screen: the package on the first monitor, the others stay black until the desktop comes.
// How it leaves is the user's choice (anim.login): into the dark, or straight into the wallpaper ("wave").
Scope {
    id: screens
    required property QtObject greeter
    Variants {
        model: Quickshell.screens
        PanelWindow {
            id: win
            required property var modelData
            readonly property bool first: modelData === Quickshell.screens[0]
            screen: modelData
            anchors { top: true; bottom: true; left: true; right: true }
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.keyboardFocus: first ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
            color: "black"     // data: a screen before anything is shown
            Loader {
                id: page
                anchors.fill: parent
                active: win.first
                sourceComponent: Item { Page { greeter: screens.greeter } }
            }
            // after the right password the login screen breaks up like a lost signal and goes out; the desktop then opens out
            // of the dark (shell/kvarts/modules/Opening.qml). Nothing of the user is shown here. Without shaders it is
            // simply dark. It belongs to the host, so it works with every package
            Loader {
                anchors.fill: parent
                active: win.first && screens.greeter.launching && screens.greeter.leave !== "wave"
                sourceComponent: Item {
                    Rectangle { id: dark; anchors.fill: parent; color: "black" }     // data: a screen that went out
                    PictureChange {
                        anchors.fill: parent
                        from: page; to: dark; still: true; quick: true
                        effect: screens.greeter.leave; seed: Math.random()
                        id: going
                    }
                    NumberAnimation { target: going; property: "progress"; from: 0; to: 1; duration: screens.greeter.leaveMs; running: going.drawn; onFinished: screens.greeter.gone = true }
                }
            }
            // "wave": the last frame of the login screen is the first one of the desktop: the same picture, scaled the same way
            // (shell/kvarts/modules/WallpaperPic.qml). It belongs to the host, so it works with every package
            Image {
                id: pic
                anchors.fill: parent
                readonly property string file: screens.greeter.desktopPicture(win.modelData.name)
                source: file ? "file://" + file : ""
                fillMode: Image.PreserveAspectCrop; asynchronous: true; cache: false
                sourceSize: Qt.size(win.modelData.width, win.modelData.height)
                // it comes through in a wave (reveal.frag), like the lock screen opens; without shaders it fades in.
                // At the end the picture itself is drawn, exactly the desktop's one
                readonly property bool wave: GraphicsInfo.api !== GraphicsInfo.Software
                property real progress: screens.greeter.launching && status === Image.Ready ? 1 : 0
                Behavior on progress { NumberAnimation { duration: screens.greeter.leaveMs; easing.type: Easing.InOutSine } }
                visible: progress > 0
                opacity: wave ? 1 : progress
                layer.enabled: wave && progress > 0 && progress < 1
                layer.effect: ShaderEffect {
                    property real progress: pic.progress
                    property size size: Qt.size(pic.width * Screen.devicePixelRatio, pic.height * Screen.devicePixelRatio)
                    fragmentShader: "reveal.frag.qsb"
                }
            }
            // the pointer goes too: in the last frame it would stand still, then jump to where the desktop puts it
            MouseArea { anchors.fill: parent; visible: screens.greeter.launching; hoverEnabled: true; cursorShape: Qt.BlankCursor }
        }
    }
}
