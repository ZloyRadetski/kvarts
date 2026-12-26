import QtQuick
import Kvarts 1.0

// The head of a section: a large name, a hairline to the edge and, at the far end, a number or an action.
//     SectionHead { title: "Appearance"; note: "01 / 04" }
//     SectionHead { title: "History"; action: "Clear"; onActed: … }
// The small one of a menu is SectionLabel, with the same properties.
SectionLabel {
    property alias title: root.text
    id: root
    big: true
}
