import QtQuick
import Kvarts 1.0

// A button that opens the window of time zones and shows the city of the chosen one:
//
//   ZoneButton {
//       value: store.data.zone || ""                 // "Asia/Tokyo", "" = none yet
//       onPicked: zone => store.set({ zone: zone })  // TimeZones.time(zone, now) tells the time there
//   }
//
//   title         what the zone is for, shown in the window's header
//   placeholder   the text while there is no value
TextButton {
    id: root
    property string value: ""
    property string title: ""
    property string placeholder: I18n.tr("Choose…")
    signal picked(string zone)
    signal canceled()
    property string tag: ""
    readonly property bool picking: tag !== ""

    text: value ? TimeZones.city(value) : placeholder
    asWritten: value !== ""
    on: picking
    // a hidden button (or window) is a closed one: the request goes with it
    readonly property bool onScreen: visible && (Window.window ? Window.window.visible : true)
    onOnScreenChanged: if (!onScreen) close()
    Component.onDestruction: close()
    onClicked: open()

    function open() {
        if (picking) return
        const mine = ZonePick.open({ zone: value, title: title }, {
            accepted: v => { if (root.tag === mine) root.tag = ""; root.picked(v) },
            canceled: () => { if (root.tag === mine) root.tag = ""; root.canceled() }
        })
        tag = mine
    }
    function close() { if (tag !== "") ZonePick.cancel(tag) }
}
