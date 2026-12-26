import QtQuick
import Kvarts 1.0

// A LevelRow for a number in the settings. While it is dragged it follows the pointer alone and nothing is written; the
// number is saved once, on release (the wheel and the arrows: once they rest). Until the settings answer it stays where
// it was left. A bare LevelRow with `onMoved: Config.set(…)` writes every step and then runs after its own late answers.
//     SettingLevel { key: "record.bitrate"; from: 0; to: 150; unit: 5; text: "Bitrate limit"; label: number + " Mbit/s" }
// `from` may be above `to`. `curve: 2` gives the small numbers more room.
LevelRow {
    id: root
    property string key: ""
    property real initial: from           // before the settings are here
    property real from: 0
    property real to: 100
    property real unit: 1
    property real curve: 1
    // what is shown: the number being chosen, else the saved one
    readonly property real number: isNaN(held) ? saved : held
    readonly property real saved: Number(Config.get(key, initial))
    property real held: NaN

    iconClicks: false
    value: Math.pow(Math.max(0, Math.min(1, (number - from) / (to - from))), 1 / curve)
    label: String(number)

    function within(x) { return Math.max(Math.min(from, to), Math.min(Math.max(from, to), x)) }
    function commit() {
        rest.stop()
        if (isNaN(held)) return
        if (held === saved) { held = NaN; return }
        Config.set(key, held)
        answer.restart()
    }
    onMoved: v => {
        let x = within(from + Math.round(Math.pow(v, curve) * (to - from) / unit) * unit)
        // one turn of the wheel is at least one unit, also where the curve is flat
        if (!dragging && x === number && v !== value) x = within(number + unit * Math.sign((v - value) * (to - from)))
        answer.stop()
        held = x
        if (!dragging) rest.restart()
    }
    onReleased: commit()
    onCanceled: held = NaN
    onSavedChanged: if (answer.running && saved === held) { answer.stop(); held = NaN }
    onVisibleChanged: if (!visible && rest.running) commit()
    Timer { id: rest; interval: 250; onTriggered: root.commit() }
    // refused, or changed by somebody else meanwhile: show what is really saved
    Timer { id: answer; interval: 3000; onTriggered: root.held = NaN }
}
