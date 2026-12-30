import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A note: type on it, pick its sheet from the squares that show under the pointer.
Item {
    id: root
    readonly property int cols: 10
    readonly property int rows: 9
    readonly property int minCols: 5
    readonly property int minRows: 4
    readonly property bool front: true        // added in front of the wallpaper's subject: it is clicked
    readonly property bool freeResize: true   // the corner resizes it outside the editor too
    property var store: null
    // what a preset's picture shows in the place of what is kept
    readonly property var sample: ({ text: I18n.tr("A note to yourself") + "\n\n— " + I18n.tr("buy milk") + "\n— " + I18n.tr("call back") })

    // sheets of the theme: dark paper, light paper, gold, red
    readonly property var sheets: [[Theme.paper, Theme.inkBright], [Theme.accent, Theme.paper], [Theme.gold, Theme.well], [Theme.red, Theme.well]]
    readonly property color sheet: sheets[tint % sheets.length][0]
    readonly property color ink: sheets[tint % sheets.length][1]
    property int tint: 0
    property bool loaded: false
    onStoreChanged: take()
    Connections { target: root.store; ignoreUnknownSignals: true; function onReread() { root.take() } }
    function take() {
        if (!store) return
        const text = store.data.text || ""
        tint = store.data.tint || 0
        if (edit.text !== text) edit.text = text      // setting it takes the cursor to the start
        loaded = true
    }

    Cut { anchors.fill: parent; fill: root.sheet; line: root.tint % root.sheets.length === 0 ? Theme.line : root.sheet }
    // a margin line, as in an exercise book
    Rectangle { x: 20; width: 1; height: parent.height; color: root.ink; opacity: 0.22 }
    MouseArea { anchors.fill: parent; cursorShape: Qt.IBeamCursor; onPressed: edit.forceActiveFocus() }
    HoverHandler { id: hover }

    Row {
        anchors { right: parent.right; top: parent.top; margins: 8 }
        spacing: 8
        opacity: hover.hovered ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: Anim.ms(150) } }
        Repeater {
            model: root.sheets.length
            Cut {
                required property int index
                width: 12; height: 12; size: Theme.rToggle
                fill: root.sheets[index][0]
                lineWidth: root.tint % root.sheets.length === index ? 2 : 1; line: root.ink
                MouseArea {
                    anchors.fill: parent; anchors.margins: -4
                    onClicked: { root.tint = parent.index; if (root.store) root.store.set({ tint: parent.index }) }
                }
            }
        }
    }

    Flickable {
        id: scroll
        anchors { fill: parent; leftMargin: 32; rightMargin: 12; topMargin: 26; bottomMargin: 10 }
        contentWidth: width; contentHeight: edit.height
        clip: true
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        function follow(r) {
            if (r.y < contentY) contentY = r.y
            else if (r.y + r.height > contentY + height) contentY = r.y + r.height - height
        }
        TextEdit {
            id: edit
            width: scroll.width; height: Math.max(implicitHeight, scroll.height)
            wrapMode: TextEdit.Wrap
            textFormat: TextEdit.PlainText
            color: root.ink; selectionColor: root.ink; selectedTextColor: root.sheet
            font.family: Theme.fontUi; font.pixelSize: Theme.fRow
            onCursorRectangleChanged: scroll.follow(cursorRectangle)
            onTextChanged: if (root.loaded && text !== (root.store.data.text || "")) root.store.set({ text: text })
        }
    }
    Text {
        anchors { fill: scroll }
        visible: edit.text === "" && !edit.activeFocus
        text: I18n.tr("Write a note…")
        color: root.ink; opacity: 0.5; font: edit.font
    }
}
