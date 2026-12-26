import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The tags of an entry as small marks of their colours. `first`: the tag that also colours a folder.
Row {
    id: root
    required property Words say
    property var entry: null
    readonly property var marks: (entry && entry.tags || []).map(id => say.tag(id)).filter(t => t)
    readonly property var first: marks.length ? marks[0] : null
    spacing: 3
    width: marks.length ? marks.length * 9 + (marks.length - 1) * spacing : 0
    Accessible.role: Accessible.StaticText
    Accessible.name: marks.map(t => t.text).join(", ")
    Repeater {
        model: root.marks
        Cut { required property var modelData; width: 9; height: 9; size: Math.min(3, Theme.rTag); fill: modelData.color; line: Theme.line; lineWidth: 1 }
    }
}
