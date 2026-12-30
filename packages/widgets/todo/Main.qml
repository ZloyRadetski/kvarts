import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A list of things to do: type one and press Enter; click it when it is done.
Item {
    id: root
    readonly property int cols: 12
    readonly property int rows: 12
    readonly property int minCols: 9
    readonly property int minRows: 6
    readonly property bool front: true
    readonly property bool freeResize: true
    property var store: null
    // what a preset's picture shows in the place of what is kept
    readonly property var sample: ({ tasks: [{ t: I18n.tr("Water the plants"), done: true }, { t: I18n.tr("Answer the letter"), done: false }, { t: I18n.tr("Book the tickets"), done: false }] })

    property var tasks: []
    readonly property int done: tasks.filter(t => t.done).length
    onStoreChanged: take()
    Connections { target: root.store; ignoreUnknownSignals: true; function onReread() { root.take() } }
    function take() { if (store) tasks = store.data.tasks || [] }
    function keep(list) { tasks = list; if (store) store.set({ tasks: list }) }
    function add() {
        const t = field.text.trim()
        if (!t) return
        keep(tasks.concat([{ t: t, done: false }]))
        field.text = ""
        list.positionViewAtEnd()
    }
    // the list is replaced as a whole: the view keeps its place
    function change(f) { const y = list.contentY; keep(f(tasks.slice())); list.contentY = y; list.returnToBounds() }
    // what was taken off last, to put back where it was: [{ at, task }]
    property var taken: []
    function take_off(which, words) {
        const out = [], left = []
        tasks.forEach((t, i) => { if (which(t, i)) out.push({ at: i, task: t }); else left.push(t) })
        if (!out.length) return
        taken = out
        change(() => left)
        notice.say(words, I18n.tr("Undo"))
    }
    // those added since stay
    function undo() {
        change(l => { for (const r of taken) l.splice(Math.min(r.at, l.length), 0, r.task); return l })
        taken = []
    }

    WidgetCard { anchors.fill: parent }

    readonly property int pad: width < 240 ? 12 : 16
    SectionLabel {
        id: head
        x: root.pad; y: 9; width: root.width - 2 * root.pad; height: 30
        // a narrow one has no room for the name, the count and the button at once: the name goes first
        readonly property string count: root.tasks.length ? root.done + "/" + root.tasks.length : ""
        readonly property bool tight: action !== "" && width <= 250
        text: tight ? count : I18n.tr("To do")
        note: tight ? "" : count
        action: root.done > 0 ? I18n.tr("Clear done") : ""
        onActed: root.take_off(t => t.done, I18n.tr("Done tasks cleared"))
    }
    ListView {
        id: list
        anchors { left: parent.left; right: parent.right; top: head.bottom; bottom: field.top; leftMargin: root.pad; rightMargin: root.pad; topMargin: 4; bottomMargin: 6 }
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        model: root.tasks
        delegate: Item {
            id: row
            required property var modelData
            required property int index
            width: list.width; height: Math.max(26, label.implicitHeight + 8)
            HoverHandler { id: over }
            Cut {
                id: box
                anchors { left: parent.left; verticalCenter: parent.verticalCenter }
                width: 14; height: 14; size: Theme.rToggle
                fill: row.modelData.done ? Theme.accent : "transparent"
                line: row.modelData.done ? Theme.accent : over.hovered ? Theme.inkBright : Theme.dim
                Text { anchors.centerIn: parent; visible: row.modelData.done; text: "✓"; color: Theme.paper; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
            }
            Text {
                id: label
                anchors { left: box.right; leftMargin: 8; right: parent.right; rightMargin: 20; verticalCenter: parent.verticalCenter }
                text: row.modelData.t
                textFormat: Text.PlainText
                wrapMode: Text.Wrap
                color: row.modelData.done ? Theme.faint : Theme.inkBright
                font.family: Theme.fontUi; font.pixelSize: Theme.fBody; font.strikeout: row.modelData.done
            }
            HitArea {
                anchors { fill: parent; rightMargin: 22 }
                pointing: true
                name: row.modelData.t; role: Accessible.CheckBox; checkable: true; checked: row.modelData.done
                onClicked: root.change(l => { l[row.index] = { t: l[row.index].t, done: !l[row.index].done }; return l })
            }
            HitArea {
                id: cross
                anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                width: 20; height: 20
                name: I18n.tr("Remove the task"); tip: name
                onClicked: root.take_off((t, i) => i === row.index, I18n.tr("Task removed"))
                Text {
                    anchors.centerIn: parent; visible: over.hovered || cross.activeFocus
                    text: "×"; color: cross.hovered ? Theme.inkBright : Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fRow
                }
            }
        }
    }
    Field {
        id: field
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: root.pad }
        placeholder: I18n.tr("New task…")
        onAccepted: root.add()
    }
    Notice {
        id: notice
        anchors { horizontalCenter: parent.horizontalCenter; bottom: field.top; bottomMargin: 6 }
        onActed: root.undo()
    }
}
