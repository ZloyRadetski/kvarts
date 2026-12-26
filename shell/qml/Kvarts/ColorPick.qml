pragma Singleton
import Quickshell
import QtQuick

// The system colour picker, asked through kvarts-shelld. Most code wants the ready button, ColorButton
// (Kvarts.Controls); this is for a control of your own:
//   const tag = ColorPick.open({ color: "#ff0000", alpha: false, palette: [], title: "" },
//                              { live: c => ..., accepted: c => ..., canceled: () => ... })
//   ColorPick.cancel(tag)      // also calls `canceled`
// One picker window at a time (fonts too): asking again keeps the previous colour, another program asking takes it away.
Singleton {
    id: root
    // QML reads eight digits as #aarrggbb, the picker writes #rrggbbaa
    function qml(text) { const t = String(text); return t.length === 9 && t[0] === "#" ? "#" + t.slice(7) + t.slice(1, 7) : t }

    function open(what, handlers) {
        return calls.ask({ cmd: "pick", kind: "color", value: what.color || "", alpha: what.alpha === true, palette: what.palette || [], title: what.title || "" }, handlers)
    }
    function cancel(tag) { calls.cancel(tag) }

    PickCalls {
        id: calls
        cancelCmd: "pick_cancel"
        onMessage: e => {
            if (e.type !== "picked") return
            if (e.state === "live") { const h = calls.peek(e.tag); if (h && h.live) h.live(e.value); return }
            const h = calls.take(e.tag)
            if (!h) return
            if (e.state === "accept") { if (h.accepted) h.accepted(e.value) }
            else if (h.canceled) h.canceled()
        }
    }
}
