pragma Singleton
import Quickshell
import QtQuick

// The window of installed applications, asked through kvarts-shelld; a value is a desktop-file id (Apps.launch
// takes it). Most code wants the ready button, AppButton (Kvarts.Controls).
//   const tag = AppPick.open({ app: "", title: "" },
//                            { live: v => ..., accepted: v => ..., canceled: () => ... })
//   AppPick.cancel(tag)      // also calls `canceled`
// The window is the one ColorPick uses, one request at a time.
Singleton {
    id: root

    function open(what, handlers) {
        return calls.ask({ cmd: "pick", kind: "app", value: what.app || "", title: what.title || "" }, handlers)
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
