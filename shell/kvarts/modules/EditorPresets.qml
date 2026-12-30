import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The page "Presets" of the widget editor: whole desktops kept under a name.
Column {
    id: page
    required property var host              // Widgets.qml
    property bool everywhere: false
    property string doomed: ""              // the preset whose removal waits for a second click
    spacing: Theme.s3 - 4

    Presets { id: presets }
    DesktopSnapshot {
        id: shots
        grid: page.host.grid; screen: page.host.screen; active: page.visible
        pixels: Math.round(page.width * Screen.devicePixelRatio)
        desktops: presets.list.filter(p => !p.picture)
    }
    function pickPicture(id) { FilePick.open({ what: "image" }, { accepted: path => presets.change(id, { picture: path }) }) }
    function put(screen, values) { presets.put(screen, values, screen === host.screen ? host : null) }
    function apply(values) {
        const screens = everywhere ? Array.from(Quickshell.screens) : [host.screen]
        const changes = presets.remember(screens, values)
        for (const s of screens) put(s, values)
        if (changes) say(I18n.tr("Preset applied"), () => page.revert())
    }
    function revert() {
        notice.dismiss()
        for (const b of presets.takePast()) {
            const s = Array.from(Quickshell.screens).find(s => s.name === b.screen)
            if (s) put(s, b.values)
        }
    }
    function overwrite(p) {
        const old = p.values, id = p.id
        presets.overwrite(id, page.host.screen)
        say(I18n.tr("Preset saved over"), () => presets.change(id, { values: old }))
    }
    property var taken                      // what the Undo of the notice does
    function say(words, back) { taken = back; notice.say(words, I18n.tr("Undo")) }
    Notice {
        id: notice
        parent: page.host.overlay
        anchors { horizontalCenter: parent ? parent.horizontalCenter : undefined; bottom: parent ? parent.bottom : undefined; bottomMargin: page.host.height - page.host.areaBottom + page.host.stripH + 2 * Theme.s3 }
        onActed: page.taken()
    }
    // "Sure?" does not wait for ever
    Timer { interval: 4000; running: page.doomed !== ""; onTriggered: page.doomed = "" }

    TextButton {
        width: parent.width
        text: I18n.tr("Save current desktop")
        onClicked: presets.add(I18n.tr("Preset {n}", { n: presets.list.length + 1 }), page.host.screen)
    }
    TextButton { visible: presets.past.length > 0; width: parent.width; text: I18n.tr("Put back"); onClicked: page.revert() }
    Item {
        visible: Quickshell.screens.length > 1
        width: parent.width; height: Theme.ctlH
        Text { anchors.verticalCenter: parent.verticalCenter; text: I18n.tr("Apply to all monitors"); color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
        Toggle { framed: true; name: I18n.tr("Apply to all monitors"); anchors { right: parent.right; verticalCenter: parent.verticalCenter } checked: page.everywhere; onToggled: on => page.everywhere = on }
    }
    Text {
        visible: presets.list.length === 0
        width: parent.width; wrapMode: Text.Wrap
        text: I18n.tr("A preset keeps the places of the widgets, the wallpaper, depth and parallax. Apply puts one on the desktop; Put back undoes it.")
        color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
    }
    Repeater {
        model: presets.list
        delegate: Cut {
            id: card
            required property var modelData
            width: page.width; height: shot.height + 2 * Theme.ctlH + 32
            size: Theme.rTile
            fill: Theme.well; line: Theme.line

    // the picture with the places of the widgets on it
    Item {
        id: shot
        readonly property real k: width / page.host.width
        anchors { left: parent.left; right: parent.right; top: parent.top; margins: 8 }
        height: width * page.host.height / page.host.width
        clip: true
        Image {
            anchors.fill: parent
            readonly property string path: String(card.modelData.picture || card.modelData.values["wallpaper.path"] || "")
            source: path ? "file://" + path : ""
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            sourceSize.width: 420
        }
        Image {
            id: widgetsShot
            anchors.fill: parent
            source: card.modelData.picture ? "" : shots.of(card.modelData.id)
        }
        // the places alone, until the picture of the widgets is taken
        Repeater {
            model: { if (card.modelData.picture || widgetsShot.status === Image.Ready) return []; try { return JSON.parse(card.modelData.values["desktop.widgets"] || "[]") } catch (e) { return [] } }
            Rectangle {     // own: a small drawing of a widget
                required property var modelData
                readonly property rect at: page.host.rectOf(modelData)
                x: at.x * shot.k; y: at.y * shot.k; width: at.width * shot.k; height: at.height * shot.k
                color: Qt.rgba(Theme.inkBright.r, Theme.inkBright.g, Theme.inkBright.b, 0.85); border.width: 1; border.color: Theme.paper
            }
        }
        // the picture of this preset's card in the look switcher; a backing, to be readable over any picture
        Cut { anchors.fill: parent; hole: true; size: Theme.rCtl; fill: card.fill; line: Theme.line }
        Cut { anchors.fill: own; size: Theme.rCtl; fill: Theme.paper; opacity: 0.9 }
        TextButton {
            id: own
            anchors { top: parent.top; right: parent.right; margins: 4 }
            text: card.modelData.picture ? I18n.tr("Own picture ×") : I18n.tr("Picture…")
            onClicked: card.modelData.picture ? presets.change(card.modelData.id, { picture: "" }) : page.pickPicture(card.modelData.id)
        }
    }
            Field {
                anchors { left: parent.left; right: parent.right; top: shot.bottom; margins: 8 }
                height: Theme.ctlH
                text: card.modelData.name
                function keep() { const t = text.trim(); if (t !== "" && t !== card.modelData.name) presets.change(card.modelData.id, { name: t }) }
                onAccepted: keep()
                onInputFocusChanged: if (!inputFocus) keep()
            }
            Row {
                anchors { bottom: parent.bottom; left: parent.left; margins: 8 }
                spacing: Theme.s2
                TextButton { text: I18n.tr("Apply"); on: true; onClicked: page.apply(card.modelData.values) }
                TextButton { text: I18n.tr("Save over"); onClicked: page.overwrite(card.modelData) }
                TextButton {
                    text: page.doomed === card.modelData.id ? I18n.tr("Sure?") : "×"
                    tip: I18n.tr("Remove the preset")
                    onClicked: {
                        if (page.doomed === card.modelData.id) { page.doomed = ""; presets.remove(card.modelData.id) }
                        else page.doomed = card.modelData.id
                    }
                }
            }
        }
    }
}
