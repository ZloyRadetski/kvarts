import QtQuick
import Kvarts 1.0

// A small button with a glyph instead of a word; everything else is as in TextButton (`on`, `chosen`, `quiet`, clicked()).
//
// It has no word on it, so `tip` says what it does.
//   GlyphButton { icon: "edit-undo"; tip: I18n.tr("Undo"); shortcut: "Ctrl+Z"; enabled: history.length > 0; onClicked: undo() }
TextButton {
    id: root
    property string icon: ""
    implicitWidth: quiet ? Theme.ctlH : 34
    Icon { anchors.centerIn: parent; name: root.icon; size: root.quiet ? 16 : 14; color: root.on ? Theme.paper : root.quiet && !root.lit ? Theme.dim : Theme.inkBright }
}
