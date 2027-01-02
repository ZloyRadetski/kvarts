// kvarts-wm: pushes window state to kvarts-wmd (org.kvarts.Wm) and long-polls it for commands.
// Lifetime is owned by the daemon: if it vanishes, polling stops (no spin).
const SVC = "org.kvarts.Wm", PATH = "/org/kvarts/Wm", IFACE = "org.kvarts.Wm";

function call(method, ...args) { callDBus(SVC, PATH, IFACE, method, ...args); }
// Only real application windows: no dialogs/transients (they belong to their parent), popups, menus, tooltips,
// KWin's own outline (the tile/maximise preview while dragging) or anonymous surfaces.
// windows of our own that are not tasks (see setupFloat); declared first: relevant() needs it
const FLOATS = ["kvarts-clipboard", "kvarts-colorpicker", "kvarts-fontpicker", "kvarts-apppicker", "kvarts-iconpicker", "kvarts-zonepicker", "kvarts-filepicker"];
function relevant(w) {
    if (!w || w.deleted || !w.normalWindow) return false;
    if (w.specialWindow || w.outline || w.popupWindow || w.transient || w.dialog || w.dropdownMenu || w.popupMenu || w.comboBox || w.tooltip) return false;
    if (isFloat(w)) return false;
    return !!(w.desktopFileName || w.resourceClass || w.caption);
}
function info(w) {
    return {
        id: String(w.internalId).replace(/[{}]/g, ""),
        title: w.caption || "",
        app: w.desktopFileName || String(w.resourceClass || ""),
        wm_class: String(w.resourceClass || ""),
        wm_name: String(w.resourceName || ""),
        pid: w.pid > 0 ? w.pid : 0,
        minimized: !!w.minimized,
        fullscreen: !!w.fullScreen,
        maximized: w.maximizeMode === 3,
        attention: !!w.demandsAttention,
        hidden: w.excludeFromCapture ? "window" : "",
        skip_taskbar: !!w.skipTaskbar,
        output: w.output ? String(w.output.name) : "",
        desktops: (w.desktops || []).map(d => String(d.id)),
        menu_service: w.applicationMenuServiceName ? String(w.applicationMenuServiceName) : "",
        menu_path: w.applicationMenuObjectPath ? String(w.applicationMenuObjectPath) : "",
        x: Math.round(w.frameGeometry.x), y: Math.round(w.frameGeometry.y),
        w: Math.round(w.frameGeometry.width), h: Math.round(w.frameGeometry.height),
    };
}
// last payload sent per window: an unchanged one is not sent again
const sentInfo = new Map();
function upsert(w) {
    if (!relevant(w)) return;
    const j = JSON.stringify(info(w));
    if (sentInfo.get(w) === j) return;
    sentInfo.set(w, j);
    call("Upsert", j);
}
function find(id) {
    return workspace.windowList().find(w => String(w.internalId).replace(/[{}]/g, "") === id);
}
const watched = new Set();
function watch(w) {
    // every window is watched, not only the ones relevant now: a window that gets its app id or caption later
    // becomes relevant then, and upsert() itself skips the ones that are not
    if (!w || w.deleted || watched.has(w)) return;
    watched.add(w);
    for (const sig of ["captionChanged", "minimizedChanged", "fullScreenChanged", "desktopFileNameChanged", "windowClassChanged",
                       "demandsAttentionChanged", "skipTaskbarChanged", "outputChanged", "desktopsChanged", "excludeFromCaptureChanged",
                       "applicationMenuChanged"]) {
        if (w[sig]) w[sig].connect(() => upsert(w));
    }
    // geometry for the shell's overlap logic. While dragging, at most every 60 ms; every other change at once,
    // and the end of a move/resize (or a maximise change) always sends the final state.
    let last = 0;
    if (w.frameGeometryChanged) w.frameGeometryChanged.connect(() => {
        const now = Date.now();
        if ((w.move || w.resize) && now - last < 60) return;
        last = now; upsert(w);
    });
    // (clientGeometryChanged only repeats frameGeometryChanged)
    for (const sig of ["interactiveMoveResizeFinished", "moveResizedChanged", "maximizedChanged"]) {
        if (w[sig]) w[sig].connect(() => { last = Date.now(); upsert(w); });
    }
}
// a window being moved or resized becomes the active one and comes to the front
function watchDrag(w) {
    if (!w || !w.interactiveMoveResizeStarted) return;
    w.interactiveMoveResizeStarted.connect(() => {
        if (w.normalWindow && !w.deleted) { workspace.activeWindow = w; workspace.raiseWindow(w); }
    });
}
function activeId() { const a = workspace.activeWindow; return relevant(a) ? info(a).id : ""; }

