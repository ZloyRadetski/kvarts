import Quickshell
import Quickshell.Io
import QtQuick
import Kvarts 1.0

// The system's picker windows (colour, font, application, icon, time zone): this process shows one when kvarts-shelld says somebody asks (ColorPick,
// FontPick, AppPick, IconPick, ZonePick in QML, Settings). No request, no window. The colours used lately are kept here.
Scope {
    id: root
    property string builtin        // where Kvarts' own packages are
    readonly property var request: PickerHost.request
    readonly property string state: Quickshell.env("XDG_STATE_HOME") || Quickshell.env("HOME") + "/.local/state"

    function recent() {
        try { return JSON.parse(file.text()).filter(c => /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(c)) } catch (e) { return [] }
    }
    function remember(color) {
        const count = Config.get("picker.recent_count", 10)
        file.setText(JSON.stringify([color].concat(recent().filter(c => c !== color)).slice(0, count)))
    }
    function answer(id, value, state) { PickerHost.answer(id, value, state) }
    Component.onCompleted: PickerHost.serve()

    FileView { id: file; path: root.state + "/kvarts/recent-colors.json"; blockLoading: true; blockWrites: true; printErrors: false }
    Variants {
        model: root.request && root.request.kind === "color" ? [root.request] : []
        ColorWindow {
            required property var modelData
            host: root
            builtin: root.builtin
            request: modelData
        }
    }
    Variants {
        model: root.request && root.request.kind === "font" ? [root.request] : []
        FontWindow {
            required property var modelData
            host: root
            request: modelData
        }
    }
    Variants {
        model: root.request && root.request.kind === "app" ? [root.request] : []
        AppWindow {
            required property var modelData
            host: root
            request: modelData
        }
    }
    Variants {
        model: root.request && root.request.kind === "icon" ? [root.request] : []
        IconWindow {
            required property var modelData
            host: root
            request: modelData
        }
    }
    Variants {
        model: root.request && root.request.kind === "zone" ? [root.request] : []
        ZoneWindow {
            required property var modelData
            host: root
            request: modelData
        }
    }
}
