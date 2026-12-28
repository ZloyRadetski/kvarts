import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The cover as a record. The ring of ticks is the track: a click on it goes there; a click on the record pauses.
Item {
    id: root
    readonly property int cols: 11
    readonly property int rows: 13
    readonly property int minCols: 7
    readonly property int minRows: 8
    readonly property bool front: true
    readonly property bool freeResize: true
    readonly property bool noShadow: true         // it turns: the blur would be made again at every step
    property var cfg: ({})
    property bool covered: false
    // the position is counted only while somebody shows it
    readonly property bool shown: visible && !covered
    readonly property MediaWatch watch: MediaWatch { on: root.shown }

    Item {
        id: deck
        anchors { top: parent.top; horizontalCenter: parent.horizontalCenter }
        width: Math.min(parent.width, parent.height - words.height - 12); height: width

        TickRing {
            id: ring
            anchors.fill: parent
            count: 90; length: width * 0.035; value: Media.progress; marked: Media.length > 0
            track: Theme.faint
        }
        MouseArea {
            anchors.fill: parent; enabled: Media.canSeek
            onClicked: m => {
                const x = m.x - width / 2, y = m.y - height / 2
                if (Math.hypot(x, y) > width / 2) return
                Media.seek(((Math.atan2(x, -y) / (2 * Math.PI) + 1) % 1) * Media.length)
            }
        }
        Item {
            id: record
            anchors.centerIn: parent
            width: Math.round(deck.width * 0.86); height: width
            // 25 steps a second are enough for a slow turn, and a quarter of what an animation at the screen's rate costs
            Timer { interval: 40; repeat: true; running: Media.playing && root.shown && Anim.on && root.cfg.spin !== false; onTriggered: record.rotation = (record.rotation + 1) % 360 }

            Rectangle { anchors.fill: parent; radius: width / 2; color: Theme.well; border.width: 1; border.color: Theme.line; antialiasing: true }
            Repeater {
                model: 5
                Rectangle {
                    required property int index
                    anchors.centerIn: parent
                    width: parent.width * (0.94 - index * 0.055); height: width; radius: width / 2
                    color: "transparent"; border.width: 1; border.color: Theme.raised; antialiasing: true
                }
            }
            Item {
                anchors.centerIn: parent
                width: Math.round(parent.width * 0.64); height: width
                Rectangle { anchors.fill: parent; radius: width / 2; color: Theme.raised; antialiasing: true }
                Icon { anchors.centerIn: parent; anchors.verticalCenterOffset: -parent.height * 0.22; visible: art.status !== Image.Ready; name: "audio-x-generic-symbolic"; size: Math.round(parent.width * 0.2); color: Theme.dim }
                Picture { id: art; anchors.fill: parent; disc: true; source: Media.art; sourceSize: Qt.size(width * 2, height * 2) }
            }
            Rectangle { anchors.centerIn: parent; width: parent.width * 0.1; height: width; radius: width / 2; color: Theme.paper; border.width: 1; border.color: Theme.line; antialiasing: true }
            Rectangle { anchors.centerIn: parent; width: parent.width * 0.025; height: width; radius: width / 2; color: Theme.red; antialiasing: true }
        }
        MouseArea {
            anchors.fill: record; hoverEnabled: true; id: over
            cursorShape: Qt.PointingHandCursor
            onClicked: Media.playPause()
            onWheel: w => w.angleDelta.y > 0 ? Media.previous() : Media.next()
        }
        Tip { item: record; text: I18n.tr("A click plays or pauses; the wheel changes the track"); hovered: over.containsMouse }
        Cut {
            anchors.centerIn: parent
            width: 44; height: 44; size: Theme.radius; fill: Style.button.on.fill
            opacity: Media.active && (over.containsMouse || !Media.playing) ? 1 : 0
            visible: opacity > 0
            Behavior on opacity { NumberAnimation { duration: Anim.ms(150) } }
            Icon { anchors.centerIn: parent; name: Media.playing ? "media-playback-pause-symbolic" : "media-playback-start-symbolic"; size: 18; color: Style.button.on.text }
        }
    }
    Column {
        id: words
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        spacing: 2
        Text {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText
            text: Media.active ? Media.title : I18n.tr("Nothing is playing")
            color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold; style: Text.Outline; styleColor: Theme.well
        }
        Text {
            width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText
            text: Media.artist || " "
            color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; style: Text.Outline; styleColor: Theme.well
        }
    }
}