let lastDesktopsKey = "";
function sendDesktops(force) {
    const ds = (workspace.desktops || []).map((d, i) => ({ id: String(d.id), name: String(d.name || ""), index: i }));
    const cur = workspace.currentDesktop ? String(workspace.currentDesktop.id) : "";
    const payload = JSON.stringify(ds);
    const key = cur + "\n" + payload;
    if (!force && key === lastDesktopsKey) return;
    lastDesktopsKey = key;
    call("Desktops", payload, cur);
}
for (const sig of ["currentDesktopChanged", "desktopsChanged", "desktopAdded", "desktopRemoved"]) {
    if (workspace[sig]) workspace[sig].connect(() => sendDesktops(false));
}

function reset() {
    const list = workspace.windowList().filter(relevant);
    list.forEach(watch);
    list.forEach(w => sentInfo.set(w, JSON.stringify(info(w))));
    call("Reset", JSON.stringify(list.map(info)), activeId());
    sendDesktops(true);
}

let lastActiveId = "";
workspace.windowList().forEach(watchDrag);
workspace.windowAdded.connect(w => { watchDrag(w); watch(w); upsert(w); });
workspace.windowRemoved.connect(w => {
    watched.delete(w);
    if (sentInfo.delete(w) && w) call("Remove", String(w.internalId).replace(/[{}]/g, ""));
});
workspace.windowActivated.connect(() => {
    const id = activeId();
    if (id !== lastActiveId) { lastActiveId = id; call("Active", id); }
});

