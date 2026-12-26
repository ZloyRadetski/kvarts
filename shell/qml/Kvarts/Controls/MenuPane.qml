import QtQuick
import Kvarts 1.0

// What an applet's menu looks like: a header (title, actions at its right) and a body that scrolls.
// PanelPopup puts it into a window beside the panel; anything else may show it too.
//     MenuPane { title: "Sound"; content: Component { MenuColumn { … } } }
// `content` and `actions` exist only while `live` is true.
Surface {
    id: root
    property string title: ""
    property Component content: null
    property Component actions: null
    property bool live: true
    readonly property Item body: bodyLoader.item

    Item {
        id: head
        width: parent.width; height: Theme.headH
        Text {
            x: 16; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, parent.width - 32 - (acts.item ? acts.item.width + 8 : 0)); elide: Text.ElideRight
            text: root.title; color: Theme.inkBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold; font.letterSpacing: Theme.track; font.capitalization: Font.AllUppercase
        }
        Loader { id: acts; anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter } active: root.live; sourceComponent: root.actions }
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
    }
    Flickable {
        id: flick
        anchors { top: head.bottom; bottom: parent.bottom; left: parent.left; right: parent.right; margins: 8; topMargin: 10 }
        contentWidth: width; contentHeight: bodyLoader.item ? bodyLoader.item.implicitHeight + 4 : 0
        clip: true; boundsBehavior: Flickable.StopAtBounds
        Behavior on contentY { enabled: !flick.moving; NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } }
        Loader { id: bodyLoader; width: parent.width; active: root.live; sourceComponent: root.content }
        // what Tab reaches is scrolled into sight
        readonly property Item focused: Window.activeFocusItem
        onFocusedChanged: {
            let i = focused
            while (i && i !== bodyLoader) i = i.parent
            if (!i) return
            const y = focused.mapToItem(contentItem, 0, 0).y
            const to = Math.min(y - 8, Math.max(contentY, y + focused.height + 8 - height))
            contentY = Math.max(0, Math.min(to, contentHeight - height))
        }
    }
    // a thin bar while there is more than fits: brighter while it moves
    Rectangle {
        readonly property real k: flick.height / Math.max(1, flick.contentHeight)
        visible: k < 1
        anchors.right: parent.right; anchors.rightMargin: 3
        y: flick.y + flick.contentY * k; width: 2; height: Math.max(24, flick.height * k)
        color: Theme.ink; opacity: flick.moving ? 0.7 : 0.25
        Behavior on opacity { NumberAnimation { duration: Anim.appear } }
    }
}
