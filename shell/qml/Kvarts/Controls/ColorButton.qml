import QtQuick
import Kvarts 1.0
import "colors.js" as Colors

// A colour square that opens the system colour picker (the one window Settings uses too). A widget needs no more:
//
//   ColorButton {
//       value: root.tint                               // "#rrggbb", "" = none yet
//       onPreviewed: c => root.tint = c                // while the user is choosing
//       onPicked: c => store.set({ tint: c })          // kept
//       onCanceled: old => root.tint = old             // given up: put the old one back
//   }
//
//   fallback   shown, and offered in the picker, while `value` is empty
//   alpha      transparency may be chosen; the colour is then "#rrggbbaa". QML reads eight digits the other way
//              round, so paint with `colorValue` (or ColorPick.qml(text)), not with the string
//   palette    ready colours of your own, offered instead of the theme's
//   title      what is being coloured, shown in the picker's header
Surface {
    id: root
    property string value: ""
    property string fallback: ""
    property bool alpha: false
    property var palette: []
    property string title: ""
    signal previewed(string color)
    signal picked(string color)
    signal canceled(string old)

    readonly property string shown: Colors.qml(value || fallback)
    readonly property color colorValue: shown || "transparent"
    readonly property bool picking: tag !== ""
    property string tag: ""
    // a hidden button (or window) is a closed one: the request goes with it
    readonly property bool onScreen: visible && (Window.window ? Window.window.visible : true)
    onOnScreenChanged: if (!onScreen) close()
    Component.onDestruction: close()

    function open() {
        if (picking) return
        const old = value
        const mine = ColorPick.open({ color: value || fallback, alpha: alpha, palette: palette, title: title }, {
            live: c => root.previewed(c),
            accepted: c => { if (root.tag === mine) root.tag = ""; root.picked(c) },
            canceled: () => { if (root.tag === mine) root.tag = ""; root.canceled(old) }
        })
        tag = mine
    }
    function close() { if (tag !== "") ColorPick.cancel(tag) }

    implicitWidth: 28; implicitHeight: 20
    radius: Theme.rTag
    color: "transparent"; border.width: 0
    activeFocusOnTab: true
    Keys.onSpacePressed: open()
    Keys.onReturnPressed: open()
    Checker { anchors.fill: parent; visible: root.alpha }
    Rectangle { anchors.fill: parent; visible: root.alpha; color: root.colorValue }
    Cut { anchors.fill: parent; size: root.radius; hole: root.alpha; fill: root.alpha ? Theme.paper : root.colorValue
          line: root.picking ? Theme.accent : ma.containsMouse ? Theme.ink : Theme.plate }
    Glide { on: ma.containsMouse; radius: root.radius }
    Corners { shown: root.activeFocus }
    Press { down: ma.pressed }
    MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.open() }
}
