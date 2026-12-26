import QtQuick
import Kvarts 1.0

// A keyboard shortcut drawn as the keys to press, one cap each. `keys` is written as in the settings and in
// Shortcuts.groups: "Meta+Shift+S", "Meta+LMB", "Media Next". `bright`: the caps are lit (the row under the pointer).
//     KeyCaps { keys: "Meta+Shift+S" }
// `words(keys)` gives the names on the caps, for a search or for those who hear the screen.
Row {
    id: root
    property string keys: ""
    property bool bright: false
    spacing: Theme.s1

    function split(keys) {
        if (keys === "") return []
        // the plus key itself: "Meta++"
        return keys === "+" ? ["+"] : keys.endsWith("++") ? keys.slice(0, -2).split("+").concat(["+"]) : keys.split("+")
    }
    // letters and Ctrl, Alt, Esc are printed on the keys; what is not gets a sign or words
    function word(key) {
        switch (key) {
        case "Meta": return "Super"
        case "Left": return "←"
        case "Right": return "→"
        case "Up": return "↑"
        case "Down": return "↓"
        case "Return": return "Enter"
        case "Space": return I18n.trc("key", "Space")
        case "LMB": return I18n.trc("key", "Left button")
        case "MMB": return I18n.trc("key", "Middle button")
        case "RMB": return I18n.trc("key", "Right button")
        case "Mouse4": return I18n.trc("key", "Back button")
        case "Mouse5": return I18n.trc("key", "Forward button")
        case "WheelUp": return I18n.trc("key", "Wheel up")
        case "WheelDown": return I18n.trc("key", "Wheel down")
        case "TitleMMB": return I18n.tr("Title bar: middle button")
        case "TitleRMB": return I18n.tr("Title bar: right button")
        case "TitleWheel": return I18n.tr("Title bar: wheel")
        case "Media Play": return I18n.trc("key", "Play")
        case "Media Pause": return I18n.trc("key", "Pause media")
        case "Media Stop": return I18n.trc("key", "Stop media")
        case "Media Next": return I18n.trc("key", "Next track")
        case "Media Previous": return I18n.trc("key", "Previous track")
        case "Volume Up": return I18n.trc("key", "Volume +")
        case "Volume Down": return I18n.trc("key", "Volume −")
        case "Volume Mute": return I18n.trc("key", "Mute")
        case "Microphone Mute": return I18n.trc("key", "Mute microphone")
        case "Calculator": return I18n.trc("key", "Calculator")
        case "Monitor Brightness Up": return I18n.trc("key", "Brightness +")
        case "Monitor Brightness Down": return I18n.trc("key", "Brightness −")
        }
        return key
    }
    function words(keys) { return split(keys).map(word) }

    Accessible.role: Accessible.StaticText
    Accessible.name: words(keys).join(" + ")

    Repeater {
        model: root.words(root.keys)
        Cut {
            required property string modelData
            width: Math.max(height, cap.implicitWidth + 2 * Theme.s2); height: cap.implicitHeight + Theme.s2
            size: Theme.rTag
            fill: root.bright ? Theme.raised : Theme.button
            line: root.bright ? Theme.dim : Theme.line
            Text {
                id: cap; anchors.centerIn: parent
                text: parent.modelData; textFormat: Text.PlainText
                color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
                Accessible.ignored: true
            }
        }
    }
}
