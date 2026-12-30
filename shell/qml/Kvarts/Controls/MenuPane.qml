import QtQuick
import Kvarts 1.0

// What an applet's menu looks like: a header (title, actions at its right) and a body that scrolls.
// PanelPopup puts it into a window beside the panel; anything else may show it too.
//     MenuPane { title: "Sound"; content: Component { MenuColumn { … } } }
// `content` and `actions` exist only while `live` is true.
// A body may bring a `hero`: the picture its menu is known by, that says the main thing. It stands above the body, does
// not scroll with it, and the header lies over its upper edge:
//     MenuColumn { property Component hero: Component { Item { implicitHeight: 220; Grain { … } } } … }
// In the same way a `foot` stays below the body, for what must be at hand however long the body is.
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
    readonly property Component hero: (body ? body.hero : null) || null
    readonly property Component foot: (body ? body.foot : null) || null
    readonly property real side: hero ? Theme.s3 + Theme.s1 : 8       // the body keeps this far from the sides
    // the height at which nothing needs scrolling
    function wanted() {
        if (!body) return 0
        // positioners place their children only before a frame is drawn
        const settle = i => { for (const c of i.children) settle(c); if (typeof i.forceLayout === "function") i.forceLayout() }
        settle(body)
        return Math.ceil((hero ? top.height + Theme.s3 + side : head.height + 18) + body.implicitHeight + 4 + low.height)
    }
    // the picture comes to life once more
    function play() { if (top.item && top.item.play) top.item.play() }

    Loader {
        id: top
        width: parent.width; height: item ? item.implicitHeight : 0
        active: !!root.hero; sourceComponent: root.hero
        // the ground of the picture: a shade deeper than the menu
        Cut {
            z: -1; anchors { fill: parent; margins: Theme.border; bottomMargin: 0 }
            size: Math.max(0, root.radius - Theme.border); corners: Cut.TopLeft | Cut.TopRight
            fill: root.glass ? Qt.alpha(Theme.well, 0.24) : Theme.well
        }
        Rectangle { anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Theme.border } height: 1; color: Theme.line }
    }

    Item {
        id: head
        width: parent.width; height: Theme.headH
        Text {
            x: root.inner ? 46 : root.hero ? root.side : 16; anchors.verticalCenter: parent.verticalCenter
            width: Math.min(implicitWidth, parent.width - x - 16 - (acts.item ? acts.item.width + 8 : 0)); elide: Text.ElideRight
            text: root.title; color: Theme.inkBright
            font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold; font.letterSpacing: Theme.track; font.capitalization: Theme.caps
        }
        AppletButton { visible: root.inner; shown: root.inner; x: 8; anchors.verticalCenter: parent.verticalCenter; bar: ({ slot: 30, vertical: false }); icon: "go-previous-symbolic"; tip: I18n.tr("Back"); onClicked: root.back() }
        Loader { id: acts; anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter } active: root.live; sourceComponent: root.actions }
        Rectangle { visible: Style.label.rule && !root.hero; anchors.bottom: parent.bottom; width: parent.width; height: 1; color: Theme.line }
    }
    Loader {
        id: low
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: root.side; rightMargin: root.side }
        height: item ? item.implicitHeight + Theme.s2 : 0
        active: !!root.foot; sourceComponent: root.foot
        Rectangle { width: parent.width; height: 1; color: Theme.line }
    }
    Flickable {
        id: flick
        anchors { top: root.hero ? top.bottom : head.bottom; bottom: root.foot ? low.top : parent.bottom; left: parent.left; right: parent.right
                  margins: root.side; topMargin: root.hero ? Theme.s3 : 10 }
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
