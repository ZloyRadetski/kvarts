import Quickshell
import QtQuick
import Kvarts 1.0

// MPRIS card: cover | title / ARTIST + progress line | play-pause. Zero width when nothing plays. Tab reaches the card and
// the button where the window takes the keyboard (`tabFocus: false` keeps them out); the Menu key is the right click.
Item {
    id: root
    readonly property MediaWatch watch: MediaWatch { on: root.visible }
    property int slot: 46
    implicitHeight: slot
    signal menuRequested()             // the cover or the title was clicked (vertical: right button)
    property bool tabFocus: true
    readonly property string playName: Media.playing ? I18n.tr("Pause") : I18n.tr("Play")
    function skip(w) { if (w.angleDelta.y > 0) Media.next(); else Media.previous() }
    readonly property string skipHint: I18n.tr("The wheel changes the track")
    property bool showCard: true       // the panel decides whether the card is shown
    property int cardWidth: 250
    // vertical bar: a square cover button in the bar; the card opens beside the bar while the pointer is on it
    property bool vertical: false
    property var bar: null             // the panel window (its `pos` says on which side the card opens)
    // the size follows `shown`, never `visible` (see Volume.qml)
    readonly property bool shown: Media.active && showCard
    visible: shown
    implicitWidth: shown ? (vertical ? slot : cardWidth) : 0
    width: implicitWidth

    Cut { visible: !root.vertical; anchors.fill: parent; anchors.margins: 4; size: Theme.rTile; fill: Theme.well; line: Theme.line }
    // under the row: the play button keeps its own click
    HitArea { id: cardArea; visible: !root.vertical; anchors.fill: parent; tabFocus: root.tabFocus; name: Media.title; description: Media.artist; gap: -4
              wheels: true; onClicked: root.menuRequested(); onWheel: w => root.skip(w) }
    BarTip { item: cardArea; bar: root.bar; title: I18n.tr("Player"); sub: root.skipHint; hovered: cardArea.hovered }
    Row {
        visible: !root.vertical
        anchors.fill: parent; anchors.margins: 8; spacing: 8
        CoverArt { width: parent.height; height: parent.height; radius: Theme.rCtl
                   source: !root.vertical && root.shown ? Media.art : ""; playing: Media.playing; bars: !root.vertical && cardArea.hovered }
        Column {
            width: parent.width - parent.height * 2 - 16
            anchors.verticalCenter: parent.verticalCenter
            spacing: 1
            Text { width: parent.width; elide: Text.ElideRight; text: Media.title
                   color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.bold: true }
            Text { width: parent.width; elide: Text.ElideRight; text: Style.label.caps ? Media.artist.toUpperCase() : Media.artist
                   color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: 1 }
            // whole pixels, without a glide: a line that creeps all the time redraws the panel at every frame
            Rectangle { width: parent.width; height: 2; color: Style.progress.line
                Rectangle { height: parent.height; color: Style.progress.fill
                            width: Math.round(parent.width * Media.progress) } }
        }
        HitArea {
            id: playArea
            width: parent.height; height: parent.height
            tabFocus: root.tabFocus; name: root.playName; gap: -2
            wheels: true
            onClicked: Media.playPause()
            onWheel: w => root.skip(w)
            Cut { anchors.centerIn: parent; width: 28; height: 28; size: Theme.rCtl
                        fill: playArea.hovered ? Style.quiet.hover.fill : Style.quiet.fill
                        Behavior on fill { ColorAnimation { duration: Anim.fast } } }
            PlaySign { anchors.centerIn: parent; size: 16; color: playArea.hovered ? Theme.accent : Theme.inkBright }
            BarTip { item: playArea; bar: root.bar; title: root.playName; sub: root.skipHint; hovered: playArea.hovered || playArea.activeFocus }
        }
    }

    // ---- vertical bar -------------------------------------------------------------------
    Item {
        id: mini
        visible: root.vertical
        anchors.fill: parent
        CoverArt {
            anchors.centerIn: parent; width: Math.min(parent.width, parent.height) - 4; height: width
            source: root.vertical && root.shown ? Media.art : ""; playing: Media.playing
            Cut { anchors.fill: parent; size: parent.radius; fill: "#000"     // data: black over the cover picture
                        opacity: miniMa.hovered ? 0.45 : (Media.playing ? 0 : 0.35)
                        Behavior on opacity { NumberAnimation { duration: Anim.fast } } }
            PlaySign { anchors.centerIn: parent; size: 14; color: "#ffffff"     // data: white on the darkened cover
                       opacity: miniMa.hovered || !Media.playing ? 1 : 0
                       Behavior on opacity { NumberAnimation { duration: Anim.fast } } }
        }
        HitArea {
            id: miniMa
            anchors.fill: parent
            tabFocus: root.tabFocus; name: root.playName; description: Media.title; gap: -1
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            wheels: true
            onClicked: Media.playPause()
            onRightClicked: root.menuRequested()
            onWheel: w => root.skip(w)
        }
        BarTip { item: miniMa; bar: root.bar; title: root.playName; sub: root.skipHint; hovered: miniMa.hovered || miniMa.activeFocus }
    }
    // play and pause turn into each other
    component PlaySign: Item {
        id: ps
        property int size: 16
        property color color: Theme.inkBright
        width: size; height: size
        Icon { anchors.centerIn: parent; name: "media-playback-start-symbolic"; size: ps.size; color: ps.color
               opacity: Media.playing ? 0 : 1; scale: Media.playing ? 0.5 : 1
               Behavior on opacity { NumberAnimation { duration: Anim.change } }
               Behavior on scale { NumberAnimation { duration: Anim.change; easing.type: Easing.OutBack } } }
        Icon { anchors.centerIn: parent; name: "media-playback-pause-symbolic"; size: ps.size; color: ps.color
               opacity: Media.playing ? 1 : 0; scale: Media.playing ? 1 : 0.5
               Behavior on opacity { NumberAnimation { duration: Anim.change } }
               Behavior on scale { NumberAnimation { duration: Anim.change; easing.type: Easing.OutBack } } }
    }
    readonly property string side: root.bar ? root.bar.pos : "left"
    property bool cardOpen: root.vertical && root.visible && (miniMa.hovered || cardHover.hovered)
    property bool cardShown: false
    Timer { id: closeT; interval: 220; onTriggered: root.cardShown = false }
    onCardOpenChanged: { if (cardOpen) { closeT.stop(); cardShown = true } else closeT.restart() }
    PopupWindow {
        id: card
        visible: cardFx.active
        anchor.item: root
        anchor.edges: root.side === "right" ? Edges.Left : Edges.Right
        anchor.gravity: anchor.edges
        implicitWidth: root.cardWidth + 8; implicitHeight: 60
        color: "transparent"
        Fx { id: cardFx; target: cardPane; shown: root.cardShown; event: "menu"; edge: root.side }
        Surface {
            material: "menu"
            id: cardPane
            x: root.side === "right" ? 0 : 8; width: root.cardWidth; height: 60
            HoverHandler { id: cardHover }
            Row {
                anchors.fill: parent; anchors.margins: 8; spacing: 8
                CoverArt { width: parent.height; height: width; radius: Theme.rCtl
                           source: cardFx.active ? Media.art : ""; playing: Media.playing; bars: cardFx.active }
                Column {
                    width: parent.width - parent.height - 8
                    anchors.verticalCenter: parent.verticalCenter; spacing: 1
                    Text { width: parent.width; elide: Text.ElideRight; text: Media.title
                           color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel; font.bold: true }
                    Text { width: parent.width; elide: Text.ElideRight; text: Style.label.caps ? Media.artist.toUpperCase() : Media.artist
                           color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.letterSpacing: 1 }
                    Rectangle { width: parent.width; height: 2; color: Style.progress.line
                        Rectangle { height: parent.height; color: Style.progress.fill
                                    width: Math.round(parent.width * Media.progress) } }
                }
            }
        }
    }
}
