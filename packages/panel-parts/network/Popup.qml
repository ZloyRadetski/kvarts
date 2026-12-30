import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the network applet (the Wi-Fi switch is in the header). Its picture is a radar of what is in reach; below
// it the connection in use with its speed, the others, the list, and the quick switches.
// A row opens into its details; a network that needs a password asks for it there. A mark on the radar opens its row.
MenuColumn {
    id: root
    spacing: 8
    property Component hero: net.available && net.wifi ? picture : null
    Component {
        id: picture
        Item {
            implicitHeight: radar.implicitHeight
            function play() { radar.play() }
            Radar {
                id: radar
                visible: !root.net.share; anchors.fill: parent
                networks: root.net.networks; link: root.wifiLink && !root.wifiLink.hotspot ? root.wifiLink : null; on: root.net.wifi_enabled; chosen: root.expanded
                onPicked: key => root.show(key)
            }
            MenuNote { visible: !root.net.share && !root.net.wifi_enabled; anchors.centerIn: parent; icon: "network-wireless-offline-symbolic"; text: I18n.tr("Wi-Fi is off") }
            Loader { active: !!root.net.share; anchors { fill: parent; topMargin: Theme.headH } sourceComponent: code }
        }
    }
    // the row of a network opens, and is brought into sight
    function show(key) {
        if (link && key === link.id) { expanded = key; return }
        if (expanded !== key) open(key)
        search.text = ""
        for (let i = 0; i < rows.count; i++) { const r = rows.itemAt(i); if (r && r.key === key) { Qt.callLater(r.reach); return } }
    }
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
    // the one the internet goes through: the menu speaks of it first, the others follow as rows
    readonly property var link: links.find(l => l.kind === "wired") || links.find(l => l.kind === "wifi") || links[0] || null
    readonly property var others: links.filter(l => l !== link)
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
    function bandName(b) { return b === "2.4 GHz" ? I18n.tr("2.4 GHz") : b === "5 GHz" ? I18n.tr("5 GHz") : b || "" }
    function rate(b) {
        return b < 1024 ? I18n.tr("{n} B/s", { n: Math.round(b) }) : b < 1048576 ? I18n.tr("{n} KiB/s", { n: (b / 1024).toFixed(1) })
             : I18n.tr("{n} MiB/s", { n: (b / 1048576).toFixed(1) })
    }

    // the speeds of the last minute and a half
    property var down: []
    property var up: []
    readonly property string linkId: link ? link.id : ""
    onLinkIdChanged: { down = []; up = [] }
    onNetChanged: if (link && opt("speeds", true)) { down = down.concat(link.rx).slice(-48); up = up.concat(link.tx).slice(-48) }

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

    Text {
        visible: root.net.error !== "" && !root.errorInRow; x: 8; width: parent.width - 16; wrapMode: Text.Wrap; color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        text: root.net.error === "password" ? I18n.tr("Could not connect to {name}. Check the password.", { name: root.net.error_ssid })
                                            : I18n.tr("That did not work. Try again.")
    }
    MenuNote { visible: !root.net.available; icon: "network-offline-symbolic"; text: I18n.tr("NetworkManager is not running") }

    // ---- the connection in use
    component Facts: Column {
        id: facts
        property var l: ({})
        spacing: 4
        Detail { name: I18n.tr("IP address"); value: facts.l.ip || "" }
        Detail { name: I18n.tr("Gateway"); value: facts.l.gateway || "" }
        Detail { name: "DNS"; value: facts.l.dns || "" }
        Detail { name: I18n.tr("MAC address"); value: facts.l.mac || "" }
        Detail { name: I18n.tr("Speed"); value: facts.l.speed > 0 ? I18n.tr("{n} Mbit/s", { n: facts.l.speed }) : "" }
        Detail { name: I18n.tr("Security"); value: facts.l.security || "" }
        Detail { name: I18n.tr("Device"); value: facts.l.device || "" }
    }
    Column {
        id: main
        visible: root.link !== null
        width: parent.width; spacing: Theme.s3
        readonly property var l: root.link || ({ id: "", name: "", kind: "", rx: 0, tx: 0, signal: 0 })
        readonly property bool opened: root.expanded === l.id
        Item {
            width: parent.width; height: Math.max(says.implicitHeight, Theme.ctlH)
            Column {
                id: says
                anchors { left: parent.left; right: acts.left; rightMargin: Theme.s2; verticalCenter: parent.verticalCenter }
                spacing: 2
                Text { width: parent.width; elide: Text.ElideRight; text: main.l.name; textFormat: Text.PlainText; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold }
                Text { width: parent.width; elide: Text.ElideRight; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
                       text: main.l.connecting ? I18n.tr("Connecting…")
                             : [I18n.tr("Connected"), main.l.kind === "wifi" ? main.l.security : "", main.l.kind === "wifi" && !main.l.hotspot ? I18n.tr("signal {n} %", { n: main.l.signal })
                                : main.l.speed > 0 ? I18n.tr("{n} Mbit/s", { n: main.l.speed }) : ""].filter(t => !!t).join(" · ") }
            }
            Row {
                id: acts
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                spacing: Theme.s1
                GlyphButton { quiet: true; icon: main.opened ? "pan-up" : "pan-down"; on: main.opened; tip: I18n.tr("Details"); onClicked: root.open(main.l.id) }
                TextButton { text: I18n.tr("Disconnect"); onClicked: Network.disconnect(main.l.id) }
            }
        }
        Facts { visible: main.opened; width: parent.width; l: main.l }
        Row {
            visible: root.opt("speeds", true) && !main.l.connecting
            width: parent.width; spacing: Theme.s3
            component Speed: Column {
                id: speed
                property string name: ""
                property real now: 0
                property var past: []
                width: (parent.width - Theme.s3) / 2; spacing: Theme.s2
                Item {
                    width: parent.width; height: value.implicitHeight
                    Text { anchors.baseline: value.baseline; width: parent.width - value.width - 6; elide: Text.ElideRight; text: speed.name; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                    Text { id: value; anchors.right: parent.right; text: root.rate(speed.now); color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
                }
                SpeedGraph { bare: true; width: parent.width; height: 60; maxPoints: 48; samples: speed.past }
            }
            Speed { name: I18n.tr("Download"); now: main.l.rx || 0; past: root.down }
            Speed { name: I18n.tr("Upload"); now: main.l.tx || 0; past: root.up }
        }
    }
    SectionLabel { visible: root.others.length > 0; text: I18n.tr("Connected as well"); note: String(root.others.length).padStart(2, "0") }
    Repeater {
        model: root.others.length
        ExpandRow {
            id: link
            required property int index
            readonly property var l: root.others[index] || ({ id: "", name: "", kind: "", rx: 0, tx: 0, signal: 0 })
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
            Facts { width: parent.width; l: link.l }
            TextButton {
                visible: link.l.hotspot === true; text: I18n.tr("Show the password")
                onClicked: { root.secretShown = !root.net.share; Network.share(root.net.share ? "" : link.l.name) }
            }
        }
    }

    // ---- in reach
    SectionLabel { visible: root.net.available && (root.net.wifi_enabled || root.net.networks.length > 0); text: I18n.tr("Available")
                   note: keys.count > 0 ? String(keys.count).padStart(2, "0") : "" }
    Field {
        id: search
        visible: root.net.wifi_enabled && (root.net.networks.length > 6 || text !== "")
        width: parent.width; placeholder: I18n.tr("Search")
    }
    MenuNote { visible: root.net.wifi_enabled && keys.count === 0; icon: "network-wireless-acquiring-symbolic"
               text: search.text !== "" ? I18n.tr("Nothing found") : I18n.tr("Looking for networks…") }
    Repeater {
        id: rows
        model: keys
        ExpandRow {
            id: item
            required property string key
            readonly property var n: root.byKey(key) || ({ key: key, kind: "wifi", ssid: "", device: "", signal: 0, security: "", saved: false, band: "" })
            readonly property bool asks: n.security !== "" && !n.saved
            readonly property bool trying: root.tried !== null && root.tried.key === key
            readonly property string reason: n.kind !== "wifi" || root.net.error === "" || root.net.error_ssid !== n.ssid ? ""
                : root.net.error === "password" ? I18n.tr("Wrong password. Check it and try again.") : I18n.tr("Could not connect. Check the password and try again.")
            function reach() { if (!pass.visible) forceActiveFocus() }      // the field for the password takes the focus itself
            activeFocusOnTab: false
            property bool sure: false           // "Forget" was pressed: the question stands in its place
            title: n.device ? n.ssid + " (" + n.device + ")" : n.ssid
            sub: trying && !root.failed ? I18n.tr("Connecting…")
                 : [n.saved ? I18n.tr("Saved") : "", n.kind === "wifi" ? (n.security || I18n.trc("network", "Open")) : "", bandName(n.band)].filter(t => !!t).join(" · ")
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

    // ---- quick switches; Wi-Fi itself is in the header
    Item { width: 1; height: Theme.s1; visible: quick.visible }
    Item {
        id: quick
        width: parent.width; height: 36
        readonly property int shown: (plane.wanted ? 1 : 0) + (ap.wanted ? 1 : 0) + (qr.wanted ? 1 : 0)
        visible: root.net.available && shown > 0
        component Quick: TextButton { property bool wanted: true; visible: wanted; width: (quick.width - (quick.shown - 1) * Theme.s2) / Math.max(1, quick.shown); height: 36 }
        Row {
            spacing: Theme.s2
            Quick { id: plane; wanted: root.opt("airplane", true); sign: "airplane-mode-symbolic"; text: I18n.trc("button", "Airplane"); on: root.net.airplane; onClicked: Network.setAirplane(!root.net.airplane) }
            Quick { id: ap; wanted: root.opt("hotspot", true) && root.net.wifi; sign: "network-wireless-hotspot-symbolic"; text: I18n.trc("button", "Hotspot"); on: root.hotspot !== null
                    enabled: root.net.wifi_enabled; onClicked: Network.setHotspot(root.hotspot === null) }
            Quick { id: qr; wanted: root.wifiLink !== null; sign: "view-barcode-qr-symbolic"; text: I18n.tr("QR code"); on: !!root.net.share
                    onClicked: { root.secretShown = false; Network.share(root.net.share ? "" : root.wifiLink.name) } }
        }
    }

    // ---- the QR code: a phone's camera joins the network with it. It takes the place of the radar
    Component {
        id: code
        Item {
            id: sheet
            readonly property var share: root.net.share || ({ ssid: "", password: "", qr: [] })
            Cut {
                id: plate
                x: Theme.s3 + Theme.s1; anchors.verticalCenter: parent.verticalCenter; width: Math.min(204, parent.height - Theme.s3); height: width
                fill: "#ffffff"     // data: a camera reads black on white
                Canvas {
                    anchors.fill: parent; anchors.margins: 14
                    readonly property var rows: sheet.share.qr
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
            Column {
                anchors { left: plate.right; leftMargin: Theme.s3; right: parent.right; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
                spacing: Theme.s2
                Text { width: parent.width; wrapMode: Text.Wrap; maximumLineCount: 2; elide: Text.ElideRight; textFormat: Text.PlainText; text: sheet.share.ssid; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold }
                Text { width: parent.width; wrapMode: Text.Wrap; text: I18n.tr("Point the camera of a phone at the code"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                Text { width: parent.width; visible: text !== ""; wrapMode: Text.WrapAnywhere; textFormat: Text.PlainText
                       text: root.secretShown ? sheet.share.password : ""; color: Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fBody }
                TextButton { visible: sheet.share.password !== ""; text: root.secretShown ? I18n.tr("Hide the password") : I18n.tr("Show the password"); onClicked: root.secretShown = !root.secretShown }
                TextButton { text: I18n.tr("Done"); onClicked: Network.share("") }
            }
        }
    }
}
