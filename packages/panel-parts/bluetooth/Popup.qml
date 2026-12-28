import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the Bluetooth applet (the switch is in the header): what a pairing asks, then the devices with the search.
// A row opens into its details.
MenuColumn {
    id: root
    readonly property var bt: Bluetooth.state
    property string expanded: ""        // the address of the open row

    function byAddress(a) { return bt.devices.find(d => d.address === a) || null }

    // the list keeps its order while it is on the screen: a row must not move away from under the pointer
    readonly property var wanted: bt.devices.map(d => d.address)
    ListModel { id: keys }
    function sync() {
        for (let i = keys.count - 1; i >= 0; i--) if (wanted.indexOf(keys.get(i).key) < 0) keys.remove(i)
        const have = []
        for (let i = 0; i < keys.count; i++) have.push(keys.get(i).key)
        for (const k of wanted) if (have.indexOf(k) < 0) keys.append({ key: k })
    }
    onWantedChanged: sync()
    Component.onCompleted: sync()

    // ---- what a pairing asks
    Cut {
        id: card
        readonly property var ask: root.bt.ask
        readonly property string kind: ask ? ask.kind : ""
        readonly property bool typed: kind === "pin" || kind === "passkey"
        visible: !!ask
        width: parent.width; height: visible ? inside.implicitHeight + 24 : 0
        fill: Style.tile.on.fill; line: Style.tile.on.line
        onTypedChanged: if (typed) { code.text = ""; Qt.callLater(code.focusNow) }
        Component.onCompleted: if (typed) Qt.callLater(code.focusNow)
        Column {
            id: inside
            x: 12; y: 12; width: parent.width - 24; spacing: 8
            Text {
                width: parent.width; wrapMode: Text.Wrap; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                text: !card.ask ? ""
                    : card.kind === "show" ? I18n.tr("Type this code on {name} and press Enter there.", { name: card.ask.name })
                    : card.typed ? I18n.tr("{name} asks for its PIN code.", { name: card.ask.name })
                    : card.ask.code ? I18n.tr("Does {name} show the same code?", { name: card.ask.name })
                    : I18n.tr("Pair with {name}?", { name: card.ask.name })
            }
            Text {
                visible: !!card.ask && card.ask.code !== ""; width: parent.width; horizontalAlignment: Text.AlignHCenter
                text: card.ask ? card.ask.code : ""; color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fHero; font.letterSpacing: 4
            }
            Field { id: code; visible: card.typed; width: parent.width; placeholder: "PIN"; onAccepted: if (text !== "") Bluetooth.answer(true, text) }
            Row {
                anchors.right: parent.right; spacing: 8
                TextButton { text: I18n.tr("Cancel"); onClicked: Bluetooth.answer(false) }
                TextButton { visible: card.kind !== "show"; on: true; text: I18n.tr("Pair"); enabled: !card.typed || code.text !== ""
                             onClicked: Bluetooth.answer(true, code.text) }
            }
        }
    }

    Text {
        visible: root.bt.error !== ""; x: 8; width: parent.width - 16; wrapMode: Text.Wrap; color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        text: I18n.tr("Could not connect to {name}. Is it on, near and in pairing mode?", { name: root.bt.error_name })
    }
    MenuNote { visible: !root.bt.available; icon: "bluetooth-disabled-symbolic"; text: I18n.tr("No Bluetooth adapter") }
    MenuNote { visible: root.bt.available && !root.bt.powered; icon: "bluetooth-disabled-symbolic"; text: I18n.tr("Bluetooth is off") }

    // ---- devices
    SectionLabel {
        visible: root.bt.powered; text: I18n.tr("Devices"); note: keys.count > 0 ? String(keys.count).padStart(2, "0") : ""
        action: root.bt.scanning ? I18n.tr("Searching…") : I18n.tr("Search"); actionOn: root.bt.scanning
        onActed: Bluetooth.scan(!root.bt.scanning)
    }
    MenuNote { visible: root.bt.powered && keys.count === 0; icon: "bluetooth-active-symbolic"
               text: root.bt.scanning ? I18n.tr("Looking for devices…") : I18n.tr("Press Search to find devices.") }
    Repeater {
        model: keys
        ExpandRow {
            id: item
            required property string key
            readonly property var d: root.byAddress(key) || ({ address: key, name: "", icon: "", paired: false, connected: false, busy: false, battery: null })
            current: d.connected
            title: d.name || d.address
            sub: d.busy ? I18n.tr("Connecting…")
               : [d.connected ? I18n.tr("Connected") : d.paired ? I18n.tr("Paired") : "",
                  d.battery !== null ? I18n.tr("battery {n}%", { n: d.battery }) : ""].filter(s => !!s).join(" · ")
            action: d.busy ? I18n.tr("Cancel") : d.connected ? I18n.tr("Disconnect") : I18n.tr("Connect")
            actionAlways: d.busy
            opened: root.expanded === key
            property bool sure: false           // "Forget" was pressed: the question stands in its place
            onOpenedChanged: if (!opened) sure = false
            onAct: d.busy || d.connected ? Bluetooth.disconnect(d.address) : Bluetooth.connectTo(d.address)
            onExpand: root.expanded = opened ? "" : key
            lead: Icon { anchors.centerIn: parent; name: (item.d.icon || "network-bluetooth") + "-symbolic"; fallback: "network-bluetooth-symbolic"
                         color: item.d.connected ? Theme.inkBright : Theme.ink }
            Row {
                width: parent.width; spacing: 12
                Text { text: item.d.address; anchors.verticalCenter: parent.verticalCenter; color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                TextButton { visible: item.d.paired && !item.sure; text: I18n.tr("Forget"); onClicked: { item.sure = true; Qt.callLater(keep.forceActiveFocus, Qt.TabFocusReason) } }
            }
            Column {
                visible: item.d.paired && item.sure
                width: parent.width; spacing: 6
                Text {
                    width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: I18n.tr("Forget {name}? It will have to be paired again.", { name: item.title })
                    color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
                }
                Row {
                    spacing: 6
                    TextButton { id: keep; text: I18n.tr("Cancel"); onClicked: item.sure = false }
                    TextButton { text: I18n.tr("Forget"); onClicked: { item.sure = false; Bluetooth.forget(item.d.address); root.expanded = "" } }
                }
            }
        }
    }
}
