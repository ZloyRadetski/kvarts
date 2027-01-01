import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Each habit is a row of its last days; a click marks a day. The number is how many days in a row it has held:
// today does not break it until it is over.
//
// The marks are kept by an id of the habit, so a habit that is renamed in the settings keeps them, and one that is
// removed and added again finds them. Kept: days { id: { "2026-12-21": 1 } }, habitIds { profile: [{ id, name }] }
// (the list each profile had last: by it a new name in an old place is a rename), gone { name: id }, serial. `marks`
// (by name) is how it was kept before: read once, left in the file.
Item {
    id: root
    readonly property int cols: 16
    readonly property int rows: 9
    readonly property int minCols: 12
    readonly property int minRows: 5
    readonly property bool front: true
    readonly property bool freeResize: true
    property bool covered: false
    property var cfg: ({})
    // drawn for a preset's picture: it asks the system for nothing and shows made-up content
    readonly property bool preview: !!parent && parent.preview === true
    property var store: null
    // what a preset's picture shows in the place of what is kept
    readonly property var sample: {
        if (!preview) return ({ days: {} })
        const days = {}
        for (let h = 1; h <= 12; h++) {
            days["h" + h] = {}
            for (let back = 0; back < 28; back++) if ((back * 7 + h * 3) % 5 < 3) days["h" + h][Qt.formatDate(new Date(Date.now() - back * 86400000), "yyyy-MM-dd")] = 1
        }
        return { days: days }
    }
    property var marks: ({})                      // id -> { "2026-12-21": 1 }
    property var ids: []                          // the id of each habit, in the order of the list
    property date today: new Date()
    readonly property bool sketch: cfg.habits === undefined || preview && cfg.habits.length === 0      // in the drawer: something to look at
    readonly property var habits: sketch ? [I18n.tr("Sport"), I18n.tr("Reading"), I18n.tr("Walk")] : cfg.habits
    readonly property int span: Math.max(7, Math.min(28, Math.floor((width * 0.62) / 20)))
    onStoreChanged: take()
    onHabitsChanged: take()
    Connections { target: root.store; ignoreUnknownSignals: true; function onReread() { root.take() } }
    function take() {
        if (!store || sketch || !habits) return
        const d = store.data, days = Object.assign({}, d.days || {}), gone = Object.assign({}, d.gone || {})
        let serial = d.serial || 0
        if (!d.days)
            for (const name of Object.keys(d.marks || {})) { const id = "h" + ++serial; days[id] = d.marks[name]; gone[name] = id }
        const all = Object.assign({}, d.habitIds || {}), prev = all[Config.profile] || [], used = {}
        const names = habits.map(String), out = names.map(() => "")
        const use = (i, id) => { out[i] = id; used[id] = true }
        // the same name in the same list
        names.forEach((n, i) => { const e = prev.find(e => e.name === n && !used[e.id]); if (e) use(i, e.id) })
        names.forEach((n, i) => {
            if (out[i]) return
            const e = prev[i], renamed = e && !used[e.id] && prev.length === names.length
            if (renamed && days[e.id]) return use(i, e.id)
            // a name seen before: removed once, or in the list of another profile
            let id = gone[n]
            if (!id) for (const list of Object.values(all)) { const o = list.find(o => o.name === n); if (o) { id = o.id; break } }
            if (id && !used[id]) use(i, id)
            else use(i, renamed ? e.id : "h" + ++serial)
        })
        for (const e of prev) if (!used[e.id] && days[e.id]) gone[e.name] = e.id
        for (const n of names) delete gone[n]
        all[Config.profile] = names.map((n, i) => ({ id: out[i], name: n }))
        ids = out
        marks = days
        const next = { days: days, habitIds: all, gone: gone, serial: serial }
        if (Object.keys(next).some(k => JSON.stringify(next[k]) !== JSON.stringify(d[k]))) store.set(next)
    }
    Timer { interval: 60000; repeat: true; running: root.visible && !root.covered; triggeredOnStart: true; onTriggered: { const d = new Date(); if (d.getDate() !== root.today.getDate()) root.today = d } }

    function key(back) { return Qt.formatDate(new Date(today.getFullYear(), today.getMonth(), today.getDate() - back), "yyyy-MM-dd") }
    function has(i, back) {
        if (sketch) return (back * 7 + habits[i].length * 3) % 5 !== 0
        const own = marks[ids[i]]
        return !!(own && own[key(back)])
    }
    function streak(i) {
        let n = 0
        for (let back = has(i, 0) ? 0 : 1; back < 400 && has(i, back); back++) n++
        return n
    }
    function toggle(i, back) {
        const id = ids[i]
        if (!id) return
        const all = Object.assign({}, marks), own = Object.assign({}, all[id] || {}), k = key(back), old = key(400)
        if (own[k]) delete own[k]; else own[k] = 1
        for (const d of Object.keys(own)) if (d < old) delete own[d]
        all[id] = own
        marks = all
        if (store) store.set({ days: all })
    }

    WidgetCard {
        id: card
        anchors.fill: parent
        title: I18n.tr("Habits")
        note: { root.marks; root.ids; return root.habits.filter((h, i) => root.has(i, 0)).length + "/" + root.habits.length }
    }
    Column {
        id: list
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        Repeater {
            model: root.habits
            Item {
                id: row
                required property string modelData
                required property int index
                width: list.width; height: Math.min(Theme.rowH, list.height / Math.max(1, root.habits.length))
                Text {
                    anchors { left: parent.left; right: cells.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                    text: row.modelData; textFormat: Text.PlainText; elide: Text.ElideRight
                    color: { root.marks; root.ids; return root.has(row.index, 0) ? Theme.inkBright : Theme.dim }
                    font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
                CellGrid {
                    id: cells
                    // a day is 20 to the pointer, of which the square is 16
                    anchors { right: count.left; rightMargin: 10; verticalCenter: parent.verticalCenter; verticalCenterOffset: 2 }
                    width: count_ * 20 - gap; height: 20; gap: 4
                    readonly property int count_: root.span
                    count: root.span; columns: root.span; interactive: true
                    // the oldest first, today at the right end
                    levels: { root.marks; root.ids; root.today; return Array.from({ length: root.span }, (_, i) => root.has(row.index, root.span - 1 - i) ? 1 : 0) }
                    name: row.modelData
                    cellName: i => new Date(root.today.getFullYear(), root.today.getMonth(), root.today.getDate() - (root.span - 1 - i)).toLocaleDateString(Qt.locale(I18n.lang), "d MMMM")
                    onClicked: i => root.toggle(row.index, root.span - 1 - i)
                    Rectangle {     // own: the mark of today
                        x: (root.span - 1) * 20 - 2; y: -2; width: 20; height: 20
                        color: "transparent"; border.width: 1; border.color: Theme.red
                    }
                }
                Text {
                    id: count
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    width: 26; horizontalAlignment: Text.AlignRight
                    text: { root.marks; root.ids; root.today; return root.streak(row.index) }
                    color: text === "0" ? Theme.faint : Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fBody
                }
            }
        }
    }
    Text {
        anchors.centerIn: list; width: list.width; visible: root.habits.length === 0
        horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
        text: I18n.tr("Add habits in the widget's settings"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
    }
}
