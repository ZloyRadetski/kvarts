import QtQuick
import Kvarts 1.0

// A button that opens the system font window and shows the chosen family in its own letters:
//
//   FontButton {
//       value: store.data.font || ""                  // a family, "" = none yet
//       onPreviewed: f => root.family = f             // while the user is choosing
//       onPicked: f => store.set({ font: f })         // kept
//       onCanceled: old => root.family = old          // given up: put the old one back
//   }
//
//   fallback   offered in the window while `value` is empty
//   title      what the font is for, shown in the window's header
TextButton {
    id: root
    property string value: ""
    property string fallback: ""
    property string title: ""
    signal previewed(string family)
    signal picked(string family)
    signal canceled(string old)
    property string tag: ""
    readonly property bool picking: tag !== ""

    text: value || I18n.tr("Choose…")
    asWritten: value !== ""
    labelFont: value || Theme.fontUi
    on: picking
    // a hidden button (or window) is a closed one: the request goes with it
    readonly property bool onScreen: visible && (Window.window ? Window.window.visible : true)
    onOnScreenChanged: if (!onScreen) close()
    Component.onDestruction: close()

    function open() {
        if (picking) return
        const old = value
        const mine = FontPick.open({ font: value || fallback, title: title }, {
            live: f => root.previewed(f),
            accepted: f => { if (root.tag === mine) root.tag = ""; root.picked(f) },
            canceled: () => { if (root.tag === mine) root.tag = ""; root.canceled(old) }
        })
        tag = mine
    }
    function close() { if (tag !== "") FontPick.cancel(tag) }
    onClicked: open()
}
