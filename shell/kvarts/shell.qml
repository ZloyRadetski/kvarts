//@ pragma UseQApplication
import Quickshell
import QtQuick
import QtQml
import Kvarts 1.0
import qs.modules

// One shell.qml, one slot per process (docs/ARCHITECTURE.md §7). systemd starts it once per slot as
// kvarts-slot@<slot>.service with KVARTS_SLOT=<slot>: panel (the panels of all monitors), launcher,
// notifications, wallpaper, osd, polkit, session-menu. A slot that hangs or crashes does not take the others down; kvarts-shelld watches
// them (heartbeat below) and disables a package that keeps failing.
//
// panel, launcher and notifications are packages (packages/panels, packages/launchers, packages/notifications +
// ~/.local/share/kvarts/<kind>), picked in Settings. configd resolves the choice to a file (`pkg.*`); PackageHost
// loads it. The wallpaper is part of the platform, not a package yet. The list of slots is slots.toml (`process`, `place`).
ShellRoot {
    id: root
    // KVARTS_SLOT=panel; "aux" hosts lightweight software utility slots; "launcher" also hosts notifications (shares GL context for ShaderEffect animations like `ink`);
    // "ext:<id>" runs a single standalone third-party extension in its own isolated unit (`kvarts-ext@<id>.service`)
    readonly property string slot: Quickshell.env("KVARTS_SLOT") || "all"
    readonly property string extId: slot.startsWith("ext:") ? slot.slice(4) : ""
    readonly property var auxSlots: ["osd", "session-menu", "clipboard", "shelf", "overview", "recorder", "shortcuts", "file-picker", "file-manager"]
    readonly property alias opening: opening
    readonly property string builtin: "file://" + Quickshell.env("HOME") + "/.local/share/kvarts/builtin/"
    function on(s) {
        if (extId !== "") return false
        return slot === "all"
            || (slot === "aux" && auxSlots.indexOf(s) >= 0)
            || (slot === "launcher" && s === "notifications")
            || ("," + slot + ",").indexOf("," + s + ",") >= 0
    }

    // The proxy environment for the programs this slot starts (Apps.run): only needed in slots that launch apps
    readonly property var proxyEnv: (root.on("panel") || root.on("launcher") || root.on("wallpaper")) ? Network.launchEnv : null

    // Register ScreenPickHost immediately in the wallpaper process while lazy-loading its heavy QML overlays
    // a rice may draw parts itself (`code` of its style), but never in the process of the password window
    Binding { target: OwnCode; property: "allowed"; value: !root.on("polkit") }
    Component.onCompleted: {
        if (root.on("wallpaper")) ScreenPickerHost.serve()
    }

    // Reclaim temporary QML/V4 heap shortly after any popup closes
    Timer {
        id: gcTimer
        interval: 3000
        onTriggered: gc()
    }
    Connections {
        target: Shell
        function onPopupChanged() {
            if (Shell.popup === "") gcTimer.restart()
        }
    }

    // the indicator's singleton answers the multimedia keys: it has to exist even if its package does not load
    readonly property var indicator: root.on("osd") ? Osd : null

    // Android/iOS-style microphone & camera privacy indicator dots above all windows
    Variants {
        model: root.on("osd") ? Quickshell.screens : []
        PrivacyDots { required property var modelData; screen: modelData }
    }

    // the time, pause and stop of a running recording
    LazyLoader {
        active: root.on("osd")
        RecordPill {}
    }

    // the password agent has to be registered even if its package does not load
    readonly property var agent: root.on("polkit") ? Auth : null

    // heartbeat: while the main thread runs, the supervisor hears from us; silence means hung
    Timer {
        // the wallpaper reports once the desktop has opened out of the dark: the panel waits for that report (Shell.revealed)
        interval: 2000; repeat: true; running: !root.on("wallpaper") || opening.open; triggeredOnStart: true
        onTriggered: Shell.alive(root.slot)
    }

    // standalone third-party extension (`kvarts-ext@<id>.service`, KVARTS_SLOT=ext:<id>): isolated, no fallback
    Variants {
        model: root.extId !== "" ? [root.extId] : []
        PackageHost {
            required property var modelData
            slot: "ext:" + modelData
            closable: true
            url: {
                const entry = Config.get("ext_pkgs." + modelData, null)
                return (entry && entry.active === true && entry.url) ? entry.url : ""
            }
            fallback: ""
            props: ({})
        }
    }

    Variants {
        model: root.on("panel") ? Quickshell.screens : []
        PackageHost {
            required property var modelData
            slot: "panel"
            url: Config.get("pkg.panel", "", modelData) || root.builtin + "panels/kvarts/Main.qml"
            fallback: root.builtin + "panels/kvarts/Main.qml"
            props: ({ screen: modelData })
        }
    }
    Variants {
        model: root.on("wallpaper") ? Quickshell.screens : []
        Wallpaper { required property var modelData; screen: modelData; opening: root.opening }
    }
    Opening { id: opening; active: root.on("wallpaper") }
    // the system picker windows (colour, font) live beside the desktop: that process is always there
    Variants {
        model: root.on("wallpaper") ? [0] : []
        Pickers { required property var modelData; builtin: root.builtin }
    }
    // the menus of other programs
    Variants {
        model: root.on("wallpaper") ? [0] : []
        AppMenus { required property var modelData }
    }
    // and the look switcher, for the same reason
    Variants {
        model: root.on("wallpaper") ? [0] : []
        LooksHost { required property var modelData; builtin: root.builtin }
    }
    // shared fullscreen screen/region/window selection overlay (lazy-loaded only while active)
    LazyLoader {
        active: root.on("wallpaper") && ScreenPickerHost.request !== null
        ScreenPickOverlay {}
    }
    // screenshot annotation editor (78 KB QML: lazy-loaded only while editing, 0 bytes when idle)
    LazyLoader {
        active: root.on("wallpaper") && ScreenPickerHost.editPath !== ""
        ShotEditorWindow {}
    }
    LazyLoader {
        active: root.on("wallpaper") && ScreenPickerHost.flight !== null
        ShotFlight {}
    }
    // the file chooser runs in its own slot process (`kvarts-slot@file-picker`), wrapped in a trusted platform frame
    Variants {
        model: root.on("file-picker") ? [0] : []
        FilePickerFrame { required property var modelData; builtin: root.builtin }
    }
    // the file manager runs in its own slot process (`kvarts-slot@file-manager`), reusing the file-picker browser package
    Variants {
        model: root.on("file-manager") ? [0] : []
        FileManagerFrame { required property var modelData; builtin: root.builtin }
    }
    // The one-instance package slots (launcher, notifications, osd, polkit, session-menu, clipboard) come from slots.toml:
    // configd publishes them as `shell.slots` = [{id, kind, default, place, popup, closable}]. Until it has (or when it is down
    // or older), this built-in table stands in, so a slot process never comes up empty.
    readonly property var defaultTable: [
        { id: "launcher", closable: true, kind: "launchers", default: "kvarts", place: "pointer", popup: "launcher" },
        { id: "notifications", closable: true, kind: "notifications", default: "kvarts", place: "first", popup: "" },
        { id: "osd", closable: true, kind: "osd", default: "kvarts", place: "pointer", popup: "" },
        { id: "polkit", kind: "polkit", default: "kvarts", place: "first", popup: "" },
        { id: "session-menu", closable: true, kind: "session-menu", default: "kvarts", place: "first", popup: "session_menu" },
        { id: "clipboard", kind: "clipboard", default: "kvarts", place: "window", popup: "clipboard" },
        { id: "shelf", closable: true, kind: "shelves", default: "kvarts", place: "window", popup: "" }
    ]
    // the entries of this process as one string: the hosts are built again only when it changes, not on every snapshot
    readonly property string tableKey: {
        const t = Config.get("shell.slots", null)
        return (Array.isArray(t) && t.length > 0 ? t : root.defaultTable)
            .filter(e => e.id !== "file-picker" && root.on(e.id))
            .map(e => [e.id, e.kind, e.default || "kvarts", e.place || "first", e.popup || "", e.closable === true ? "1" : ""].join("|"))
            .join(";")
    }
    readonly property var hosts: tableKey === "" ? [] : tableKey.split(";").map(r => {
        const f = r.split("|")
        return { id: f[0], kind: f[1], pkg: f[2], place: f[3], popup: f[4], closable: f[5] === "1" }
    })
    // the screen a "pointer" window opens on: a popup, where its shortcut was pressed; the indicator (osd), where the
    // pointer was when it was triggered (its own singleton, only in the process that has it)
    function pointerScreen(popup) {
        const out = popup ? Shell.output : (root.indicator ? root.indicator.output : Windows.pointerOutput)
        return Quickshell.screens.find(s => s.name === out) ?? Quickshell.screens[0]
    }
    Instantiator {
        model: root.hosts
        delegate: PackageHost {
            id: host
            required property var modelData
            readonly property string builtinUrl: root.builtin + modelData.kind + "/" + modelData.pkg + "/Main.qml"
            slot: modelData.id
            closable: modelData.closable === true
            url: Config.get("pkg." + modelData.id, "") || builtinUrl
            fallback: builtinUrl
            // "window": a real window, KWin (the kvarts-wm script) puts it on the screen with the pointer, not the host
            props: modelData.place === "window" ? ({}) : ({ screen: Quickshell.screens[0] })
            // "pointer": it opens where the pointer is
            property Binding follow: Binding {
                target: host.obj
                when: host.modelData.place === "pointer" && host.obj !== null
                property: "screen"
                value: root.pointerScreen(host.modelData.popup)
            }
        }
    }
}
