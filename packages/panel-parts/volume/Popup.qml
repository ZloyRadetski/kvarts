import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The menu of the volume applet: the main level, then the programs, the outputs and the microphone
MenuColumn {
    id: root
    property real step: 0.05
    function opt(key, fallback) { return Config.get("panel-parts.volume." + key, fallback) }
    // "02", or "01/03": which one of them is in use
    function count(list, current) { const two = n => String(n).padStart(2, "0"); return (current ? two(list.findIndex(current) + 1) + "/" : "") + two(list.length) }
    readonly property var sink: Audio.sinks.find(s => s.isDefault) || null

    LevelRow {
        big: true; step: root.step
        text: root.sink ? root.sink.description : I18n.tr("Sound")
        value: Audio.volume; dim: Audio.muted; icon: Audio.icon
        onMoved: v => Audio.setVolume(v)
        onIconClicked: Audio.toggleMute()
    }

    SectionLabel { text: I18n.tr("Programs"); visible: programs.visible; note: root.count(Audio.streams) }
    Column {
        id: programs
        visible: root.opt("apps", true) && Audio.streams.length > 0
        width: parent.width
        Repeater {
            // by count, not by the list: it is rebuilt on every change, and a slider must survive being dragged
            model: Audio.streams.length
            LevelRow {
                required property int index
                readonly property var s: Audio.streams[index] || ({ id: -1, name: "", icon: "", volume: 0, muted: false })
                step: root.step
                text: s.name; value: s.volume; dim: s.muted
                app: s.icon || ""; icon: "audio-volume-high-symbolic"
                onMoved: v => Audio.setStreamVolume(s.id, v)
                onIconClicked: Audio.toggleStreamMute(s.id)
            }
        }
    }

    SectionLabel { text: I18n.tr("Output"); visible: outputs.visible; note: root.count(Audio.sinks, s => s.isDefault) }
    Column {
        id: outputs
        visible: root.opt("outputs", true) && Audio.sinks.length > 1
        width: parent.width; spacing: 2
        Repeater {
            model: Audio.sinks
            MenuRow { id: sinkRow; required property var modelData; width: outputs.width; text: modelData.description; current: modelData.isDefault
                      onClicked: Audio.setDefaultSink(modelData.name)
                      Icon { anchors.centerIn: parent; name: "audio-speakers-symbolic"; size: 16; color: sinkRow.fg } }
        }
    }

    SectionLabel { text: I18n.tr("Microphone"); visible: inputs.visible; note: Audio.sources.length > 1 ? root.count(Audio.sources, s => s.isDefault) : "" }
    Column {
        id: inputs
        visible: root.opt("inputs", true) && Audio.micAvailable
        width: parent.width; spacing: 2
        LevelRow {
            step: root.step
            text: { const s = Audio.sources.find(s => s.isDefault); return s ? s.description : I18n.tr("Microphone") }
            value: Audio.micVolume; dim: Audio.micMuted
            icon: Audio.micMuted ? "microphone-sensitivity-muted-symbolic" : "audio-input-microphone-symbolic"
            onMoved: v => Audio.setMicVolume(v)
            onIconClicked: Audio.toggleMicMute()
        }
        Repeater {
            // one microphone needs no choice
            model: Audio.sources.length > 1 ? Audio.sources : []
            MenuRow { id: srcRow; required property var modelData; width: inputs.width; text: modelData.description; current: modelData.isDefault
                      onClicked: Audio.setDefaultSource(modelData.name)
                      Icon { anchors.centerIn: parent; name: "audio-input-microphone-symbolic"; size: 16; color: srcRow.fg } }
        }
    }
}
