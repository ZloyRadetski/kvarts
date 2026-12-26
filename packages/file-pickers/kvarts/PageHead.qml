import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The head of a page, one low line: what is in the folder, and what it is made of (a part can be pressed: only that kind
// stays). The name of the folder is not here, it is the last word of the path.
Item {
    id: root
    required property var picker
    required property Words say
    readonly property bool trash: picker.isManager && picker.isTrash
    readonly property bool recent: picker.dir === "recent:"
    readonly property var shares: picker.facts.shares || []
    height: heightFor(width, picker)
    function heightFor(w, p) { return p.paneSplit || w < 520 ? 40 : 48 }

    Text {
        anchors { left: parent.left; right: acts.visible ? acts.left : bar.visible ? bar.left : parent.right; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
        elide: Text.ElideRight
        text: root.picker.searching ? I18n.trn("%1 found", "%1 found", root.picker.total).arg(root.picker.total)
            : root.say.summary(root.picker.facts) || ""
        color: Theme.dim
        font.family: Theme.fontUi; font.pixelSize: Theme.fNote
    }

    ShareBar {
        id: bar
        slim: true
        visible: !root.trash && !root.recent && root.shares.length > 1 && root.width >= 560
        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
        width: Math.min(460, root.width * 0.58)
        current: root.picker.kindFilter
        parts: root.shares.slice(0, root.width > 760 ? 4 : 3).map(s => ({ id: s.kind, text: root.say.kinds(s.kind), note: String(s.count), value: s.bytes }))
        onPicked: id => root.picker.setKind(id)
    }

    Row {
        id: acts
        visible: root.trash || root.recent
        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
        spacing: Theme.s2
        TextButton { visible: root.trash; asWritten: true; text: I18n.tr("Restore"); enabled: root.picker.selectedPaths.length > 0; tip: enabled ? "" : I18n.tr("Choose files first"); onClicked: root.picker.restoreSelected() }
        TextButton { visible: root.trash; asWritten: true; text: I18n.tr("Empty Trash…"); enabled: root.picker.facts.dirs + root.picker.facts.files > 0; onClicked: root.picker.requestEmptyTrash() }
        TextButton { visible: root.recent; asWritten: true; text: I18n.tr("Clear the list"); enabled: root.picker.total > 0; onClicked: root.picker.clearRecent() }
    }
}
