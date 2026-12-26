import QtQuick
import Kvarts 1.0

// A button that opens the window of installed applications and shows the chosen one with its icon:
//
//   AppButton {
//       value: store.data.app || ""                  // a desktop-file id, "" = none yet
//       onPicked: id => store.set({ app: id })       // Apps.launch(id) starts it
//   }
//
//   title      what the application is for, shown in the window's header
//   maxWidth   a longer name is cut with "…"
//   placeholder   the text while there is no value
Row {
    id: root
    property string value: ""
    property string title: ""
    property real maxWidth: 100000
    property string placeholder: I18n.tr("Choose…")
    signal picked(string app)
    signal canceled()
    property string tag: ""
    readonly property bool picking: tag !== ""
    readonly property var entry: Apps.entry(value)
    spacing: 8

    // a hidden button (or window) is a closed one: the request goes with it
    readonly property bool onScreen: visible && (Window.window ? Window.window.visible : true)
    onOnScreenChanged: if (!onScreen) close()
    Component.onDestruction: close()

    function open() {
        if (picking) return
        const mine = AppPick.open({ app: value, title: title }, {
            accepted: v => { if (root.tag === mine) root.tag = ""; root.picked(v) },
            canceled: () => { if (root.tag === mine) root.tag = ""; root.canceled() }
        })
        tag = mine
    }
    function close() { if (tag !== "") AppPick.cancel(tag) }

    AppIcon { visible: root.value !== ""; app: root.value; size: 22; anchors.verticalCenter: parent.verticalCenter }
    TextButton {
        width: Math.min(implicitWidth, root.maxWidth - (root.value !== "" ? 30 : 0))
        text: root.value === "" ? root.placeholder : root.entry ? root.entry.name : root.value
        asWritten: root.value !== ""
        on: root.picking
        onClicked: root.open()
    }
}