// global shortcuts live in kvarts-wmd (settings/75-shortcuts.toml); it opens things on the screen under
// the pointer, which only this script knows
// screen rectangles are cached (this runs on every pointer motion); the last hit is tested first
let screenRects = [], lastRect = null, trackingCursor = false;
let pointerOutput = "";
function inside(s, p) { return p.x >= s.x && p.x < s.r && p.y >= s.y && p.y < s.b; }
function loadScreens() {
    screenRects = workspace.screens.map(o => { const g = o.geometry; return { name: String(o.name), x: g.x, y: g.y, r: g.x + g.width, b: g.y + g.height }; });
    lastRect = null;
    // On single-monitor setups the pointer output never changes: avoid 125-1000 Hz JS invocations on cursorPosChanged
    const want = screenRects.length > 1;
    if (want && !trackingCursor) {
        workspace.cursorPosChanged.connect(pointerMoved);
        trackingCursor = true;
    } else if (!want && trackingCursor) {
        workspace.cursorPosChanged.disconnect(pointerMoved);
        trackingCursor = false;
    }
    if (!want && screenRects.length === 1 && pointerOutput !== screenRects[0].name) {
        pointerOutput = screenRects[0].name;
        call("Pointer", pointerOutput);
    }
}
function rectAt(p) {
    if (lastRect && inside(lastRect, p)) return lastRect;
    let hit = screenRects.find(s => inside(s, p));
    if (!hit) { loadScreens(); hit = screenRects.find(s => inside(s, p)); }   // geometry changed under us
    lastRect = hit || null;
    return lastRect;
}
function cursorOutput() {
    if (screenRects.length === 1) return screenRects[0].name;
    const s = rectAt(workspace.cursorPos);
    return s ? s.name : "";
}
// which screen the pointer is on, for what pops up there (the volume indicator): said only when it changes
function pointerMoved() {
    const name = cursorOutput();
    if (name !== pointerOutput) { pointerOutput = name; call("Pointer", name); }
}
loadScreens();
for (const sig of ["screensChanged", "virtualScreenGeometryChanged", "virtualScreenSizeChanged"]) {
    if (workspace[sig]) workspace[sig].connect(loadScreens);
}
pointerMoved();
// The clipboard history (Super+V) and the colour picker are real windows, so KWin moves and closes them with the
// user's own bindings. They are found by their titles (packages/clipboard/kvarts/Main.qml,
// shell/kvarts/modules/ColorWindow.qml): no frame, above the others, not in the taskbar or the switcher; each opens
// on the screen with the pointer, where it was last left there (per screen, while KWin runs), else in the middle.
const floatPlace = {};      // caption + output name -> { x, y, w, h }, relative to that output's work area
function isFloat(w) { return !!w && FLOATS.indexOf(w.caption) >= 0 && String(w.resourceClass) === "org.quickshell"; }
function floatArea(out) { return workspace.clientArea(KWin.PlacementArea, out, workspace.currentDesktop); }
function rememberFloat(w) {
    if (!w.output) return;
    const a = floatArea(w.output), g = w.frameGeometry;
    floatPlace[w.caption + w.output.name] = { x: g.x - a.x, y: g.y - a.y, w: g.width, h: g.height };
}
function setupFloat(w) {
    if (!isFloat(w)) return;
    w.noBorder = true;
    w.keepAbove = true;
    w.skipTaskbar = true; w.skipSwitcher = true; w.skipPager = true;
    w.onAllDesktops = true;
    const out = workspace.screens.find(o => o.name === cursorOutput()) || workspace.activeScreen;
    const a = floatArea(out), s = floatPlace[w.caption + out.name], g = w.frameGeometry;
    // the colour/list pickers have their own fixed size; clipboard and file picker keep the size the user gave them
    const sized = s && (w.caption === "kvarts-clipboard" || w.caption === "kvarts-filepicker");
    const W = Math.min(sized ? s.w : g.width, a.width), H = Math.min(sized ? s.h : g.height, a.height);
    const x = s ? a.x + s.x : a.x + (a.width - W) / 2, y = s ? a.y + s.y : a.y + (a.height - H) / 2;
    w.frameGeometry = { x: Math.max(a.x, Math.min(x, a.x + a.width - W)), y: Math.max(a.y, Math.min(y, a.y + a.height - H)), width: W, height: H };
    workspace.activeWindow = w;
    w.interactiveMoveResizeFinished.connect(() => rememberFloat(w));
}
workspace.windowAdded.connect(setupFloat);
workspace.windowRemoved.connect(w => { if (isFloat(w)) rememberFloat(w); });
// Windows opened again after a login (kvarts-wmd reopen) go where they were, before their first frame. Each place is
// for one new window of its program, and is forgotten after a minute: a window the user opens later is left alone.
let expected = [];
function place(w) {
    if (!expected.length || !relevant(w)) return;
    const now = Date.now(), app = info(w).app;
    expected = expected.filter(e => e.until > now);
    const i = expected.findIndex(e => e.app === app);
    if (i < 0) return;
    const e = expected.splice(i, 1)[0];
    const desks = workspace.desktops.filter(d => e.desktops.indexOf(String(d.id)) >= 0);
    if (desks.length) w.desktops = desks; else if (!e.desktops.length) w.onAllDesktops = true;
    const out = workspace.screens.find(o => String(o.name) === e.output);     // a screen that is gone: KWin decides
    if (out && e.maximized) workspace.sendClientToScreen(w, out);
    else if (out && e.w > 0 && e.h > 0) {
        const a = floatArea(out), W = Math.min(e.w, a.width), H = Math.min(e.h, a.height);
        w.frameGeometry = { x: Math.max(a.x, Math.min(e.x, a.x + a.width - W)), y: Math.max(a.y, Math.min(e.y, a.y + a.height - H)), width: W, height: H };
    }
    if (e.maximized) w.setMaximize(true, true);
    if (e.minimized) w.minimized = true;
}
workspace.windowAdded.connect(place);
// Hidden from screen shares, recordings and screenshots. KWin hides the dialogs and menus that name their window;
// here are those that do not (X11 menus): they follow a hidden window of the same process.
let hideNotes = true;       // kvarts-wmd says otherwise when the user turned it off
// our notifications are a layer surface with the scope "utility", the only thing of it a script can see
function isNote(w) { return !!w && !!w.utility && !w.transientFor && /quickshell$/.test(String(w.resourceClass)) && !w.caption; }
// a program's menu, drawn by our shell (kvarts-wmd, menu.rs): a layer surface with the scope "tooltip". It gets hidden
// exactly when the window it was opened from is; `menuHidden` is set before the shell hears of the menu at all.
let menuHidden = true;
function isAppMenu(w) { return !!w && !!w.tooltip && !w.transientFor && /quickshell$/.test(String(w.resourceClass)) && !w.caption; }
function menuSpot() {
    let w = workspace.activeWindow;
    while (w && w.transientFor) w = w.transientFor;
    menuHidden = !w || w.excludeFromCapture;
    // one still fading out may be used again for this menu
    if (menuHidden) workspace.windowList().filter(isAppMenu).forEach(m => { m.excludeFromCapture = true; });
    const p = workspace.cursorPos, s = rectAt(p);
    return { pid: w && w.pid > 0 ? w.pid : 0, output: s ? s.name : "", x: s ? Math.round(p.x - s.x) : 0, y: s ? Math.round(p.y - s.y) : 0 };
}
// the pill and the corners of a running recording (RecordPill.qml): the scope "splash". No setting shows them to a
// capture, they would be in every recording.
function isRecordMark(w) { return !!w && !!w.splash && !w.transientFor && /quickshell$/.test(String(w.resourceClass)) && !w.caption; }
// the clipboard history is a real window of ours, but what is in it is as private as a notification
function isClipboard(w) { return isFloat(w) && w.caption === "kvarts-clipboard"; }
function follow(w) {
    // the hints of the recording pill are popup windows of it
    if (isRecordMark(w) || isRecordMark(w.transientFor)) { w.excludeFromCapture = true; return; }
    if (isAppMenu(w)) { w.excludeFromCapture = menuHidden; return; }
    if (isNote(w) || isClipboard(w)) { w.excludeFromCapture = hideNotes; return; }
    if (w.excludeFromCapture || w.transientFor || relevant(w) || !(w.pid > 0) || /quickshell$/.test(String(w.resourceClass))) return;
    if (workspace.windowList().some(o => o.pid === w.pid && o.excludeFromCapture)) w.excludeFromCapture = true;
}
workspace.windowAdded.connect(follow);
// The hotkey. KWin 6.8.4 names an action of its own for this but does not register it. The name starts with "Window ":
// that is how our mouse effect knows to pick the window under the pointer first (kwin/mouse).
registerShortcut("Window Hide From Screen Sharing", "Kvarts: hide the window from screen sharing, or show it", "", () => {
    let w = workspace.activeWindow;
    while (w && w.transientFor) w = w.transientFor;   // a dialog goes together with its window
    if (w && relevant(w)) w.excludeFromCapture = !w.excludeFromCapture;
});
workspace.windowList().filter(w => isNote(w) || isClipboard(w) || isRecordMark(w) || isRecordMark(w.transientFor)).forEach(follow);
// what is seen on the screens at this moment, the topmost first (for picking a window on a screenshot)
function sight() {
    const here = workspace.currentDesktop;
    return workspace.stackingOrder.slice().reverse().filter(w => w && !w.deleted && (w.normalWindow || w.dialog)
        && !w.minimized && !w.hidden && !w.excludeFromCapture && !w.outline && !w.popupWindow
        && (!w.desktops.length || w.desktops.some(d => d === here))).map(w => ({
        x: Math.round(w.frameGeometry.x), y: Math.round(w.frameGeometry.y),
        w: Math.round(w.frameGeometry.width), h: Math.round(w.frameGeometry.height) }));
}
function run(c) {
    if (c.cmd === "sight") { call("Sight", JSON.stringify(sight())); return; }
    if (c.cmd === "menu") { call("Menu", JSON.stringify(menuSpot())); return; }
    if (c.cmd === "expect") {
        const until = Date.now() + 60000;
        expected = expected.concat(c.places.map(p => Object.assign({ until: until }, p)));
        return;
    }
    if (c.cmd === "hide") { c.ids.map(find).forEach(w => { if (w) w.excludeFromCapture = c.on; }); return; }
    if (c.cmd === "hide_notifications") { hideNotes = c.on; workspace.windowList().filter(w => isNote(w) || isClipboard(w)).forEach(follow); return; }
    if (c.cmd === "show_desktop") { toggleDesktop(); return; }
    if (c.cmd === "switch_desktop") {
        const d = (workspace.desktops || []).find(x => String(x.id) === c.id);
        if (d) workspace.currentDesktop = d;
        return;
    }
    if (c.cmd === "move_to_desktop") {
        const w = find(c.id);
        if (!w) return;
        if (!c.desktop) { w.desktops = []; }
        else {
            const d = (workspace.desktops || []).find(x => String(x.id) === c.desktop);
            if (d) w.desktops = [d];
        }
        return;
    }
    const w = find(c.id);
    if (!w) return;
    switch (c.cmd) {
    case "activate": if (w.minimized) w.minimized = false; workspace.activeWindow = w; break;
    case "close": w.closeWindow(); break;
    case "minimize": w.minimized = true; break;
    case "restore": w.minimized = false; break;
    }
}
// "Show the desktop": KWin's own mode would hide the taskbar and the shell's other windows (each part of the shell is a
// program of its own) and end at the first notification, so the windows are minimized and later brought back instead.
// Only on the screen under the pointer: the other screens keep theirs
const stowed = new Map();   // "desktop id, screen name" -> { windows, active }
function toggleDesktop() {
    const desk = workspace.currentDesktop.id, screen = workspace.screenAt(workspace.cursorPos);
    if (!screen) return;
    const key = desk + " " + screen.name;
    const here = w => w.output === screen && w.minimizable && (w.normalWindow || w.dialog)
        && (w.onAllDesktops || w.desktops.some(d => d.id === desk));
    const open = workspace.stackingOrder.filter(w => here(w) && !w.minimized);
    if (open.length) {
        stowed.set(key, { windows: open, active: workspace.activeWindow });
        open.forEach(w => w.minimized = true);
        return;
    }
    const was = stowed.get(key);
    if (!was) return;
    stowed.delete(key);
    const alive = workspace.windowList();
    const back = was.windows.filter(w => alive.indexOf(w) >= 0 && here(w));
    back.forEach(w => w.minimized = false);     // bottom to top, as they lay
    if (back.indexOf(was.active) >= 0) workspace.activeWindow = was.active;
}
function poll() {
    callDBus(SVC, PATH, IFACE, "NextCommand", reply => {
        if (reply === undefined || reply === null) return;      // daemon gone: stop
        if (reply !== "") { try { run(JSON.parse(reply)); } catch (e) { print("kvarts-wm: " + e); } }
        poll();
    });
}
reset();
poll();
