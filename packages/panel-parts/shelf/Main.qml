import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The shelf on the panel: a click shows or hides it, a drop puts things there
Item {
    id: part
    property var bar
    implicitWidth: button.implicitWidth
    implicitHeight: button.implicitHeight

    AppletButton {
        id: button
        anchors.fill: parent
        bar: part.bar
        icon: "kvarts-shelf"
        dim: Shelf.items.length === 0 && !into.containsDrag
        text: Config.get("panel-parts.shelf.count", true) && Shelf.items.length > 0 ? String(Shelf.items.length) : ""
        tip: I18n.tr("Shelf")
        tipSub: Shelf.items.length > 0 ? I18n.tr("Things: {n}", { n: Shelf.items.length }) : I18n.tr("Shake what you are dragging, or drop it here")
        contextRows: [{ text: I18n.tr("Take everything off"), run: () => Shelf.remove(Shelf.items.filter(i => !i.pinned).map(i => i.id)) },
                      { sep: true },
                      { text: I18n.tr("Shelf settings…"), run: () => Shell.openSettings("shelf") }]
        onClicked: Shelf.show()
    }
    Cut { anchors.fill: parent; anchors.margins: 6; visible: into.containsDrag; size: Theme.rCtl; fill: "transparent"; line: Glass.ink(part.bar, Theme.accent); lineWidth: 2 }
    DropArea {
        id: into
        anchors.fill: parent
        onEntered: drag => { if (Shelf.takes(drag)) drag.accept(Qt.CopyAction); else drag.accepted = false }
        onDropped: d => { if (Shelf.addDrop(d)) d.accept(Qt.CopyAction); else d.accepted = false }
    }
}
