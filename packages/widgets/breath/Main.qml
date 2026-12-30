import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A circle that grows while you breathe in and shrinks while you breathe out. It moves only while the exercise is on, and
// ends by itself. Covered by a window it stops: nobody breathes with what they do not see.
Item {
    id: root
    readonly property int cols: 10
    readonly property int rows: 12
    readonly property int minCols: 8
    readonly property int minRows: 9
    readonly property bool front: true
    readonly property bool noShadow: true
    property var cfg: ({})
    property bool covered: false
    // seconds: in, hold, out, hold
    readonly property var pattern: cfg.pattern === "sleep" ? [4, 7, 8, 0] : cfg.pattern === "even" ? [5, 0, 5, 0] : [4, 4, 4, 4]
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    property bool on: false
    property int part: 0
    property int rest: 0                    // seconds of this part still to go
    property int passed: 0
    readonly property int whole: (cfg.minutes ?? 3) * 60
    onCoveredChanged: if (covered) stop()
    onVisibleChanged: if (!visible) stop()
    onPatternChanged: stop()
    // caught in the middle of a breath in
    Component.onCompleted: if (preview) { rest = 3; passed = 47; on = true; stage.full = 0.75 }
    function enter(p) {
        while (pattern[p % 4] === 0) p++
        part = p % 4; rest = pattern[part]
        if (part === 0) grow(1); else if (part === 2) grow(0)
    }
    // without animations the circle is full or small at once: the count and the word still lead
    function grow(to) { swell.stop(); if (!Anim.on) { stage.full = to; return } swell.to = to; swell.duration = pattern[part] * 1000; swell.start() }
    function start() { passed = 0; on = true; enter(0) }
    function stop() { if (!on) return; on = false; swell.stop(); swell.to = 0; swell.duration = Anim.change; swell.start() }
    Timer {
        interval: 1000; repeat: true; running: root.on && !root.preview
        onTriggered: {
            root.passed++
            if (--root.rest > 0) return
            // the last breath is finished before it ends
            if (root.passed >= root.whole && (root.part === 3 || root.part === 2 && root.pattern[3] === 0)) root.stop()
            else root.enter(root.part + 1)
        }
    }

    WidgetCard {
        id: card
        anchors.fill: parent
        title: I18n.tr("Breathing")
        note: { const s = Math.max(0, root.whole - root.passed); return root.on ? Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0") : root.pattern.filter(n => n > 0).join("–") }
    }
    Item {
        id: stage
        anchors { left: parent.left; right: parent.right; top: parent.top; bottom: button.top; margins: card.pad; topMargin: card.bodyY; bottomMargin: 12 }
        readonly property real side: Math.min(width, height)
        property real full: 0
        NumberAnimation { id: swell; target: stage; property: "full"; easing.type: Easing.InOutSine }
        TickRing { anchors.centerIn: parent; width: stage.side; height: width; count: 60; length: width * 0.04; value: root.on ? root.passed / root.whole : 0 }
        Rectangle {
            anchors.centerIn: parent
            width: stage.side * 0.86; height: width; radius: width / 2; antialiasing: true
            scale: 0.45 + 0.55 * stage.full
            color: Theme.raised; border.width: 2; border.color: Theme.accent
        }
        Column {
            anchors.centerIn: parent; spacing: 2; visible: root.on
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: root.rest; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fTitle }
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: root.part === 0 ? I18n.tr("In") : root.part === 2 ? I18n.tr("Out") : I18n.tr("Hold"); color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
        }
    }
    TextButton {
        id: button
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: card.pad }
        text: root.on ? I18n.tr("Stop") : I18n.tr("Start"); on: !root.on
        onClicked: root.on ? root.stop() : root.start()
    }
}
