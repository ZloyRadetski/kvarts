import QtQuick
import Kvarts 1.0

// Previous, play/pause (a white plate) and next of the current player; with `extras` also shuffle and repeat at the ends.
// Every button has a name and a hint, and is reached by Tab.
//     MediaButtons { size: 44; extras: true }
// `spread`: they are spread over the width it is given, and the play button is half as wide again.
Row {
    id: root
    property int size: 40               // the play button; the others are smaller
    property bool extras: false
    property var media: Media           // what is shown and driven: Media, or MediaWatch.media
    property bool spread: false
    readonly property var shown: [...children].filter(c => c.visible && c.width > 0)
    spacing: spread && shown.length > 1 ? Math.max(4, (width - shown.reduce((sum, c) => sum + c.width, 0)) / (shown.length - 1)) : Math.round(size * 0.3)

    component Btn: Item {
        id: b
        property string icon: ""
        property bool on: false          // shuffle / repeat in use
        property bool usable: true
        property string name: ""
        property bool checkable: false
        signal clicked()
        width: Math.round(root.size * 0.8); height: width
        anchors.verticalCenter: parent ? parent.verticalCenter : undefined
        opacity: usable ? 1 : 0.35
        Cut { anchors.fill: parent; size: Theme.rCtl; fill: ma.pressed ? Style.quiet.press.fill : ma.hovered && b.usable ? Style.quiet.hover.fill : Style.quiet.fill
                    Behavior on fill { ColorAnimation { duration: Anim.fast } } }
        Icon { anchors.centerIn: parent; name: b.icon; size: Math.round(root.size * 0.4); color: b.on ? Theme.accent : Theme.inkBright }
        Rectangle { visible: b.on; anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; width: 4; height: 4; radius: 2; color: Theme.accent }
        Press { down: ma.pressed; amount: 0.86 }
        HitArea { id: ma; anchors.fill: parent; enabled: b.usable; name: b.name; tip: b.name; checkable: b.checkable; checked: b.on; gap: 0; onClicked: b.clicked() }
    }

    Btn { visible: root.extras && root.media.shuffle !== ""; icon: "media-playlist-shuffle-symbolic"; on: root.media.shuffle === "on"; checkable: true; name: I18n.tr("Shuffle")
          onClicked: root.media.setShuffle(root.media.shuffle !== "on") }
    Btn { icon: "media-skip-backward-symbolic"; name: I18n.tr("Previous"); usable: root.media.canPrevious; onClicked: root.media.previous() }
    Cut {
        id: play
        width: root.spread ? Math.round(root.size * 1.5) : root.size; height: root.size; size: Theme.rTile
        anchors.verticalCenter: parent.verticalCenter
        fill: pma.hovered ? Qt.lighter(Style.button.on.fill, 1.08) : Style.button.on.fill
        Behavior on fill { ColorAnimation { duration: Anim.fast } }
        // the two signs turn into each other
        Icon { anchors.centerIn: parent; name: "media-playback-start-symbolic"; size: Math.round(root.size * 0.42); color: Theme.paper
               opacity: root.media.playing ? 0 : 1; scale: root.media.playing ? 0.6 : 1; rotation: root.media.playing ? -90 : 0
               Behavior on opacity { NumberAnimation { duration: Anim.change } }
               Behavior on scale { NumberAnimation { duration: Anim.change; easing.type: Easing.OutBack } }
               Behavior on rotation { NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } } }
        Icon { anchors.centerIn: parent; name: "media-playback-pause-symbolic"; size: Math.round(root.size * 0.42); color: Theme.paper
               opacity: root.media.playing ? 1 : 0; scale: root.media.playing ? 1 : 0.6; rotation: root.media.playing ? 0 : 90
               Behavior on opacity { NumberAnimation { duration: Anim.change } }
               Behavior on scale { NumberAnimation { duration: Anim.change; easing.type: Easing.OutBack } }
               Behavior on rotation { NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } } }
        Press { down: pma.pressed; amount: 0.9 }
        HitArea { id: pma; anchors.fill: parent; name: root.media.playing ? I18n.tr("Pause") : I18n.tr("Play"); tip: name; gap: 2; onClicked: root.media.playPause() }
    }
    Btn { icon: "media-skip-forward-symbolic"; name: I18n.tr("Next"); usable: root.media.canNext; onClicked: root.media.next() }
    Btn { visible: root.extras && root.media.loop !== ""; on: root.media.loop === "track" || root.media.loop === "playlist"; checkable: true; name: I18n.tr("Repeat")
          icon: root.media.loop === "track" ? "media-playlist-repeat-song-symbolic" : "media-playlist-repeat-symbolic"
          onClicked: root.media.cycleLoop() }
}
