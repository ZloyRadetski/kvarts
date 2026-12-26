import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The line under the strip while something is looked for: where, from which days, how big; the search can be kept in the
// side panel. It is there as long as there is a search or the search line has the keys.
Item {
    id: root
    required property var picker
    required property Words say
    signal menuRequested(var rows, real gx, real gy)
    signal keepRequested()
    readonly property bool narrow: width < 560
    height: 40

    function choices(list, now, to) { return list.map(o => ({ text: o.text, checked: o.id === now, run: () => to(o.id) })) }
    function unfold(it, rows) { const p = it.mapToItem(null, 0, it.height + 2); menuRequested(rows, p.x, p.y) }

    component Pick: TextButton {
        property var list: []
        property string now: ""
        signal chose(string id)
        asWritten: true; chosen: now !== ""
        text: root.say.said(list, now) + "  ▾"
        Accessible.name: root.say.said(list, now)
        onClicked: root.unfold(this, root.choices(list, now, id => chose(id)))
    }

    Row {
        anchors { left: parent.left; leftMargin: 14; verticalCenter: parent.verticalCenter }
        spacing: Theme.s2
        Repeater {
            model: root.narrow || root.picker.isList ? [] : root.say.scopes
            TextButton {
                required property var modelData
                asWritten: true; text: modelData.text; chosen: root.picker.scope === modelData.id
                onClicked: root.picker.setScope(modelData.id)
            }
        }
        Pick { visible: root.narrow && !root.picker.isList; list: root.say.scopes; now: root.picker.scope; onChose: id => root.picker.setScope(id) }
        Item { width: 4; height: 1; visible: !root.picker.isList }
        Pick { list: root.say.dates; now: root.picker.since; onChose: id => root.picker.setSince(id) }
        Pick { list: root.say.sizes; now: root.picker.big; onChose: id => root.picker.setBig(id) }
    }
    Row {
        anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
        spacing: 2
        GlyphButton { visible: root.picker.searching && root.picker.isManager; quiet: true; icon: "bookmark-new"; tip: I18n.tr("Keep this search in the side panel"); onClicked: root.keepRequested() }
        GlyphButton { visible: root.picker.searching; quiet: true; icon: "window-close"; tip: I18n.tr("End the search"); shortcut: "Esc"; onClicked: root.picker.endSearch() }
    }
    Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom } height: 1; color: Theme.line }
}
