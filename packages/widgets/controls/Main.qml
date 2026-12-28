import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// What is reached for most often: the levels, and the switch that keeps the screen on. A row without a device is left out.
Item {
    id: root
    readonly property int cols: 13
    readonly property int rows: 10
    readonly property int minCols: 9
    readonly property int minRows: 5
    readonly property bool front: true

    WidgetCard { id: card; anchors.fill: parent; title: I18n.tr("Controls") }
    component Level: Item {
        id: level
        property string icon
        property real at
        property bool off: false
        property string tip: ""              // empty: the icon is not a button
        signal asked(real v)
        signal pressed()
        width: rows.width; height: rows.rowH
        Cut {
            id: plate
            anchors.verticalCenter: parent.verticalCenter
            width: Theme.ctlH; height: Theme.ctlH; size: Theme.radius * Style.button.radius
            fill: hit.pressed ? Style.quiet.press.fill : hit.hovered ? Style.quiet.hover.fill : Style.quiet.fill
            Icon { anchors.centerIn: parent; name: level.icon; size: 16; color: level.off ? Theme.faint : Theme.inkBright }
            Press { down: hit.pressed }
            HitArea { id: hit; anchors.fill: parent; enabled: level.tip !== ""; tabFocus: enabled; tip: level.tip; onClicked: level.pressed() }
        }
        LevelSlider {
            anchors { left: plate.right; leftMargin: 10; right: number.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
            value: level.at; dim: level.off; onMoved: v => level.asked(v)
        }
        Text {
            id: number
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            width: 30; horizontalAlignment: Text.AlignRight
            text: Math.round(level.at * 100); color: level.off ? Theme.faint : Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
        }
    }
    Flickable {
        anchors { fill: parent; margins: card.pad; topMargin: card.bodyY }
        clip: true; interactive: contentHeight > height; boundsBehavior: Flickable.StopAtBounds
        contentHeight: rows.height
        Column {
            id: rows
            readonly property int rowH: 36
            width: parent.width
            Level { visible: Audio.available; icon: Audio.icon; at: Audio.volume; off: Audio.muted; onAsked: v => Audio.setVolume(v); onPressed: Audio.toggleMute(); tip: Audio.muted ? I18n.tr("Unmute") : I18n.tr("Mute") }
            Level { visible: Audio.micAvailable; icon: "audio-input-microphone-symbolic"; at: Audio.micVolume; off: Audio.micMuted; onAsked: v => Audio.setMicVolume(v); onPressed: Audio.toggleMicMute(); tip: Audio.micMuted ? I18n.tr("Unmute the microphone") : I18n.tr("Mute the microphone") }
            Repeater {
                model: Brightness.displays.length      // by number: a new list must not take the slider from under the hand
                Level {
                    required property int index
                    readonly property var screen: Brightness.displays[index] || ({ id: "", percent: 0 })
                    icon: "video-display-brightness-symbolic"; at: screen.percent / 100
                    onAsked: v => Brightness.set(screen.id, v * 100)
                }
            }
            Item {
                width: rows.width; height: rows.rowH
                Text {
                    anchors { left: parent.left; leftMargin: 6; right: awake.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    text: I18n.tr("Keep the screen on"); elide: Text.ElideRight
                    color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
                Toggle {
                    id: awake
                    framed: true; name: I18n.tr("Keep the screen on")
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    checked: Session.stayAwake === "screen"; onToggled: on => Session.setStayAwake(on ? "screen" : "")
                }
            }
        }
    }
}
