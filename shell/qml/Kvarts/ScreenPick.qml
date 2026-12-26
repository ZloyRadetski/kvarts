pragma Singleton
import Quickshell
import QtQuick

// Shared screen/region/window selection overlay, asked through kvarts-shelld:
//   const tag = ScreenPick.open({ modes: ["region", "window", "output"], title: "" },
//                               { accepted: res => ..., canceled: () => ... })
//   ScreenPick.cancel(tag)
// Result `res` is one of:
//   { kind: "region", output, x, y, w, h }
//   { kind: "window", id, title, output }
//   { kind: "output", name }
Singleton {
    id: root

    function open(what, handlers) {
        const w = what || {}
        return calls.ask({
            cmd: "screen_pick",
            modes: Array.isArray(w.modes) ? w.modes : ["region", "window", "output"],
            title: w.title || ""
        }, handlers)
    }
    function cancel(tag) { calls.cancel(tag) }

    PickCalls {
        id: calls
        cancelCmd: "screen_pick_cancel"
        onMessage: e => {
            if (e.type !== "screen_picked") return
            const h = calls.take(e.tag)
            if (!h) return
            if (e.state === "accept" && e.result) {
                if (h.accepted) h.accepted(e.result)
            } else if (h.canceled) {
                h.canceled()
            }
        }
    }
}
