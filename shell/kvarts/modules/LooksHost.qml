import Quickshell
import QtQuick
import Kvarts 1.0

// The look switcher (popup "looks"): desktop presets and settings profiles as cards. It lives beside the desktop
// and builds its window only while the popup is open, so it costs nothing the rest of the time.
Scope {
    id: root
    property string builtin                  // where Kvarts' own packages are
    property bool alive: false               // stays up while the closing animation runs
    readonly property var pictures: ({ urls: {}, taken: {}, held: {} })      // of the presets' widgets, so they are taken once
    readonly property bool open: Shell.isOpen("looks") && Config.ready
    onOpenChanged: if (open) alive = true
    Component.onCompleted: if (open) alive = true
    Variants {
        model: root.alive ? [0] : []
        LooksWindow {
            required property var modelData
            builtin: root.builtin
            pictures: root.pictures
            onGone: {
                // release QQuickItemGrabResult bitmaps so they do not accumulate in kvarts-slot@wallpaper
                root.pictures.urls = {}
                root.pictures.taken = {}
                root.pictures.held = {}
                root.alive = false
            }
        }
    }
}
