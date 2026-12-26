import Quickshell
import Quickshell.Io
import QtQuick

// Tells the window manager's effects where the visible bar is inside its window (snow lies on it: kwin/snow).
// Only for a panel whose window or clickable area is larger than what is seen; otherwise they work it out themselves.
//     BarShape { bar: win; item: background; shown: !win.hiddenNow; radius: background.radius }
// Written when the bar has come to rest, not at every frame of its animation; a bar that hides is told at once.
// A bar that glides to another place or size says so when it starts, and the snow glides with it:
//     rest: Qt.rect(…)   where it will be, without the animation;   ms: 220   how long it takes (Easing.OutCubic)
Item {
    id: root
    required property var bar          // the panel window
    required property Item item        // the visible bar, a child of the window's content
    property bool shown: true
    property real radius: 0            // of the upper corners, without the animation if there is `rest`
    property var rest: null
    property int ms: 0

    readonly property bool glides: rest !== null
    readonly property rect at: rest ?? Qt.rect(item.x, item.y, item.width, item.height)
    readonly property string text: JSON.stringify({ shown: shown, x: at.x, y: at.y, w: at.width, h: at.height, radius: radius, ms: glides ? ms : 0 })
    readonly property string screenName: bar.screen ? bar.screen.name : ""
    property string written: ""
    function write() {
        if (!screenName || written === screenName + text) return
        written = screenName + text
        file.setText(text)
    }
    // the first change goes out at once, more of them right after it together
    onTextChanged: {
        if (glides && !settle.running) Qt.callLater(write)
        if (!glides || !settle.running) settle.restart()
    }
    onScreenNameChanged: settle.restart()
    onShownChanged: if (!shown) Qt.callLater(write)
    Component.onCompleted: settle.restart()
    Timer { id: settle; interval: root.glides ? 40 : 120; onTriggered: root.write() }
    FileView {
        id: file
        preload: false
        path: root.screenName ? (Quickshell.env("KVARTS_RUNTIME_DIR") || (Quickshell.env("XDG_RUNTIME_DIR") + "/kvarts")) + "/bars/" + root.screenName.replace(/\//g, "_") + ".json" : ""
    }
}
