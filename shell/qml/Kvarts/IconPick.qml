pragma Singleton
import Quickshell
import QtQuick

// The icon window, asked through kvarts-shelld; a value is a name of the icon theme or the path of a picture
// (AppIcon { icon: value } shows either). Most code wants the ready button, IconButton (Kvarts.Controls).
//   const tag = IconPick.open({ icon: "", title: "" },
//                            { live: v => ..., accepted: v => ..., canceled: () => ... })
//   IconPick.cancel(tag)      // also calls `canceled`
// The window is the one ColorPick uses, one request at a time.
Singleton {
    id: root

    function open(what, handlers) {
        return calls.ask({ cmd: "pick", kind: "icon", value: what.icon || "", title: what.title || "" }, handlers)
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
