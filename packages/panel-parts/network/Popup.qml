import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the network applet: quick switches on top (Wi-Fi itself is in the header), then what is connected
// and what is in reach. A row opens into its details; a network that needs a password asks for it there.
MenuColumn {
    id: root
    function opt(key, fallback) { return Config.get("panel-parts.network." + key, fallback) }
    readonly property var net: Network.state
    property string expanded: ""        // the key of the open row
    property string typed: ""           // the password being typed into it
    property bool reveal: false
    property bool secretShown: false    // the password under the QR code, only when asked for
    // the network being joined with a typed password: its row, with what was typed, stays until it is known how it went
    property var tried: null
    readonly property bool failed: tried !== null && net.error !== "" && net.error_ssid === tried.ssid
    readonly property bool joined: tried !== null && net.links.some(l => l.kind === "wifi" && l.name === tried.ssid && !l.connecting)
    function settle() { if (joined) { expanded = ""; typed = ""; tried = null } }
    onJoinedChanged: if (joined) Qt.callLater(settle)     // later: it changes what `joined` is read from
    // the row of the network being joined is already there, in the list below
    readonly property var links: net.links.filter(l => !(tried && l.connecting && l.kind === "wifi" && l.name === tried.ssid))
    // the failure is said beside the password, so not again on top
    readonly property bool errorInRow: { const n = byKey(expanded); return n !== null && n.kind === "wifi" && n.ssid === net.error_ssid }
    readonly property var hotspot: net.links.find(l => l.hotspot) || null
    readonly property var wifiLink: net.links.find(l => l.kind === "wifi") || null

    function open(key) { expanded = expanded === key ? "" : key; typed = ""; reveal = false }
    function byKey(key) { return net.networks.find(n => n.key === key) || (tried && tried.key === key ? tried : null) }
    function connect(n) {
        if (n.kind !== "wifi") { Network.activate(n.key); return }
        // a new protected network: ask for the password first
        if (n.security !== "" && !n.saved && !(expanded === n.key && typed !== "")) { if (expanded !== n.key) open(n.key); return }
        const secret = expanded === n.key ? typed : ""
        Network.connectTo(n.ssid, n.device, secret)
        if (secret !== "") tried = n
        else { tried = null; expanded = ""; typed = "" }
    }
    function rate(b) {
        return b < 1024 ? I18n.tr("{n} B/s", { n: Math.round(b) }) : b < 1048576 ? I18n.tr("{n} KiB/s", { n: (b / 1024).toFixed(1) })
             : I18n.tr("{n} MiB/s", { n: (b / 1048576).toFixed(1) })
    }

    // the list keeps its order while it is on the screen: a row must not move away from under the pointer
    readonly property var wanted: {
        const q = search.text.trim().toLowerCase()
        const found = net.networks.filter(n => q === "" || n.ssid.toLowerCase().indexOf(q) >= 0).map(n => n.key)
        if (tried && found.indexOf(tried.key) < 0) found.push(tried.key)
        return found
    }
    ListModel { id: keys }
    onWantedChanged: {
        for (let i = keys.count - 1; i >= 0; i--) if (wanted.indexOf(keys.get(i).key) < 0) keys.remove(i)
        const have = []
        for (let i = 0; i < keys.count; i++) have.push(keys.get(i).key)
        for (const k of wanted) if (have.indexOf(k) < 0) keys.append({ key: k })
    }

    component Detail: Row {
        property string name: ""
        property string value: ""
        visible: value !== ""
        width: parent ? parent.width : 0; spacing: 8
        Text { width: 110; text: parent.name; color: Theme.faint; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
        Text { width: parent.width - 118; text: parent.value; color: Theme.ink; elide: Text.ElideMiddle; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
    }
    // signal as four bars that fill up one after another, a small lock over a protected one
    component Bars: Item {
        property int signalStrength: 0
        property bool locked: false
        width: 24; height: 20
        anchors.centerIn: parent
        Row {
            anchors.bottom: parent.bottom; spacing: 2
            Repeater {
                model: 4
                Rectangle { required property int index; anchors.bottom: parent.bottom; width: 3; height: 5 + index * 4
                            color: signalStrength > index * 25 ? Theme.inkBright : Theme.line
                            Behavior on color { ColorAnimation { duration: Anim.change } } }
            }
        }
        Item {
            visible: parent.locked; x: 16; y: 10; width: 9; height: 10
            Rectangle { x: 2; width: 5; height: 6; color: "transparent"; border.width: 1; border.color: Theme.inkBright }     // own: a drawing of two sheets
            Rectangle { y: 4; width: 9; height: 6; color: Theme.inkBright; border.width: 1; border.color: Theme.paper }     // own: a drawing of two sheets
        }
    }
    component Kind: Icon {
        property string kind: ""
        anchors.centerIn: parent; size: 18
        name: kind === "vpn" ? "network-vpn-symbolic" : "network-wired-symbolic"
    }

    // ---- quick switches; Wi-Fi itself is in the header
    Item {
        width: parent.width; height: quick.height
        visible: root.net.available && (root.opt("airplane", true) || ap.visible || qr.visible)
        Flow {
            id: quick
            width: parent.width
            spacing: 6
            TextButton { visible: root.opt("airplane", true); text: I18n.tr("Airplane mode"); on: root.net.airplane; onClicked: Network.setAirplane(!root.net.airplane) }
            TextButton {
                id: ap; visible: root.opt("hotspot", true) && root.net.wifi
                text: I18n.tr("Hotspot"); on: root.hotspot !== null; enabled: root.net.wifi_enabled
                onClicked: Network.setHotspot(root.hotspot === null)
            }
            TextButton {
                id: qr; visible: root.wifiLink !== null; text: I18n.tr("Share by QR"); on: !!root.net.share
                onClicked: { root.secretShown = false; Network.share(root.net.share ? "" : root.wifiLink.name) }
            }
        }
    }

    // ---- the QR code: a phone's camera joins the network with it
    Column {
        visible: !!root.net.share
        width: parent.width; spacing: 6; topPadding: 6; bottomPadding: 6
        Cut {
            anchors.horizontalCenter: parent.horizontalCenter; width: 200; height: 200
            fill: "#ffffff"     // data: a camera reads black on white
            Canvas {
                anchors.fill: parent; anchors.margins: 14
                readonly property var rows: root.net.share ? root.net.share.qr : []
                onRowsChanged: requestPaint()
                onPaint: {
                    const c = getContext("2d")
                    c.reset(); c.fillStyle = "#000000"     // data: as above
                    const cell = width / Math.max(1, rows.length)
                    for (let y = 0; y < rows.length; y++)
                        for (let x = 0; x < rows.length; x++)
                            if (rows[y][x] === "1") c.fillRect(x * cell, y * cell, cell + 0.5, cell + 0.5)
                }
            }
        }
        Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; text: root.net.share ? root.net.share.ssid : ""; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
        TextButton {
            anchors.horizontalCenter: parent.horizontalCenter
            visible: !!root.net.share && root.net.share.password !== ""
            text: root.secretShown ? I18n.tr("Hide the password") : I18n.tr("Show the password")
            onClicked: root.secretShown = !root.secretShown
        }
        Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; visible: text !== ""; wrapMode: Text.WrapAnywhere; textFormat: Text.PlainText
               text: root.secretShown && root.net.share ? root.net.share.password : ""; color: Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fBody }
    }

    Text {
        visible: root.net.error !== "" && !root.errorInRow; x: 8; width: parent.width - 16; wrapMode: Text.Wrap; color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        text: root.net.error === "password" ? I18n.tr("Could not connect to {name}. Check the password.", { name: root.net.error_ssid })
                                            : I18n.tr("That did not work. Try again.")
    }
    MenuNote { visible: !root.net.available; icon: "network-offline-symbolic"; text: I18n.tr("NetworkManager is not running") }

    // ---- connected
    SectionLabel { visible: root.links.length > 0; text: I18n.tr("Connected"); note: String(root.links.length).padStart(2, "0") }
    Repeater {
        model: root.links.length
        ExpandRow {
            id: link
            required property int index
            readonly property var l: root.links[index] || ({ id: "", name: "", kind: "", rx: 0, tx: 0, signal: 0 })
            current: true
            title: l.name
            sub: l.connecting ? I18n.tr("Connecting…")
               : root.opt("speeds", true) ? "↓ " + root.rate(l.rx) + "   ↑ " + root.rate(l.tx) : (l.ip || "")
            action: I18n.tr("Disconnect")
            opened: root.expanded === l.id
            onAct: Network.disconnect(l.id)
            onExpand: root.open(l.id)
            lead: [
                Bars { visible: link.l.kind === "wifi"; signalStrength: link.l.hotspot ? 100 : link.l.signal; locked: link.l.security !== "" },
                Kind { visible: link.l.kind !== "wifi"; kind: link.l.kind }
            ]
            Detail { name: I18n.tr("IP address"); value: link.l.ip || "" }
            Detail { name: I18n.tr("Gateway"); value: link.l.gateway || "" }
            Detail { name: "DNS"; value: link.l.dns || "" }
            Detail { name: I18n.tr("MAC address"); value: link.l.mac || "" }
            Detail { name: I18n.tr("Speed"); value: link.l.speed > 0 ? I18n.tr("{n} Mbit/s", { n: link.l.speed }) : "" }
            Detail { name: I18n.tr("Security"); value: link.l.security || "" }
            Detail { name: I18n.tr("Device"); value: link.l.device || "" }
            TextButton {
                visible: link.l.hotspot === true; text: I18n.tr("Show the password")
                onClicked: { root.secretShown = !root.net.share; Network.share(root.net.share ? "" : link.l.name) }
            }
        }
    }

    // ---- in reach
    SectionLabel { visible: root.net.available && (root.net.wifi || root.net.networks.length > 0); text: I18n.tr("Available")
                   note: keys.count > 0 ? String(keys.count).padStart(2, "0") : "" }
    Field {
        id: search
        visible: root.net.wifi_enabled && (root.net.networks.length > 6 || text !== "")
        width: parent.width; placeholder: I18n.tr("Search")
    }
    MenuNote { visible: root.net.wifi && root.net.available && !root.net.wifi_enabled; icon: "network-wireless-offline-symbolic"; text: I18n.tr("Wi-Fi is off") }
    MenuNote { visible: root.net.wifi_enabled && keys.count === 0; icon: "network-wireless-acquiring-symbolic"
               text: search.text !== "" ? I18n.tr("Nothing found") : I18n.tr("Looking for networks…") }
    Repeater {
        model: keys
        ExpandRow {
            id: item
            required property string key
            readonly property var n: root.byKey(key) || ({ key: key, kind: "wifi", ssid: "", device: "", signal: 0, security: "", saved: false, band: "" })
            readonly property bool asks: n.security !== "" && !n.saved
            readonly property bool trying: root.tried !== null && root.tried.key === key
            readonly property string reason: n.kind !== "wifi" || root.net.error === "" || root.net.error_ssid !== n.ssid ? ""
                : root.net.error === "password" ? I18n.tr("Wrong password. Check it and try again.") : I18n.tr("Could not connect. Check the password and try again.")
            property bool sure: false           // "Forget" was pressed: the question stands in its place
            title: n.device ? n.ssid + " (" + n.device + ")" : n.ssid
            sub: trying && !root.failed ? I18n.tr("Connecting…")
                 : [n.saved ? I18n.tr("Saved") : "", n.kind === "wifi" ? (n.security || I18n.trc("network", "Open")) : "", n.band || ""].filter(t => !!t).join(" · ")
            action: I18n.tr("Connect")
            opened: root.expanded === key
            onAct: root.connect(n)
            onExpand: root.open(key)
            // a closed row keeps neither the password nor the question
            onOpenedChanged: if (!opened) { pass.text = ""; sure = false }
            lead: [
                Bars { visible: item.n.kind === "wifi"; signalStrength: item.n.signal; locked: item.n.security !== "" },
                Kind { visible: item.n.kind !== "wifi"; kind: item.n.kind }
            ]
            Row {
                visible: item.n.kind === "wifi" && (item.asks || item.trying || item.n.security !== "" && root.net.error_ssid === item.n.ssid)
                width: parent.width; spacing: 8; bottomPadding: 4
                Field {
                    id: pass
                    width: parent.width - show.width - 8; placeholder: I18n.tr("Password")
                    echoMode: root.reveal ? TextInput.Normal : TextInput.Password
                    onTextChanged: if (item.opened) root.typed = text
                    onAccepted: if (text !== "") root.connect(item.n)
                    onVisibleChanged: if (visible && item.opened) Qt.callLater(focusNow)
                    Connections {
                        target: item
                        function onOpenedChanged() { if (item.opened && pass.visible) Qt.callLater(pass.focusNow) }
                        function onReasonChanged() { if (item.reason !== "" && item.opened) { pass.focusNow(); pass.selectAll() } }
                    }
                }
                TextButton { id: show; text: root.reveal ? I18n.tr("Hide") : I18n.tr("Show"); onClicked: root.reveal = !root.reveal }
            }
            Text {
                visible: text !== ""; width: parent.width; wrapMode: Text.Wrap; bottomPadding: 4; text: item.reason
                color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
                Accessible.role: Accessible.AlertMessage; Accessible.name: text
            }
            Detail { visible: item.n.kind === "wifi"; name: I18n.tr("Signal"); value: item.n.signal + " %" }
            TextButton { visible: item.n.saved && !item.sure; text: I18n.tr("Forget"); onClicked: { item.sure = true; Qt.callLater(keep.forceActiveFocus, Qt.TabFocusReason) } }
            Column {
                visible: item.n.saved && item.sure
                width: parent.width; spacing: 6
                Text {
                    width: parent.width; wrapMode: Text.Wrap; textFormat: Text.PlainText
                    text: I18n.tr("Forget {name}? The password will have to be typed again.", { name: item.n.ssid })
                    color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
                }
                Row {
                    spacing: 6
                    TextButton { id: keep; text: I18n.tr("Cancel"); onClicked: item.sure = false }
                    TextButton { text: I18n.tr("Forget"); onClicked: { item.sure = false; Network.forget(item.n.ssid); root.expanded = "" } }
                }
            }
        }
    }
}
