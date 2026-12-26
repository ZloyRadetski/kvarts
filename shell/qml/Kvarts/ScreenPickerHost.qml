pragma Singleton
import Quickshell
import QtQuick

// Host side of ScreenPick, for the wallpaper slot process only (modules/ScreenPickOverlay.qml).
Singleton {
    id: root
    property bool serving: false
    property var request: null
    property string editPath: ""
    property var flight: null            // a saved shot on its way to the notifications (ShotFlight)
    property string editMode: "region"   // what the editor begins with: "region", "window" or "screen"
    property var editWindows: []         // [{ x, y, w, h }] of the windows in the picture, the topmost first
    function serve() {
        if (serving) return
        serving = true
        calls.used = true
        calls.sendNow({ cmd: "screen_pick_host" })
        // Reset any stale shot_open lock in kvarts-wmd after a wallpaper-slot restart
        Quickshell.execDetached(["kvarts-shot", "close"])
    }
    function answer(id, result, state) {
        calls.sendNow({ cmd: "screen_pick_answer", id: id, result: result, state: state })
    }
    function closeEdit() {
        if (editPath !== "") {
            editPath = ""
            Quickshell.execDetached(["kvarts-shot", "close"])
        }
    }

    PickCalls {
        id: calls
        onUp: if (root.serving) send({ cmd: "screen_pick_host" })
        onDown: { root.request = null; root.closeEdit() }
        onMessage: e => {
            if (!root.serving) return
            if (e.type === "screen_picker") root.request = e.request || null
            else if (e.type === "shot_edit" && e.path && root.editPath === "") {
                root.editMode = e.mode || "region"
                root.editWindows = e.windows || []
                root.editPath = e.path
            }
        }
    }
}
