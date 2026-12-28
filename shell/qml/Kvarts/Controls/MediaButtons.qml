import QtQuick
import Kvarts 1.0

// Previous, play/pause (a white plate) and next of the current player; with `extras` also shuffle and repeat at the ends.
// Every button has a name and a hint, and is reached by Tab.
//     MediaButtons { size: 44; extras: true }
Row {
    id: root
    property int size: 40               // the play button; the others are smaller
    property bool extras: false
    spacing: Math.round(size * 0.3)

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

    Btn { visible: root.extras && Media.shuffle !== ""; icon: "media-playlist-shuffle-symbolic"; on: Media.shuffle === "on"; checkable: true; name: I18n.tr("Shuffle")
          onClicked: Media.setShuffle(Media.shuffle !== "on") }
    Btn { icon: "media-skip-backward-symbolic"; name: I18n.tr("Previous"); usable: Media.canPrevious; onClicked: Media.previous() }
    Cut {
        id: play
        width: root.size; height: width; size: Theme.rTile
        anchors.verticalCenter: parent.verticalCenter
        fill: pma.hovered ? Qt.lighter(Style.button.on.fill, 1.08) : Style.button.on.fill
        Behavior on fill { ColorAnimation { duration: Anim.fast } }
        // the two signs turn into each other
        Icon { anchors.centerIn: parent; name: "media-playback-start-symbolic"; size: Math.round(root.size * 0.42); color: Theme.paper
               opacity: Media.playing ? 0 : 1; scale: Media.playing ? 0.6 : 1; rotation: Media.playing ? -90 : 0
               Behavior on opacity { NumberAnimation { duration: Anim.change } }
               Behavior on scale { NumberAnimation { duration: Anim.change; easing.type: Easing.OutBack } }
               Behavior on rotation { NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } } }
        Icon { anchors.centerIn: parent; name: "media-playback-pause-symbolic"; size: Math.round(root.size * 0.42); color: Theme.paper
               opacity: Media.playing ? 1 : 0; scale: Media.playing ? 1 : 0.6; rotation: Media.playing ? 0 : 90
               Behavior on opacity { NumberAnimation { duration: Anim.change } }
               Behavior on scale { NumberAnimation { duration: Anim.change; easing.type: Easing.OutBack } }
               Behavior on rotation { NumberAnimation { duration: Anim.change; easing.type: Easing.OutCubic } } }
        Press { down: pma.pressed; amount: 0.9 }
        HitArea { id: pma; anchors.fill: parent; name: Media.playing ? I18n.tr("Pause") : I18n.tr("Play"); tip: name; gap: 2; onClicked: Media.playPause() }
    }
    Btn { icon: "media-skip-forward-symbolic"; name: I18n.tr("Next"); usable: Media.canNext; onClicked: Media.next() }
    Btn { visible: root.extras && Media.loop !== ""; on: Media.loop === "track" || Media.loop === "playlist"; checkable: true; name: I18n.tr("Repeat")
          icon: Media.loop === "track" ? "media-playlist-repeat-song-symbolic" : "media-playlist-repeat-symbolic"
          onClicked: Media.cycleLoop() }
}
