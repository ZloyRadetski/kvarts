import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the volume applet. Its picture is the volume itself: a slope of grain that is dragged. Below it the
// programs as columns, where the sound goes, and the microphone.
MenuColumn {
    id: root
    property real step: 0.05
    spacing: 12
    function opt(key, fallback) { return Config.get("panel-parts.volume." + key, fallback) }
    // "02", or "01/03": which one of them is in use
    function count(list, current) { const two = n => String(n).padStart(2, "0"); return (current ? two(list.findIndex(current) + 1) + "/" : "") + two(list.length) }
    readonly property var sink: Audio.sinks.find(s => s.isDefault) || null
    readonly property var eq: Audio.equalizer
    // the menu is built anew each time it opens: what was changed meanwhile is read then
    Component.onCompleted: Audio.refreshEqualizer()

    property Component hero: Component {
        Item {
            implicitHeight: 226
            function play() { slope.playFace() }
            GrainSlider {
                id: slope
                anchors { left: parent.left; right: parent.right; bottom: parent.bottom; margins: Theme.border }
                height: 182; grain: 10; offColor: Theme.line
                name: I18n.tr("Volume"); value: Audio.volume; step: root.step; dim: Audio.muted
                cell: (x, y, w, h) => { const u = x / w; return y < h - 10 - 168 * Math.pow(u, 1.9) ? null : [2.4 + 2.7 * u, 1.5, u] }
                onMoved: v => Audio.setVolume(v)
            }
            Figure {
                x: Theme.s3 + Theme.s1; y: Theme.headH + Theme.s2; width: parent.width / 2; height: Math.round(Theme.fHero * 2.2)
                weight: Font.ExtraBold; text: String(Math.round(Audio.volume * 100)); sample: "00"
                color: Audio.muted ? Theme.faint : Theme.inkBright
            }
        }
    }

    Item {
        width: parent.width; height: Math.max(names.implicitHeight, Theme.ctlH)
        Column {
            id: names
            anchors { left: parent.left; right: mute.left; rightMargin: Theme.s3; verticalCenter: parent.verticalCenter }
            spacing: 1
            Text { width: parent.width; elide: Text.ElideRight; text: root.sink ? root.sink.description : I18n.tr("Sound"); textFormat: Text.PlainText
                   color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
            Text { visible: Audio.muted; text: I18n.tr("The sound is off"); color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
        }
        TextButton { id: mute; anchors { right: parent.right; verticalCenter: parent.verticalCenter } text: Audio.muted ? I18n.tr("Unmute") : I18n.tr("Mute")
                     sign: Audio.muted ? "audio-volume-high-symbolic" : "audio-volume-muted-symbolic"; onClicked: Audio.toggleMute() }
    }

    SectionLabel { text: I18n.tr("Programs"); visible: programs.visible; note: root.count(Audio.streams) }
    Grid {
        id: programs
        visible: root.opt("apps", true) && Audio.streams.length > 0
        width: parent.width
        columns: Math.max(1, Math.min(Math.max(1, Audio.streams.length), Math.floor(width / 92)))
        rowSpacing: Theme.s3
        Repeater {
            // by count, not by the list: it is rebuilt on every change, and a slider must survive being dragged
            model: Audio.streams.length
            Column {
                id: prog
                required property int index
                readonly property var s: Audio.streams[index] || ({ id: -1, name: "", icon: "", volume: 0, muted: false })
                width: Math.floor(programs.width / programs.columns); spacing: 6
                GrainSlider {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: 48; height: 112; vertical: true; grain: 8
                    name: prog.s.name; value: prog.s.volume; step: root.step; dim: prog.s.muted
                    cell: (x, y, w, h) => [3.5, 1.3, 1 - y / h]
                    onMoved: v => Audio.setStreamVolume(prog.s.id, v)
                }
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: Math.round(prog.s.volume * 100); color: prog.s.muted ? Theme.dim : Theme.inkBright
                       font.family: Theme.fontMono; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
                // whose it is; a click mutes it
                Cut {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: Math.min(parent.width - 4, who.implicitWidth + 12); height: Theme.ctlH; size: Theme.rCtl
                    fill: (hit.pressed ? Style.quiet.press : hit.hovered ? Style.quiet.hover : Style.quiet).fill
                    Glide { on: hit.hovered }
                    Row {
                        id: who
                        anchors.verticalCenter: parent.verticalCenter; x: 6; spacing: 6
                        Icon { visible: prog.s.muted; name: "audio-volume-muted-symbolic"; size: 16; color: Theme.inkBright; anchors.verticalCenter: parent.verticalCenter }
                        AppIcon { visible: !prog.s.muted; app: prog.s.icon || ""; size: 16; anchors.verticalCenter: parent.verticalCenter }
                        Text { width: Math.min(implicitWidth, prog.width - 38); elide: Text.ElideRight; text: prog.s.name; textFormat: Text.PlainText; anchors.verticalCenter: parent.verticalCenter
                               color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
                    }
                    HitArea { id: hit; anchors.fill: parent; name: prog.s.name; tip: prog.s.name + ": " + (prog.s.muted ? I18n.tr("Unmute") : I18n.tr("Mute"))
                              checkable: true; checked: prog.s.muted; onClicked: Audio.toggleStreamMute(prog.s.id) }
                }
            }
        }
    }

    SectionLabel { text: I18n.tr("Output"); visible: outputs.visible; note: root.count(Audio.sinks, s => s.isDefault) }
    Grid {
        id: outputs
        visible: root.opt("outputs", true) && Audio.sinks.length > 1
        width: parent.width; spacing: Theme.s2
        columns: Audio.sinks.length === 2 || Audio.sinks.length === 4 ? 2 : 3
        Repeater {
            model: Audio.sinks
            Tile {
                id: out
                required property var modelData
                readonly property string kind: (modelData.name + " " + modelData.description).toLowerCase()
                width: Math.floor((outputs.width - (outputs.columns - 1) * outputs.spacing) / outputs.columns); height: 82
                bare: true; lines: 2; title: modelData.description; chosen: modelData.isDefault
                onClicked: Audio.setDefaultSink(modelData.name)
                Icon { x: 4; y: 2; size: 18; color: out.look.text; fallback: "audio-speakers-symbolic"
                       name: /head(phone|set)|bluez/.test(out.kind) ? "audio-headphones-symbolic" : /hdmi|displayport/.test(out.kind) ? "video-display-symbolic" : "audio-speakers-symbolic" }
            }
        }
    }

    Column {
        id: equalizer
        visible: root.opt("equalizer", true) && root.eq.presets.length > 0
        width: parent.width; spacing: 2
        SwitchRow { text: I18n.tr("Equalizer"); checked: root.eq.on; onToggled: on => Audio.setEqualizer(on) }
        ChoiceRow {
            visible: root.eq.on
            text: I18n.tr("Preset")
            options: root.eq.presets.map(p => ({ id: p.id, text: p.name }))
            current: root.eq.preset
            onPicked: id => Audio.setEqualizerPreset(id)
        }
        MenuRow { text: I18n.tr("Open Equalizer…"); onClicked: Audio.openEqualizer() }
    }

    SectionLabel { text: I18n.tr("Microphone"); visible: inputs.visible; note: Audio.sources.length > 1 ? root.count(Audio.sources, s => s.isDefault) : "" }
    Column {
        id: inputs
        visible: root.opt("inputs", true) && Audio.micAvailable
        width: parent.width; spacing: 2
        GrainLevel {
            step: root.step; named: true
            text: { const s = Audio.sources.find(s => s.isDefault); return s ? s.description : I18n.tr("Microphone") }
            value: Audio.micVolume; dim: Audio.micMuted
            icon: Audio.micMuted ? "microphone-sensitivity-muted-symbolic" : "audio-input-microphone-symbolic"
            onMoved: v => Audio.setMicVolume(v)
            onIconClicked: Audio.toggleMicMute()
        }
        Item { width: 1; height: Theme.s1; visible: Audio.sources.length > 1 }
        Repeater {
            // one microphone needs no choice
            model: Audio.sources.length > 1 ? Audio.sources : []
            MenuRow { id: srcRow; required property var modelData; width: inputs.width; text: modelData.description; current: modelData.isDefault
                      onClicked: Audio.setDefaultSource(modelData.name)
                      Icon { anchors.centerIn: parent; name: "audio-input-microphone-symbolic"; size: 16; color: srcRow.fg } }
        }
    }
}
