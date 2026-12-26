pragma Singleton
import Quickshell
import QtQuick

// The window of time zones, asked through kvarts-shelld; a value is an IANA name (TimeZones.time
// takes it). Most code wants the ready button, ZoneButton (Kvarts.Controls).
//   const tag = ZonePick.open({ zone: "", title: "" },
//                            { live: v => ..., accepted: v => ..., canceled: () => ... })
//   ZonePick.cancel(tag)      // also calls `canceled`
// The window is the one ColorPick uses, one request at a time.
Singleton {
    id: root

    function open(what, handlers) {
        return calls.ask({ cmd: "pick", kind: "zone", value: what.zone || "", title: what.title || "" }, handlers)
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
