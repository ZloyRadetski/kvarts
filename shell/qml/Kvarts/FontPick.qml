pragma Singleton
import Quickshell
import QtQuick

// The system font window, asked through kvarts-shelld. Most code wants the ready button, FontButton
// (Kvarts.Controls); this is for a control of your own:
//   const tag = FontPick.open({ font: "Space Mono", title: "" },          // font: a family, "" = none yet
//                             { live: f => ..., accepted: f => ..., canceled: () => ... })
//   FontPick.cancel(tag)      // also calls `canceled`
// The window is the one ColorPick uses, one request at a time.
Singleton {
    id: root

    function open(what, handlers) {
        return calls.ask({ cmd: "pick", kind: "font", value: what.font || "", title: what.title || "" }, handlers)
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
