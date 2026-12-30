import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the Bluetooth applet (the switch is in the header). Its picture is the portrait of one device in grain, lit
// as high as it is charged, with what can be done with it; below it what a pairing asks, the known devices as tiles to
// choose from, and the new ones that a search has found.
MenuColumn {
    id: root
    spacing: 12
    readonly property var bt: Bluetooth.state
    property string picked: ""          // the address of the device in the picture, "" = the menu chooses
    readonly property var known: keys.count >= 0 ? list(true) : []
    readonly property var fresh: keys.count >= 0 ? list(false) : []
    readonly property var device: known.find(d => d.address === picked) || known.find(d => d.connected) || known[0] || null
    readonly property string deviceAddress: device ? device.address : ""
    onDeviceAddressChanged: sure = false
    property bool sure: false           // "Forget" was pressed: the question stands in its place
    // in the order they had when the menu opened
    function list(paired) {
        const out = []
        for (let i = 0; i < keys.count; i++) { const d = bt.devices.find(d => d.address === keys.get(i).key); if (d && d.paired === paired) out.push(d) }
        return out
    }
    function said(d) { return d.busy ? I18n.tr("Connecting…") : d.connected ? I18n.tr("Connected") : d.paired ? I18n.tr("Not connected") : "" }

    property Component hero: bt.available ? picture : null
    Component {
        id: picture
        Item {
            implicitHeight: 282
            function play() { portrait.play() }
            readonly property bool shown: root.bt.powered && root.device !== null
            readonly property var d: root.device || ({ address: "", name: "", icon: "", paired: false, connected: false, busy: false, battery: null })
            readonly property bool charged: d.battery !== null && d.battery !== undefined
            GrainDevice {
                id: portrait
                x: 14; y: Theme.headH + 6; width: Math.round(parent.width * 0.52); height: 224; grain: 7
                offColor: Theme.plate
                kind: parent.shown ? parent.d.icon : ""; on: parent.shown && (parent.d.connected || parent.charged)
                charge: parent.charged ? parent.d.battery / 100 : 1
                onKindChanged: play()
            }
            Column {
                anchors { left: portrait.right; leftMargin: Theme.s3; right: parent.right; rightMargin: Theme.s3; verticalCenter: portrait.verticalCenter }
                spacing: Theme.s1
                Figure { visible: parent.parent.shown && parent.parent.charged; width: parent.width; height: Math.round(Theme.fHero * 1.6); weight: Font.ExtraBold; sample: "00"
                         text: String(parent.parent.d.battery || 0); color: parent.parent.charged && parent.parent.d.battery <= 15 ? Theme.redBright : Theme.inkBright }
                Text { visible: parent.parent.shown && parent.parent.charged; text: I18n.tr("% charge"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote; bottomPadding: Theme.s2 }
                Text { width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; textFormat: Text.PlainText
                       text: !root.bt.powered ? I18n.tr("Bluetooth is off") : root.device ? root.device.name || root.device.address : I18n.tr("No devices yet")
                       color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold }
                Text { width: parent.width; wrapMode: Text.Wrap; visible: text !== ""; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                       text: !root.bt.powered ? "" : root.device ? root.said(root.device) : I18n.tr("Put a device into pairing mode and search for it.") }
                Item { width: 1; height: Theme.s1 }
                TextButton {
                    width: Math.min(implicitWidth, parent.width)
                    text: !root.bt.powered ? I18n.tr("Turn on") : !root.device ? I18n.tr("Search") : root.device.busy ? I18n.tr("Cancel") : root.device.connected ? I18n.tr("Disconnect") : I18n.tr("Connect")
                    onClicked: {
                        if (!root.bt.powered) Bluetooth.setPowered(true)
                        else if (!root.device) Bluetooth.scan(true)
                        else if (root.device.busy || root.device.connected) Bluetooth.disconnect(root.device.address)
                        else Bluetooth.connectTo(root.device.address)
                    }
                }
            }
        }
    }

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

    // ---- the known devices
    SectionLabel { visible: tiles.visible; text: I18n.tr("Devices"); note: String(root.known.length).padStart(2, "0") }
    Grid {
        id: tiles
        visible: root.bt.powered && root.known.length > 0
        width: parent.width; spacing: Theme.s2
        columns: root.known.length < 3 ? 2 : Math.min(4, Math.max(3, Math.floor(width / 104)), root.known.length)
        Repeater {
            // by count: the state is told anew every two seconds, and the drawings must not start over each time
            model: root.known.length
            Tile {
                id: tile
                required property int index
                readonly property var d: root.known[index] || ({ address: "", name: "", icon: "", connected: false, battery: null })
                width: Math.floor((tiles.width - (tiles.columns - 1) * tiles.spacing) / tiles.columns); height: 112
                bare: true; title: d.name || d.address; chosen: d.address === root.deviceAddress
                Accessible.description: root.said(d)
                onClicked: root.picked = d.address
                GrainDevice { anchors.horizontalCenter: parent.horizontalCenter; y: 2; width: 72; height: 66; grain: 3; kind: tile.d.icon; on: tile.d.connected
                              charge: tile.d.battery !== null && tile.d.battery !== undefined ? tile.d.battery / 100 : 1 }
            }
        }
    }

    // ---- new ones, found by the search
    SectionLabel { visible: news.visible; text: I18n.tr("Found nearby"); note: root.fresh.length > 0 ? String(root.fresh.length).padStart(2, "0") : "" }
    Column {
        id: news
        visible: root.bt.powered && (root.fresh.length > 0 || root.bt.scanning)
        width: parent.width; spacing: 2
        MenuNote { visible: root.fresh.length === 0; icon: "bluetooth-active-symbolic"; text: I18n.tr("Looking for devices…") }
        Repeater {
            model: root.fresh.length
            MenuRow {
                id: row
                required property int index
                readonly property var d: root.fresh[index] || ({ address: "", name: "", icon: "", busy: false })
                text: d.name || d.address; trail: d.busy ? I18n.tr("Cancel") : I18n.tr("Connect"); sub: d.busy ? I18n.tr("Connecting…") : ""
                onClicked: { if (d.busy) { Bluetooth.disconnect(d.address); return } root.picked = d.address; Bluetooth.connectTo(d.address) }
                Icon { anchors.centerIn: parent; name: (row.d.icon || "network-bluetooth") + "-symbolic"; fallback: "network-bluetooth-symbolic"; size: 16; color: row.fg }
            }
        }
    }

    // ---- the chosen one's address, forgetting it, and the search
    Item {
        visible: root.bt.powered && !root.sure
        width: parent.width; height: 36
        Text { anchors { left: parent.left; right: last.left; rightMargin: Theme.s2; verticalCenter: parent.verticalCenter } elide: Text.ElideRight
               text: root.deviceAddress; color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
        Row {
            id: last
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            spacing: Theme.s2
            TextButton { visible: root.device !== null; text: I18n.tr("Forget…"); onClicked: { root.sure = true; Qt.callLater(keep.forceActiveFocus, Qt.TabFocusReason) } }
            TextButton { text: root.bt.scanning ? I18n.tr("Searching…") : I18n.tr("Find new"); on: root.bt.scanning; onClicked: Bluetooth.scan(!root.bt.scanning) }
        }
    }
    Column {
        visible: root.sure && root.device !== null
        width: parent.width; spacing: Theme.s2
        Text {
            width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
            text: I18n.tr("Forget {name}? It will have to be paired again.", { name: root.device ? root.device.name || root.device.address : "" })
            color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        }
        Row {
            anchors.right: parent.right; spacing: Theme.s2
            TextButton { id: keep; text: I18n.tr("Cancel"); onClicked: root.sure = false }
            TextButton { text: I18n.tr("Forget"); onClicked: { const a = root.deviceAddress; root.sure = false; root.picked = ""; Bluetooth.forget(a) } }
        }
    }
}
