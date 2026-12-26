import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// Screen recording and instant replay on the panel. The time ticks only while something is recorded.
AppletButton {
    id: root
    readonly property bool active: Capture.recording
    Binding { target: Capture; property: "counting"; value: true; when: root.active }

    icon: root.active ? "media-playback-stop-symbolic" : "media-record-symbolic"
    text: root.active ? Capture.clock(Capture.elapsed) : ""
    dim: !root.active && Capture.replay !== "on"
    tip: root.active ? Capture.paused ? I18n.tr("Recording is paused") : I18n.tr("Recording screen") : I18n.tr("Screen recording")
    tipSub: root.active ? I18n.tr("Click to stop recording")
        : Capture.replay === "on" ? I18n.tr("Instant replay is running") : I18n.tr("Click to start recording")
    contextRows: (root.active
        ? [{ text: Capture.paused ? I18n.tr("Go on recording") : I18n.tr("Pause recording"), run: () => Capture.pause(!Capture.paused) },
           { text: I18n.tr("Stop recording"), run: () => Capture.stop() }]
        : [{ text: I18n.tr("Record region"), run: () => Capture.record("region") },
           { text: I18n.tr("Record window"), run: () => Capture.record("window") },
           { text: I18n.tr("Record screen"), run: () => Capture.record("screen") }])
        .concat([{ sep: true }])
        .concat(Capture.replay === "on" ? [{ text: I18n.tr("Save the replay"), run: () => Capture.save() }] : [])
        .concat([{ text: Capture.replayOn ? I18n.tr("Turn instant replay off") : I18n.tr("Turn instant replay on"), run: () => Capture.setReplay(!Capture.replayOn) },
                 { text: I18n.tr("Recording settings…"), run: () => Shell.toggle("recorder") },
                 { sep: true },
                 { text: I18n.tr("Screenshot region"), run: () => Capture.screenshot("region") }])
    onClicked: root.active ? Capture.stop() : Capture.record("")
}
