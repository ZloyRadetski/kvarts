import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The shortcut sheet (`shortcuts` slot, popup "shortcuts", Super+.): what the keys do right now, in columns, with search.
// It is for reading: nothing on it runs, and the way to change a key is one button to the Settings page.
PanelWindow {
    id: win
    readonly property bool open: Shell.isOpen("shortcuts")
    visible: open || fx.active
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kvarts-shortcuts"
    WlrLayershell.keyboardFocus: open ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: Theme.scrim(Config.get("shortcuts.kvarts.dim", 45) / 100 * fx.p)

    property string query: ""
    function close() { Shell.close("shortcuts") }
    onOpenChanged: if (open) {
        find.text = ""; query = ""; list.contentY = 0
        Shortcuts.refresh()
        find.focusNow()
    }

    // every word typed has to be in the action or on one of its keys: "window", "super shift", "Super+E"
    readonly property var found: {
        const other = { win: "super", meta: "super", "⊞": "super", del: "del", delete: "del", escape: "esc", control: "ctrl" }
        const words = query.toLowerCase().split(/[\s+]+/).filter(w => w !== "").map(w => other[w] || w)
        if (!words.length) return Shortcuts.groups
        const hit = (item, group) => {
            const text = (item.title + " " + group.title).toLowerCase()
            return item.keys.some(k => {
                const caps = names.words(k).map(c => c.toLowerCase())
                // a letter is a key by itself, or the beginning of a word in the name of the action
                return words.every(w => caps.some(c => w.length > 1 ? c.startsWith(w) : c === w) || (w.length > 1 ? text.includes(w) : (" " + text).includes(" " + w)))
            })
        }
        return Shortcuts.groups.map(g => ({ title: g.title, items: g.items.filter(i => hit(i, g)) })).filter(g => g.items.length)
    }
    KeyCaps { id: names; visible: false }

    // "Program 1 … 9" with Super+1 … Super+9 is one thing to remember, not nine
    function fold(items) {
        const part = i => {
            const t = i.title.match(/^(\D*)(\d+)(\D*)$/)
            if (!t) return null
            const keys = i.keys.map(k => k.endsWith(t[2]) ? k.slice(0, -t[2].length) : null)
            return keys.some(k => k === null || /\d$/.test(k)) ? null
                : { like: [t[1], t[3], ...keys.slice().sort()].join("\n"), n: Number(t[2]), before: t[1], after: t[3], keys }
        }
        const out = []
        for (let i = 0; i < items.length; i++) {
            const first = part(items[i])
            let end = i
            while (first && end + 1 < items.length) {
                const next = part(items[end + 1])
                if (!next || next.like !== first.like || next.n !== first.n + end + 1 - i) break
                end++
            }
            if (end - i < 2) { out.push(items[i]); continue }
            const range = first.n + "…" + (first.n + end - i)
            out.push({ title: first.before + range + first.after, keys: first.keys.map(k => k + range) })
            i = end
        }
        return out
    }

    // The groups in their order, poured into columns of about the same height; read down, then across. A long group
    // goes on in the next column under its own name again, never with fewer than three rows on either side.
    readonly property int columns: Math.max(1, Math.min(3, Math.floor((sheet.width - Theme.s4) / (330 * Theme.fBody / 13))))
    readonly property var laid: {
        if (!win.visible) return []
        const groups = found.map(g => ({ title: g.title, items: fold(g.items) }))
        const tall = i => Math.max(i.keys.length, i.title.length > 30 ? 1.4 : 1)
        const pour = max => {
            const cols = [[]]
            let h = 0
            const next = () => { cols.push([]); h = 0 }
            for (const g of groups) {
                let part = [], left = g.items.length
                if (h > 0 && h + 2 + g.items.slice(0, 3).reduce((n, i) => n + tall(i), 0) > max) next()
                h += 2
                for (const i of g.items) {
                    if (h + tall(i) > max && part.length >= 3 && left >= 3) {
                        cols[cols.length - 1].push({ title: g.title, items: part })
                        part = []; next(); h = 2
                    }
                    part.push(i); h += tall(i); left--
                }
                cols[cols.length - 1].push({ title: g.title, items: part })
            }
            return cols
        }
        let total = 8
        for (const g of groups) { total += 2; for (const i of g.items) total += tall(i) }
        let lo = 8, hi = Math.max(8, Math.ceil(total))
        while (lo < hi) {
            const mid = (lo + hi) >> 1
            if (pour(mid).length > columns) lo = mid + 1
            else hi = mid
        }
        return pour(lo)
    }

    Fx { id: fx; target: sheet; event: "launcher"; shown: win.open }

    MouseArea { anchors.fill: parent; onClicked: win.close() }

    Surface {
        material: "popup"
        id: sheet
        anchors.centerIn: parent
        width: Math.min(1160, win.width - 2 * Theme.s5)
        // as tall as the whole list: it keeps its size while the search makes the list shorter, and before the first list
        // comes it takes all the height there is
        property real full: win.height
        height: Math.min(win.height - 2 * Theme.s5, head.height + foot.height + full + 2 * Theme.s4 + 2 * Theme.s3)
        Accessible.role: Accessible.Dialog
        Accessible.name: title.text

        MouseArea { anchors.fill: parent }

        Keys.onEscapePressed: { if (win.query !== "") { find.text = ""; win.query = ""; find.focusNow() } else win.close() }
        Keys.onPressed: e => {
            const page = list.height - Theme.s5
            const by = { [Qt.Key_Down]: Theme.s5, [Qt.Key_Up]: -Theme.s5, [Qt.Key_PageDown]: page, [Qt.Key_PageUp]: -page }[e.key]
            if (by === undefined) return
            e.accepted = true
            list.contentY = Math.max(0, Math.min(list.contentHeight - list.height, list.contentY + by))
        }

        Item {
            id: head
            anchors { top: parent.top; left: parent.left; right: parent.right; margins: Theme.s4 }
            height: Math.max(title.implicitHeight, find.implicitHeight)
            Text {
                id: title
                anchors { left: parent.left; right: find.left; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
                text: I18n.tr("Keyboard shortcuts"); elide: Text.ElideRight
                color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fTitle; font.weight: Font.Bold
            }
            Field {
                id: find
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                width: Math.min(300, parent.width / 2)
                icon: "find"; clearable: true
                placeholder: I18n.tr("Action or key")
                onEdited: { win.query = text; list.contentY = 0 }
            }
        }

        Flickable {
            id: list
            anchors { top: head.bottom; topMargin: Theme.s3; left: parent.left; leftMargin: Theme.s4; right: parent.right; rightMargin: Theme.s4; bottom: foot.top; bottomMargin: Theme.s3 }
            contentWidth: width; contentHeight: cols.implicitHeight
            clip: true; boundsBehavior: Flickable.StopAtBounds
            Row {
                id: cols
                spacing: Theme.s4
                onImplicitHeightChanged: if (win.query === "" && Shortcuts.known) sheet.full = implicitHeight
                Repeater {
                    model: win.laid
                    Column {
                        id: column
                        required property var modelData
                        width: (list.width - (win.columns - 1) * cols.spacing) / win.columns
                        spacing: Theme.s3
                        Repeater {
                            model: column.modelData
                            Column {
                                id: group
                                required property var modelData
                                width: column.width
                                SectionLabel { text: group.modelData.title }
                                Repeater {
                                    model: group.modelData.items
                                    Item {
                                        id: row
                                        required property var modelData
                                        width: group.width; height: Math.max(name.implicitHeight, keys.implicitHeight) + Theme.s2
                                        Accessible.role: Accessible.StaticText
                                        Accessible.name: modelData.title + ": " + modelData.keys.map(k => names.words(k).join(" + ")).join(", ")
                                        HoverHandler { id: over }
                                        Text {
                                            id: name
                                            anchors { left: parent.left; right: keys.left; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
                                            text: row.modelData.title; textFormat: Text.PlainText
                                            wrapMode: Text.Wrap; maximumLineCount: 3; elide: Text.ElideRight
                                            color: over.hovered ? Theme.inkBright : Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                                        }
                                        Column {
                                            id: keys
                                            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                                            spacing: Theme.s1
                                            Repeater {
                                                model: row.modelData.keys
                                                KeyCaps { required property string modelData; anchors.right: parent.right; keys: modelData; bright: over.hovered }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // how much of the list is seen, only when not all of it is
        Rectangle {
            visible: list.contentHeight > list.height + 1
            anchors { right: parent.right; rightMargin: Theme.s2 }
            y: list.y + list.visibleArea.yPosition * list.height
            width: 2; height: list.visibleArea.heightRatio * list.height
            color: Theme.plate
        }

        Text {
            anchors.centerIn: list
            visible: Shortcuts.known && win.found.length === 0
            width: Math.min(implicitWidth, list.width); elide: Text.ElideRight
            text: win.query === "" ? I18n.tr("No shortcuts are set") : I18n.tr("No shortcut for “{q}”", { q: win.query }); textFormat: Text.PlainText
            color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fRow
        }

        Item {
            id: foot
            anchors { bottom: parent.bottom; left: parent.left; right: parent.right; margins: Theme.s4 }
            height: change.implicitHeight
            Text {
                anchors { left: parent.left; right: change.left; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
                text: I18n.tr("Esc closes the sheet"); elide: Text.ElideRight
                color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
            }
            TextButton {
                id: change
                anchors.right: parent.right
                text: I18n.tr("Change shortcuts…")
                onClicked: { win.close(); Shell.openSettings("shortcuts") }
            }
        }
    }
}
