import QtQuick
import Kvarts 1.0

// Right-click menu of a taskbar icon: the app's own actions (new window, private window, …) from its
// .desktop file, pin / unpin, close, and (optionally) force quit, which asks first, in the same menu.
ContextMenu {
    id: root                           // `bar`: the dock window
    property string key: ""
    property bool killable: true       // "Force quit" in the menu (the panel decides)
    property bool hideable: false      // hiding from screen sharing; the panel's package needs the permission "privacy"

    readonly property var group: key ? Windows.group(key) : undefined
    readonly property var entry: group ? Apps.entry(group.app) : null
    readonly property bool running: !!group && group.windows.length > 0
    readonly property bool pinned: !!group && Apps.has(group.app)

    property bool asking: false        // "Force quit" was chosen: the menu is the question now
    function question() {
        const windows = group.windows
        return [{ note: I18n.tr("Force quit %1?").arg(entry ? entry.name : group.app), strong: true },
                { note: I18n.tr("The program stops at once. What is not saved in it is lost.") },
                { sep: true },
                { text: I18n.tr("Force quit"), danger: true, run: () => Windows.kill(windows) },
                // last: where the pointer already is, so a second click does no harm
                { text: I18n.tr("Cancel"), focus: true, run: () => {} }]
    }
    onOpenChanged: if (!open) asking = false
    onVisibleChanged: if (!visible && !open) key = ""
    onKeyChanged: asking = false

    function openFor(it, k) {
        if (open && key === k) { open = false; return }
        if (visible) { open = false; visible = false }
        key = k; item = it
        open = true
    }
    onGroupChanged: if (!group) open = false

    // whether the windows are left out of screen shares, and what others see in their place
    function hiding() {
        const ids = group.windows.map(w => w.id)
        const seen = group.windows.some(w => !w.hidden)
        const r = [{ text: seen ? I18n.tr("Hide from screen sharing") : I18n.tr("Show in screen sharing"),
                     run: () => Windows.hide(ids, seen) }, { sep: true }]
        for (const [look, text] of [["absent", I18n.tr("Others see nothing")], ["black", I18n.tr("Others see a black shape")], ["blur", I18n.tr("Others see it blurred")]])
            r.push({ text, current: group.windows.every(w => w.hidden && (w.look || "absent") === look),
                     run: () => Windows.hide(ids, true, look) })
        r.push({ sep: true })
        const always = Windows.hidesApp(group.app)
        // a password manager is hidden by its own switch in Settings
        if (always || !group.windows.some(w => w.hidden === "vault"))
            r.push({ text: always ? I18n.tr("Stop always hiding this program") : I18n.tr("Always hide this program"),
                     run: () => Windows.hideApp(group.app, !always) })
        r.push({ text: I18n.tr("Privacy settings…"), run: () => Shell.openSettings("privacy") })
        return r
    }

    rows: {
        const r = []
        if ((!open && !visible) || !group) return r
        if (asking) return question()
        const acts = entry ? entry.actions : []
        for (const a of acts) r.push({ text: a.name, icon: a.icon, run: () => Apps.run(a, group ? group.app : "") })
        if (r.length) r.push({ sep: true })
        r.push({ text: running ? I18n.tr("New window") : I18n.tr("Launch"),
                 run: () => Windows.launch(group.app) })
        r.push({ text: pinned ? I18n.tr("Unpin from taskbar") : I18n.tr("Pin to taskbar"),
                 run: () => pinned ? Apps.unpin(group.app) : Apps.pin(group.app) })
        // only where the editor can bring it back
        if (bar && bar.editable === true) {
            r.push({ text: I18n.tr("Hide from taskbar"), run: () => Windows.hideFromBar(group.app, true) })
            r.push({ text: I18n.tr("Edit taskbar"), run: () => Shell.editPanel(bar.screen) })
        }
        if (running) {
            if (hideable) {
                r.push({ sep: true }, { text: I18n.tr("Screen sharing"), rows: hiding(),
                                        value: group.windows.every(w => w.hidden) ? I18n.tr("hidden") : "" })
            }
            r.push({ sep: true })
            const many = group.windows.length > 1
            r.push({ text: many ? I18n.tr("Close all windows") : I18n.tr("Close"),
                     run: () => group.windows.forEach(w => Windows.close(w.id)) })
            // the harsh way, apart from the gentle one
            if (killable)
                r.push({ sep: true }, { text: I18n.tr("Force quit"), danger: true, stay: true,
                                        run: () => root.asking = true })
        }
        return r
    }
}
