import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The networks in reach as they are heard from here: the nearer to the middle, the stronger; 2.4 GHz to the left,
// 5 and 6 GHz to the right. The one in use is tied to this computer by a ray. A press on one asks for it: picked(key).
//     Radar { networks: Network.state.networks; link: wifiLink; onPicked: key => … }
Item {
    id: root
    property var networks: []
    property var link: null             // the Wi-Fi connection in use
    property bool on: true
    property string chosen: ""          // the key whose row lies open
    signal picked(string key)
    implicitHeight: 282
    readonly property point here: Qt.point(width / 2, height - 14)
    readonly property real reach: Math.min((width - 12) / 2.1, height - 14 - Theme.headH - 8)
    function far(signal) { return reach * (0.24 + (100 - Math.round(signal / 5) * 5) * 0.0074) }
    function spot(signal, angle) { return Qt.point(here.x + far(signal) * 1.05 * Math.sin(angle), here.y - far(signal) * Math.cos(angle)) }

    // the strongest of every name, the one in use among them; so many as have room
    readonly property var nets: {
        if (!on) return []
        const seen = {}
        for (const n of networks) if (n.kind === "wifi" && (!seen[n.ssid] || seen[n.ssid].signal < n.signal)) seen[n.ssid] = { key: n.key, name: n.ssid, signal: n.signal, band: n.band || "", used: false }
        if (link) seen[link.name] = { key: link.id, name: link.name, signal: link.signal, band: link.band || (seen[link.name] || {}).band || "", used: true }
        return Object.values(seen).sort((a, b) => b.used - a.used || b.signal - a.signal).slice(0, 12)
    }
    // Where each stands. A direction means nothing but its band, so it is chosen for the names not to run into each
    // other, and is kept as long as the menu is up: a network must not wander about.
    property var angles: ({})
    readonly property var places: {
        const put = [], out = []
        for (const n of nets) {
            const left = n.band.indexOf("2.4") === 0, half = Math.min(120, 8 * n.name.length + 8) / 2
            let best = angles[n.name]
            if (best === undefined || (best < 0) !== left && n.band !== "") {
                let most = Infinity
                let seed = 0
                for (const c of n.name) seed = (seed * 31 + c.charCodeAt(0)) % 97
                for (let i = 0; i < 14; i++) {
                    const a = (left ? -1 : 1) * (0.2 + ((i * 5 + seed) % 14) * 0.076), p = spot(n.signal, a)
                    let bad = Math.max(0, p.x + half - width + 8) + Math.max(0, half + 8 - p.x) + (p.y > here.y - 34 ? 60 : 0)
                    for (const q of put) {
                        bad += Math.max(0, 120 - Math.hypot(p.x - q.x, p.y - q.y)) * 0.6
                        const dx = half + q.half + 6 - Math.abs(p.x - q.x), dy = 38 - Math.abs(p.y - q.y)
                        if (dx > 0 && dy > 0) bad += Math.min(dx, dy) * 4
                    }
                    if (bad < most) { most = bad; best = a }
                }
                angles[n.name] = best
            }
            const p = spot(n.signal, best)
            // no room for the name: the mark alone, its name shows under the pointer
            const crowded = put.some(q => q.named && half + q.half + 2 > Math.abs(p.x - q.x) && Math.abs(p.y - q.y) < 17)
            put.push({ x: p.x, y: p.y, half: half, named: !crowded })
            out.push(Object.assign({ x: p.x, y: p.y, named: !crowded }, n))
        }
        return out
    }

    function play() { dust.play(); if (Anim.on && !Anim.less) sweep.restart() }
    property real grown: 1
    NumberAnimation { id: sweep; target: root; property: "grown"; from: 0; to: 1; duration: Anim.ms(700); easing.type: Easing.OutCubic }

    Grain {
        id: dust
        anchors { fill: parent; margins: Theme.border; topMargin: Theme.headH - 10 }
        grain: 9; color: Theme.plate
        readonly property string marks: root.places.map(p => Math.round(p.x) + "," + Math.round(p.y)).join(" ")
        of: marks + root.width
        cell: (x, y, w, h) => {
            const px = x + dust.x, py = y + dust.y, d = Math.hypot((px - root.here.x) / 1.05, py - root.here.y)
            if (d > root.reach || py > root.here.y) return null
            let near = 0
            for (const p of root.places) near = Math.max(near, 1 - Math.hypot(px - p.x, py - p.y) / 58)
            return [0.7 + 2.8 * near, 0, d / root.reach]
        }
    }
    Canvas {
        id: arcs
        anchors.fill: parent
        readonly property var watched: [Theme.plate, Theme.inkBright, root.places, root.grown]
        onWatchedChanged: requestPaint()
        onPaint: {
            const c = getContext("2d")
            c.reset(); c.lineWidth = 1; c.strokeStyle = Theme.plate
            for (let i = 1; i <= 4; i++) {
                const r = root.reach * i / 4 * root.grown
                c.beginPath()
                for (let k = 0; k <= 60; k++) { const a = -Math.PI / 2 + k * Math.PI / 60, x = root.here.x + r * 1.05 * Math.sin(a), y = root.here.y - r * Math.cos(a); if (k) c.lineTo(x, y); else c.moveTo(x, y) }
                c.stroke()
            }
            const used = root.places.find(p => p.used)
            if (!used) return
            c.strokeStyle = Theme.inkBright; c.lineWidth = 1.5
            c.beginPath(); c.moveTo(root.here.x, root.here.y); c.lineTo(root.here.x + (used.x - root.here.x) * root.grown, root.here.y + (used.y - root.here.y) * root.grown); c.stroke()
        }
    }
    component Gem: Item {
        property real size: 9
        property color color: Theme.inkBright
        width: size; height: size
        Rectangle { anchors.centerIn: parent; width: parent.size * (Theme.cutCorners ? 0.94 : 1); height: width; radius: Theme.cutCorners ? 0 : width / 2; rotation: Theme.cutCorners ? 45 : 0; color: parent.color
                    Behavior on color { ColorAnimation { duration: Anim.fast } } }     // own: a mark on a map
    }
    Gem { x: root.here.x - size / 2; y: root.here.y - size / 2; size: 10 }
    component Band: Text { anchors { bottom: parent.bottom; bottomMargin: Theme.s1 + 2 } color: Theme.faint; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
    Band { visible: root.on; x: Theme.s3; text: I18n.tr("2.4 GHz") }
    Band { visible: root.on; anchors.right: parent.right; anchors.rightMargin: Theme.s3; text: I18n.tr("5 GHz") }

    Repeater {
        model: root.places.length
        Item {
            id: net
            required property int index
            readonly property var p: root.places[index] || ({ key: "", name: "", x: 0, y: 0, signal: 0, used: false, named: false })
            readonly property bool lively: hit.hovered || hit.activeFocus || root.chosen === p.key
            x: p.x; y: p.y; z: lively ? 1 : 0
            opacity: Math.min(1, root.grown * 1.4)
            Behavior on x { enabled: Anim.on; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
            Behavior on y { enabled: Anim.on; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
            Gem { x: -size / 2; y: -size / 2; size: net.p.used ? 13 : 9; color: net.p.used || net.lively ? Theme.inkBright : Theme.faint }
            Rectangle {
                visible: net.p.named || net.lively
                width: label.width + 6; height: label.implicitHeight; color: Theme.well; opacity: 0.85     // own: keeps the grain away from the name
                x: Math.max(4 - net.p.x, Math.min(root.width - 4 - width - net.p.x, -width / 2)); y: 10
            }
            Text {
                id: label
                visible: net.p.named || net.lively
                width: Math.min(implicitWidth, 120); elide: Text.ElideRight; textFormat: Text.PlainText; text: net.p.name
                x: Math.max(7 - net.p.x, Math.min(root.width - 7 - width - net.p.x, -width / 2)); y: 10
                color: net.p.used || net.lively ? Theme.inkBright : Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote; font.weight: net.p.used ? Font.DemiBold : Font.Normal
            }
            HitArea { id: hit; x: -Math.max(20, label.width / 2); y: -15; width: -2 * x; height: 42; name: net.p.name; tip: net.p.name + " · " + net.p.signal + " %"
                      description: net.p.signal + " %"; onClicked: root.picked(net.p.key) }
        }
    }
}
