import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Many names at once: a piece of text is replaced in each, or all get a new name with a number. What will come of it is
// seen before anything is done; the names are worked out by the daemon, by the same rule that renames.
Modal {
    id: root
    required property var picker
    property var paths: []
    property string way: "replace"             // "replace" | "new"
    property var names: []
    property string error: ""
    property int asked: 0
    readonly property var how: way === "replace"
        ? { find: find.text, replace: into.text, template: "", start: 1, digits: 1 }
        : { find: "", replace: "", template: pattern.text, start: parseInt(count.text) || 0, digits: Math.max(1, count.text.trim().length) }
    readonly property bool ready: error === "" && names.length === paths.length && names.some((n, i) => n !== nameOf(paths[i]))
    function nameOf(p) { return p.slice(p.lastIndexOf("/") + 1) }

    function start(list) {
        paths = list
        names = []; error = ""; find.text = ""; into.text = ""
        pattern.text = "{name} {n}"; count.text = "01"
        open = true
        ask()
        if (way === "replace") find.focusNow(); else { pattern.focusNow(); pattern.selectAll() }
    }
    function ask() { if (open) asked = picker.askNames(paths, how) }
    function done() { if (ready) { picker.batchRenameSelected(how); open = false } }
    function put(token) { pattern.text += (pattern.text === "" || /[\s_-]$/.test(pattern.text) ? "" : " ") + token; pattern.focusNow() }
    onHowChanged: wait.restart()
    onDismissed: open = false
    Timer { id: wait; interval: 120; onTriggered: root.ask() }
    Connections {
        target: root.picker
        function onNamesReady(seq, names, error) { if (seq === root.asked) { root.names = names; root.error = error } }
    }

    title: I18n.trn("Rename {n} file", "Rename {n} files", paths.length)
    cardWidth: 560

    component Said: Text { color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }

    Segmented {
        options: [{ id: "replace", text: I18n.tr("Replace text") }, { id: "new", text: I18n.tr("New names") }]
        current: root.way
        onPicked: id => { root.way = id; if (id === "replace") find.focusNow(); else pattern.focusNow() }
    }
    Row {
        visible: root.way === "replace"
        width: parent.width; spacing: Theme.s3
        Column {
            width: (parent.width - parent.spacing) / 2; spacing: 4
            Said { text: I18n.tr("Find") }
            Field { id: find; width: parent.width; name: I18n.tr("Find"); onAccepted: root.done() }
        }
        Column {
            width: (parent.width - parent.spacing) / 2; spacing: 4
            Said { text: I18n.tr("Replace with") }
            Field { id: into; width: parent.width; name: I18n.tr("Replace with"); placeholder: I18n.tr("Nothing: the text is taken out"); onAccepted: root.done() }
        }
    }
    Row {
        visible: root.way === "new"
        width: parent.width; spacing: Theme.s3
        Column {
            width: parent.width - parent.spacing - 120; spacing: 4
            Said { text: I18n.tr("Name") }
            Field { id: pattern; width: parent.width; name: I18n.tr("Name"); onAccepted: root.done() }
        }
        Column {
            width: 120; spacing: 4
            Said { text: I18n.tr("Count from") }
            Field { id: count; width: parent.width; name: I18n.tr("Count from"); onAccepted: root.done() }
        }
    }
    Row {
        visible: root.way === "new"
        spacing: 6
        Said { height: Theme.ctlH; verticalAlignment: Text.AlignVCenter; text: I18n.tr("Add:"); rightPadding: 4 }
        TextButton { asWritten: true; text: I18n.tr("Number"); tip: "{n}"; onClicked: root.put("{n}") }
        TextButton { asWritten: true; text: I18n.tr("Old name"); tip: "{name}"; onClicked: root.put("{name}") }
        TextButton { asWritten: true; text: I18n.tr("Date of the file"); tip: "{date}"; onClicked: root.put("{date}") }
    }

    Column {      // what it was and what it will be
        width: parent.width
        SectionLabel { width: parent.width; text: I18n.tr("What will come of it") }
        Item { width: 1; height: 4 }
        ListView {
            width: parent.width; height: Math.min(6, root.paths.length) * 26
            clip: true; boundsBehavior: Flickable.StopAtBounds
            model: root.paths
            delegate: Item {
                id: pair
                required property string modelData
                required property int index
                readonly property string was: root.nameOf(modelData)
                readonly property string will: root.names[index] || ""
                width: ListView.view.width; height: 26
                Text { anchors.verticalCenter: parent.verticalCenter; width: parent.width / 2 - 18; text: pair.was; textFormat: Text.PlainText; elide: Text.ElideMiddle; color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                Icon { anchors.centerIn: parent; name: "pan-end"; size: 12; color: Theme.dim }
                Text { x: parent.width / 2 + 18; anchors.verticalCenter: parent.verticalCenter; width: parent.width / 2 - 18; text: pair.will; textFormat: Text.PlainText; elide: Text.ElideMiddle; color: pair.will === pair.was ? Theme.dim : Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
            }
        }
    }
    Text { visible: root.error !== ""; width: parent.width; wrapMode: Text.Wrap; text: root.error; color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }

    buttons: [
        TextButton { text: I18n.tr("Cancel"); onClicked: root.open = false },
        TextButton { text: I18n.tr("Rename"); on: true; enabled: root.ready; onClicked: root.done() }
    ]
}
