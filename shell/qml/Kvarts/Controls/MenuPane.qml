import QtQuick
import Kvarts 1.0

// What an applet's menu looks like: a header (title, actions at its right) and a body that scrolls.
// PanelPopup puts it into a window beside the panel; anything else may show it too.
//     MenuPane { title: "Sound"; content: Component { MenuColumn { … } } }
// `content` and `actions` exist only while `live` is true.
Surface {
    id: root
    material: "menu"
    property string title: ""
    property Component content: null
    property Component actions: null
    property bool live: true
    property bool inner: false          // a page of the menu lies open: an arrow before the title leads back
    signal back()
    readonly property Item body: bodyLoader.item

    Item {
        id: head
        width: parent.width; height: Theme.headH
        Text {
            x: root.inner ? 46 : 16; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, parent.width - x - 16 - (acts.item ? acts.item.width + 8 : 0)); elide: Text.ElideRight
            text: root.title; color: Theme.inkBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold; font.letterSpacing: Theme.track; font.capitalization: Theme.caps
        }
        AppletButton { visible: root.inner; shown: root.inner; x: 8; anchors.verticalCenter: parent.verticalCenter; bar: ({ slot: 30, vertical: false }); icon: "go-previous-symbolic"; tip: I18n.tr("Back"); onClicked: root.back() }
        Loader { id: acts; anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter } active: root.live; sourceComponent: root.actions }
        Rectangle { visible: Style.label.rule; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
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
            contentY = fade.reveal(y, focused.height, 8)
        }
    }
    ScrollFade { id: fade; of: flick }
    ScrollMark { of: flick }
}
