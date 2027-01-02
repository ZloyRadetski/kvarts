import Quickshell
import Quickshell.Wayland
import QtQuick
import QtQuick.Layouts
import QtQuick.Effects
import Kvarts 1.0

// The taskbar: a whole panel package is `Taskbar {}`, with the few lines below that say how it looks. What it does is a
// setting (packages/panels/kvarts/settings.toml): edge, floating/full width, thickness, opacity, rounding, alignment and
// the ordered list of parts, `layout`: menu  tasks  tray  player  status  clock  |  (divider).
PanelWindow {
    id: win
    // ---- the look, for the package
    property real plates: -1            // the corner of the plates under the icons; below 0: follows `corner`
    property bool plateLine: true       // the active window's plate has a line around it
    property bool wideClock: false      // on a horizontal bar: large time and the date beside it, instead of under it
    property bool capsules: false       // every stretch between two dividers is a plate of its own, while the bar floats
    property int capsuleGap: Theme.s2
    property real corner: Theme.radius  // of the bar, as long as the user has not chosen one
    readonly property bool apart: capsules && !attachedNow
    // bumped whenever the bar geometry moves; bindings that map item centres to the bar depend on it
    property int layoutRev: 0
    Connections { target: bar
        function onXChanged() { win.layoutRev++ }  function onYChanged() { win.layoutRev++ }
        function onWidthChanged() { win.layoutRev++ }  function onHeightChanged() { win.layoutRev++ } }
    Connections { target: grid
        function onXChanged() { win.layoutRev++ }  function onYChanged() { win.layoutRev++ }
        function onWidthChanged() { win.layoutRev++ }  function onHeightChanged() { win.layoutRev++ } }
    // kinds of bar (dock.mode):
    //   dynamic  – a centred island that stretches edge to edge while a window touches it (like Plasma's floating panel)
    //   island   – always a centred island      full – edge to edge, floating      attached – edge to edge, flush, square
    readonly property string mode: Config.get("panels.kvarts.mode", "dynamic", win.screen)
    readonly property string pos: Config.get("panels.kvarts.position", "bottom", win.screen)
    readonly property bool vertical: pos === "left" || pos === "right"
    readonly property int slot: Config.get("panels.kvarts.thickness", 48, win.screen)
    readonly property int sideGap: Config.get("panels.kvarts.margin", 22, win.screen)
    readonly property int edgeGap: mode === "attached" ? 0 : Config.get("panels.kvarts.edge_gap", 8, win.screen)
    readonly property int gap: Config.get("panels.kvarts.icon_gap", 0, win.screen)
    // extra room in the layer surface so magnified icons can rise above the bar (the exclusive zone ignores it)
    // from the setting, not from `magnify`, which the editor takes to 0: the window must keep its size
    readonly property int bleed: magnifySet > 0 ? Math.ceil(iconSize * magnifySet + slot * 0.18) + 6 : 0
    readonly property int zone: slot + edgeGap                    // size of the layer surface
    // What windows must keep clear. It must not depend on whether a window touches the bar: if it did, a
    // window touching the bar would change the work area, KWin would resize/re-snap the window, the touch
    // would end, the area change back — the window jitters. A bar that lowers onto the edge reserves just
    // its thickness all the time: windows maximise and snap flush to the lowered bar, and a window that
    // reaches into the gap is what lowers it.
    readonly property int reserve: fillMode === "lower" && mode === "dynamic" ? slot : zone
    readonly property int iconSize: Config.get("panels.kvarts.icon_size", 28, win.screen)
    readonly property bool wantTitles: Config.get("panels.kvarts.show_titles", false, win.screen) && !vertical
    readonly property int titleWidth: Config.get("panels.kvarts.title_width", 140, win.screen)
    readonly property bool stack: Config.get("panels.kvarts.stack_icons", true, win.screen)   // several windows: icons pile up
    readonly property string indicator: Config.get("panels.kvarts.indicator", "dots", win.screen)
    readonly property real magnifySet: Config.get("panels.kvarts.magnify", 0.18, win.screen)
    readonly property real magnify: (1 - editor.grow) * magnifySet
    readonly property string align: Config.get("panels.kvarts.alignment", "center", win.screen)
    readonly property string standardParts: "menu,|,tasks,spacer,player,|,privacy,tray,proxy,layout,volume,network,bluetooth,brightness,notifications,status,|,clock,|,power"
    readonly property var parts: String(Config.get("panels.kvarts.layout", standardParts, win.screen))
        .split(",").map(s => s.trim()).filter(s => s.length > 0)

    // does a window touch the bar strip? (maximised / tiled against the bar). Measured against `zone`, not `reserve`, which itself depends on this.
    readonly property string autohide: Config.get("panels.kvarts.autohide", "off", win.screen)   // off | always | windows
    readonly property bool hides: autohide !== "off"
    readonly property bool overlap: {
        if ((mode !== "dynamic" && !hides) || !screen) return false
        const sx = screen.x, sy = screen.y, sw = screen.width, sh = screen.height
        const touches = w => {
            if (w.minimized || w.output !== screen.name || !(w.w > 0)) return false
            const l = w.x - sx, t = w.y - sy, r = l + w.w, b = t + w.h
            if (pos === "bottom") return b >= sh - zone - 3
            if (pos === "top") return t <= zone + 3
            if (pos === "left") return l <= zone + 3
            return r >= sw - zone - 3
        }
        // at login the bar starts in the shape it will have, instead of changing it under each window that comes back
        return Windows.taskbar.some(touches) || Windows.expected.some(touches)
    }
    readonly property bool attachedNow: mode === "attached" || (mode === "dynamic" && overlap)
    readonly property bool fullNow: mode === "full" || mode === "attached" || (mode === "dynamic" && overlap)
    readonly property real cornerRadius: { const r = Config.get("panels.kvarts.radius", -1, win.screen); return r < 0 ? win.corner : r }
    // a bar that touches the screen edge: which corners stay round (inner = the ones facing the screen, all, none)
    readonly property string attachedCorners: Config.get("panels.kvarts.attached_corners", "inner", win.screen)
    readonly property real edgeCorner: attachedNow && attachedCorners !== "all" ? 0 : cornerRadius      // corners on the screen edge
    readonly property real innerCorner: attachedNow && attachedCorners === "none" ? 0 : cornerRadius
    // what a cut may take of the bar's thickness, as `Cut` draws it
    readonly property real shownCorner: Theme.cutCorners ? Math.min(cornerRadius, slot / 3) : cornerRadius
    readonly property real plateCorner: plates >= 0 ? plates : cornerRadius * 0.6     // the plates inside, like Theme.rCtl
    readonly property int pad: 2
    readonly property int dividerInset: Config.get("panels.kvarts.divider_inset", 0, win.screen)
    readonly property bool anim: Config.get("panels.kvarts.animations", true, win.screen) && Anim.on
    // while a window touches the bar, the strip between the bar and the screen edge is painted with the bar's background
    readonly property string fillMode: Config.get("panels.kvarts.fill_mode", "lower", win.screen)   // lower | stay | center | off
    readonly property bool lowerNow: fillMode === "lower" && mode === "dynamic" && overlap
    readonly property bool fillNow: (fillMode === "stay" || fillMode === "center") && mode === "dynamic" && overlap
    // when the bar stretches, its parts stay centred (or spread to the edges with `spread`)
    readonly property real crossLen: slot + (fillNow ? edgeGap : 0)

    // the layer surface always spans the edge; the visible bar inside it animates
    anchors.bottom: pos === "bottom" || vertical
    anchors.top: pos === "top" || vertical
    anchors.left: pos === "left" || !vertical
    anchors.right: pos === "right" || !vertical
    implicitWidth: vertical ? zone + bleed : 1
    implicitHeight: vertical ? 1 : zone + bleed
    color: "transparent"
    exclusiveZone: hides ? 0 : reserve
    // clicks outside the bar fall through to windows, also in the room for magnified icons: a maximised window ends
    // right at the bar, and its lowest buttons are there. While hidden only a thin strip at the edge listens
    mask: Region {
        item: win.shown ? bar : hot
        Region { item: win.hides && win.shown ? gap : null }
    }
    // the parts are moved, added and hidden on the bar itself
    readonly property bool editable: true
    // ---- autohide: slides off the edge; the edge strip (or the bar itself) brings it back
    property bool menuOpen: false      // a taskbar menu is open: keep the bar out
    // a drag does not count as hovering: the drop areas say where it is
    property Item dragIcon: null       // the task icon it is over
    readonly property bool dragOnBar: barDrag.containsDrag || dragIcon !== null
    readonly property bool hovered: barHover.hovered || hotHover.hovered || menuOpen || taskTip.visible || barMenu.keys && barMenu.active
                                    || editor.showing || dragOnBar || hotDrag.containsDrag || gapHover.hovered || gapDrag.containsDrag
    property bool wantShown: true
    readonly property bool shown: !hides || wantShown
    Timer { id: hideT; interval: 450; onTriggered: win.wantShown = false }
    Timer { id: showT; interval: 90;  onTriggered: win.wantShown = true }
    function evaluate() {
        if (!hides) { wantShown = true; return }
        const want = hovered || (autohide === "windows" && !overlap)
        if (want) { hideT.stop(); showT.restart() } else { showT.stop(); hideT.restart() }
    }
    onHoveredChanged: evaluate()
    onOverlapChanged: evaluate()
    onAutohideChanged: evaluate()
    Component.onCompleted: {
        evaluate()
        if (!Config.get("anim.startup", true) || !win.anim || Anim.less) win.startupHidden = false
    }
    // The bar comes in once the desktop is ready and this window has drawn a frame: creating the graphics context
    // holds this thread for a moment, and a slide started before that would be over by the first frame.
    property bool startupHidden: true
    property bool drawn: false
    Connections {
        target: win.drawn ? null : bar.Window.window
        function onFrameSwapped() { if (win.width > 1 && win.height > 1) win.drawn = true }
    }
    // the picture over the starting desktop (kwin/curtain) takes 200 ms to fade: the slide is seen as it thins out
    Timer { interval: 160; running: win.startupHidden && win.drawn && Shell.revealed; onTriggered: win.startupHidden = false }
    // nobody to wait for; with the daemon there, Shell.revealed comes after 6 s at the latest
    Timer { interval: 2200; running: win.startupHidden && !Shell.connected; onTriggered: win.startupHidden = false }
    // The window gets its size only after it is created. Until it has drawn at that size the bar jumps to its place;
    // gliding there would take it across the screen, a blink at every login.
    // While the editor opens or closes its parts already grow step by step; a glide behind them would only lag.
    readonly property bool glide: anim && drawn && (editor.grow === 0 || editor.grow === 1)
    property real slide: (shown && !startupHidden) ? 0 : 1
    Behavior on slide { enabled: win.anim; NumberAnimation { duration: Anim.ms(520); easing.type: Easing.OutCubic } }
    Item {       // hot strip at the screen edge
        id: hot
        width: win.vertical ? 3 : win.width; height: win.vertical ? win.height : 3
        x: win.pos === "right" ? win.width - 3 : 0; y: win.pos === "bottom" ? win.height - 3 : 0
        HoverHandler { id: hotHover }
        DragHover { id: hotDrag; anchors.fill: parent; armed: false }
    }
    // a hidden bar that floats: what brought it out at the screen edge is still between the edge and the bar,
    // and must not send it back
    Item {
        id: gap
        x: win.pos === "left" ? 0 : win.pos === "right" ? win.width - win.off : win.along
        y: win.pos === "top" ? 0 : win.pos === "bottom" ? win.height - win.off : win.along
        width: win.vertical ? win.off : win.barLen; height: win.vertical ? win.barLen : win.off
        HoverHandler { id: gapHover }
        DragHover { id: gapDrag; anchors.fill: parent; armed: false }
    }
    WlrLayershell.namespace: "dock"    // the name KWin knows a panel by: "show desktop" then leaves it on screen
    readonly property GlassTone tone: GlassTone { scope: "dock"; screen: win.screen }     // what lies on the bar is painted through it
    WlrLayershell.keyboardFocus: barMenu.focusMode     // only after the "panel_focus" shortcut, see BarMenu
    // Meta+1…9: the key actions task1…task9 (their keys are the user's, Settings → Shortcuts) raise the n-th group
    Instantiator {
        model: 9
        delegate: KeyAction {
            required property int index
            name: "task" + (index + 1)
            screen: win.screen
            onTriggered: { const g = Windows.groups[index]; if (g) Windows.toggleGroup(g) }
        }
    }
    TaskMenu { id: taskMenu; bar: win; hideable: true; killable: Config.get("panels.kvarts.menu_kill", true, win.screen) }
    // the card starts right where the visible bar ends, so the pointer can travel from an icon onto it
    TaskTip { id: taskTip; bar: win; pointerOnBar: barHover.hovered || win.dragOnBar; room: win.off + win.crossLen
        hints: Config.get("panels.kvarts.tooltips", true, win.screen)
        previews: Config.get("panels.kvarts.previews", true, win.screen)
        delay: Config.get("panels.kvarts.tooltip_delay", 450, win.screen)
        previewWidth: Config.get("panels.kvarts.preview_width", 200, win.screen) }

    readonly property real contentLen: (vertical ? grid.implicitHeight : grid.implicitWidth) + 2 * (pad + 4)
    readonly property real span: vertical ? height : width
    // ---- the bar never outgrows the screen: when the parts together are too long, the task icons give way. First the
    // gap between them goes (and the titles get shorter), then the icons themselves get smaller.
    // The length is the floating bar's also while the bar is stretched, so icons do not change size when a window touches it.
    readonly property real maxLen: mode === "attached" ? span : span - 2 * sideGap
    readonly property real taskRoom: {       // what the other parts leave for one task list
        grid.rev
        let used = 2 * (pad + 4), lists = 0
        for (let i = 0; i < rep.count; i++) {
            const it = rep.itemAt(i)
            if (!it) continue
            if (it.modelData === "tasks") lists++
            // every divider counts, shown or not: whether it is shown depends on the task list
            else used += it.standsIn ? editor.standIn * editor.grow : it.isDivider ? (vertical ? it.implicitHeight : it.implicitWidth) : Math.ceil(vertical ? it.implicitHeight : it.implicitWidth)
        }
        return Math.max(0, (maxLen - used) / Math.max(1, lists))
    }
    readonly property int taskCell: {
        const want = (wantTitles ? slot + titleWidth - 12 : slot) + win.gap      // (`gap` alone is the item of that id)
        return span <= 1 ? want : Math.max(1, Math.min(want, Math.floor(taskRoom / Math.max(1, Windows.groupKeys.count))))
    }
    readonly property bool titles: wantTitles && taskCell >= slot + 24      // shorter than that a title says nothing
    readonly property real taskScale: Math.min(1, taskCell / slot)
    readonly property int taskIcon: Math.max(1, Math.round(iconSize * taskScale))
    readonly property real barLen: fullNow ? Math.max(0, span - 2 * (attachedNow ? 0 : sideGap)) : Math.max(0, Math.min(contentLen + editor.widen, maxLen))
    readonly property real along: fullNow ? (attachedNow ? 0 : sideGap)
                                 : (align === "start" ? sideGap : align === "end" ? span - barLen - sideGap : (span - barLen) / 2)
    readonly property real off: attachedNow ? 0 : edgeGap
    // this window is larger than the bar: snow has to know where to lie
    BarShape {
        bar: win; item: bar; shown: win.shown && !win.startupHidden
        rest: Qt.rect(bar.restX, bar.restY, win.vertical ? win.crossLen : win.barLen, win.vertical ? win.barLen : win.crossLen)
        radius: Math.min(win.shownCorner, win.pos === "bottom" ? win.innerCorner : Math.min(win.edgeCorner, win.innerCorner))
        ms: win.glide ? Anim.ms(220) : 0      // as in the Behaviors of `bar`
    }

    Item {
        id: bar
        width: win.vertical ? win.crossLen : win.barLen
        height: win.vertical ? win.barLen : win.crossLen
        readonly property real hide: (win.vertical ? win.crossLen : win.crossLen) + win.edgeGap + 2
        readonly property real restX: win.vertical ? (win.pos === "left" ? win.off : win.width - win.crossLen - win.off) : win.along
        readonly property real restY: win.vertical ? win.along : (win.pos === "top" ? win.off : win.height - win.crossLen - win.off)
        x: restX + (win.vertical ? (win.pos === "left" ? -1 : 1) * hide * win.slide : 0)
        y: restY + (win.vertical ? 0 : (win.pos === "top" ? -1 : 1) * hide * win.slide)
        HoverHandler { id: barHover }
        // drop a .desktop file (from the file manager, an app list…) on the bar to pin that app
        DragHover {
            id: barDrag
            anchors.fill: parent; armed: false
            onDropped: drop => win.pinDropped(drop)
        }
        transformOrigin: win.pos === "top" ? Item.Top : win.pos === "left" ? Item.Left : win.pos === "right" ? Item.Right : Item.Bottom
        readonly property real extra: (win.vertical ? width : height) - win.slot
        Behavior on width { enabled: win.glide; NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
        Behavior on height { enabled: win.glide; NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
        Behavior on x { enabled: win.glide; NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
        Behavior on y { enabled: win.glide; NumberAnimation { duration: Anim.ms(220); easing.type: Easing.OutCubic } }
        // the plates of the bar in capsules: from the first to the last part between two dividers
        readonly property var plates: {
            if (!win.apart) return []
            win.layoutRev; grid.rev
            const out = [], at = win.vertical ? grid.y : grid.x
            let from = -1, to = 0
            const close = () => { if (from >= 0) out.push({ from: at + from - win.pad - 4, len: to - from + 2 * (win.pad + 4) }); from = -1 }
            for (let i = 0; i < rep.count; i++) {
                const it = rep.itemAt(i)
                if (!it) continue
                const start = win.vertical ? it.y : it.x, len = win.vertical ? it.height : it.width
                if (it.isDivider) { if (it.visible) close(); continue }
                if (!it.visible || len <= 0 || it.isSpacer) continue
                if (from < 0) from = start
                to = start + len
            }
            close()
            return out
        }
        Repeater {
            model: bar.plates.length
            Surface {
                required property int index
                readonly property var plate: bar.plates[index] || { from: 0, len: 0 }
                x: win.vertical ? 0 : plate.from; y: win.vertical ? plate.from : 0
                width: win.vertical ? parent.width : plate.len; height: win.vertical ? plate.len : parent.height
                material: "panel"; radius: win.cornerRadius; tone: win.tone
                strength: Config.get("panels.kvarts.opacity", 1, win.screen)
            }
        }
        Surface {
            visible: !win.apart
            anchors.fill: parent
            material: "panel"; tone: win.tone
            // background opacity only (content stays opaque)
            strength: Config.get("panels.kvarts.opacity", 1, win.screen)
            // the corners on the screen edge square off when the bar is flush with it
            corners: win.pos === "top" ? Cut.BottomLeft | Cut.BottomRight : win.pos === "left" ? Cut.TopRight | Cut.BottomRight
                   : win.pos === "right" ? Cut.TopLeft | Cut.BottomLeft : Cut.TopLeft | Cut.TopRight
            radius: win.innerCorner
            others: win.edgeCorner
            Behavior on radius { enabled: win.anim; NumberAnimation { duration: Anim.ms(220) } }
            Behavior on others { enabled: win.anim; NumberAnimation { duration: Anim.ms(220) } }
        }

        BarMenu { id: barMenu; anchors.fill: parent; bar: win }

        GridLayout {
            id: grid
            // The parts keep their natural length and sit in the middle of the bar, so stretching or shrinking the
            // background never moves them. Only "spread" (full/attached bars, or dynamic + spread) fills the bar.
            readonly property bool spread: win.mode === "full" || win.mode === "attached"
                                           || (win.fullNow && win.mode === "dynamic" && Config.get("panels.kvarts.expand_content", "center", win.screen) === "spread")
            readonly property real avail: (win.vertical ? bar.height : bar.width) - 2 * (win.pad + 4)
            readonly property real len: Math.max(0, spread ? avail : Math.min(win.contentLen - 2 * (win.pad + 4), avail))
            // fill "stay": the parts keep the spot they had in the floating bar (the filled strip is on the screen side)
            readonly property real keep: win.fillMode === "stay" ? bar.extra : 0
            width: win.vertical ? bar.width - (win.pos === "left" || win.pos === "right" ? keep : 0) : len
            height: win.vertical ? len : bar.height - (win.pos === "top" || win.pos === "bottom" ? keep : 0)
            x: win.vertical ? (win.pos === "left" ? keep : 0) : (bar.width - len) / 2
            y: win.vertical ? (bar.height - len) / 2 : (win.pos === "top" ? keep : 0)
            flow: win.vertical ? GridLayout.TopToBottom : GridLayout.LeftToRight
            rows: win.vertical ? 100 : 1
            columns: win.vertical ? 1 : 100
            rowSpacing: 0; columnSpacing: 0
            // Parts that have nothing to show (no tray icons, no player, no sound card, no battery…) collapse to
            // zero length, and a divider is drawn only between two stretches that both have something in them:
            // never first, last, doubled, or next to a collapsed part. `rev` re-evaluates the dividers whenever a part collapses / returns.
            property int rev: 0
            function hasContent(i) { const it = rep.itemAt(i); return !!it && !it.isDivider && !it.isSpacer && !it.empty }
            function dividerShown(i) {
                rev
                let before = false, after = false
                for (let j = i - 1; j >= 0 && !before; j--) { if (editor.order[j] === "|") break; if (hasContent(j)) before = true }
                for (let j = i + 1; j < editor.order.length && !after; j++) if (hasContent(j)) after = true
                return before && after
            }
            // the other parts alone are longer than the screen: cut at the bar's end rather than drawn past it
            clip: win.contentLen > win.maxLen + 1
            Repeater {
                id: rep
                onItemAdded: grid.rev++
                model: editor.model
                delegate: Loader {
                    id: part
                    required property string key
                    required property int index
                    readonly property string modelData: key
                    readonly property bool isDivider: modelData === "|"
                    readonly property bool isSpacer: modelData === "spacer"
                    readonly property bool empty: !item || (win.vertical ? item.implicitHeight : item.implicitWidth) <= 0
                    onEmptyChanged: grid.rev++
                    // in the editor also what has nothing to show now can be taken hold of
                    readonly property bool standsIn: editor.grow > 0 && !isDivider && (isSpacer || empty)
                    Layout.minimumWidth: standsIn && !win.vertical ? editor.standIn * editor.grow : -1
                    Layout.minimumHeight: standsIn && win.vertical ? editor.standIn * editor.grow : -1
                    readonly property bool extraLine: editor.grow > 0 && isDivider && !grid.dividerShown(index)
                    Layout.preferredWidth: extraLine && !win.vertical ? implicitWidth * editor.grow : -1
                    Layout.preferredHeight: extraLine && win.vertical ? implicitHeight * editor.grow : -1
                    opacity: editor.opacityOf(index) * (extraLine ? editor.grow : 1)
                    z: editor.dragFrom === index ? 2 : 0
                    property real aside: editor.shiftOf(index)
                    Behavior on aside { enabled: win.anim && editor.dragging && editor.dragFrom !== part.index; NumberAnimation { duration: Anim.ms(150); easing.type: Easing.OutCubic } }
                    transform: Translate { x: win.vertical ? 0 : part.aside; y: win.vertical ? part.aside : 0 }
                    visible: editor.grow > 0 || (isDivider ? grid.dividerShown(index) : (isSpacer || !empty))
                    Layout.fillWidth: modelData === "spacer" && !win.vertical
                    Layout.fillHeight: modelData === "spacer" && win.vertical
                    // a part is centred across a vertical bar (a narrower part would sit on the left edge)
                    Layout.alignment: win.vertical ? (Qt.AlignHCenter | Qt.AlignVCenter) : Qt.AlignVCenter
                    // not a built-in name → an installed panel-part package (configd publishes `parts.<id>`, packages/panel-parts),
                    // else the deprecated ~/.config/kvarts/parts/<name>.qml (see docs/CUSTOMIZING.md)
                    readonly property var builtin: ({ "menu": menuC, "tasks": tasksC, "status": statusC, "layout": layoutC, "clock": clockC, "|": dividerC, "spacer": spacerC })
                    // any other name is an applet: a panel-part package (AppletHost)
                    Component { id: appletC; AppletHost { name: modelData; bar: win; slot: win.slot; vertical: win.vertical } }
                    sourceComponent: ({ "menu": menuC, "tasks": tasksC, "status": statusC, "layout": layoutC, "clock": clockC, "|": dividerC, "spacer": spacerC })[modelData] || appletC
                }
            }
        }
    }

    BarEditor {
        id: editor
        bar: win; item: bar; repeater: rep
        slot: win.slot; vertical: win.vertical; pos: win.pos
        saved: win.parts; standard: win.standardParts.split(",")
        names: ({
            menu: { name: I18n.trc("dock parts", "App menu"), icon: "view-grid" },
            tasks: { name: I18n.trc("dock parts", "Window list"), icon: "view-list-details" },
            status: { name: I18n.trc("dock parts", "Status"), icon: "document-properties" },
            layout: { name: I18n.trc("dock parts", "Keyboard layout"), icon: "input-keyboard" },
            clock: { name: I18n.trc("dock parts", "Clock"), icon: "clock" }
        })
        onChanged: list => Config.set("panels.kvarts.layout", list.join(","), win.screen)
    }

    // ---- parts -------------------------------------------------------------------------
    Component { id: spacerC; Item { implicitWidth: 1; implicitHeight: 1 } }
    Component { id: dividerC
        Item {
            readonly property int len: win.apart ? win.capsuleGap + 2 * (win.pad + 4) : 9
            implicitWidth: win.vertical ? win.slot : len; implicitHeight: win.vertical ? len : win.slot
            Rectangle { visible: !win.apart; anchors.centerIn: parent; color: win.tone.of(Theme.line)
                width: win.vertical ? win.slot - 2 * win.dividerInset : 1; height: win.vertical ? 1 : win.slot - 2 * win.dividerInset }
        }
    }

    function pinDropped(drop) {
        let pinned = false
        for (const u of drop.urls) {
            const m = String(u).match(/([^\/]+)\.desktop$/)
            if (m) { Apps.pin(m[1]); pinned = true }
        }
        // anything else is refused, so that whoever it came from does not think it was moved
        if (pinned) drop.accept(Qt.CopyAction); else drop.accepted = false
    }

    // magnification around the cursor (0..1) for a part at `it`: cosine falloff, as on macOS
    function magAt(it, dep) {
        if (magnify <= 0 || !it) return 0
        if (!barHover.hovered) return 0
        const c = it.mapToItem(bar, it.width / 2, it.height / 2)
        const p = barHover.point.position
        const reach = slot * 2.2
        const d = Math.abs(vertical ? p.y - c.y : p.x - c.x)
        return d >= reach ? 0 : (Math.cos(Math.PI * d / reach) + 1) / 2
    }

    Component { id: menuC
        HitArea {
            id: menuPart
            implicitWidth: win.slot; implicitHeight: win.slot
            name: I18n.tr("Apps"); gap: -4
            // the start button magnifies like the task icons
            property real mag: win.magAt(menuPart, win.layoutRev)
            onXChanged: win.layoutRev++
            onYChanged: win.layoutRev++
            onWidthChanged: win.layoutRev++
            onHeightChanged: win.layoutRev++
            Behavior on mag { enabled: win.anim; NumberAnimation { duration: Anim.ms(110); easing.type: Easing.OutCubic } }
            readonly property real lift: mag * win.slot * 0.18
            readonly property int dir: win.pos === "top" || win.pos === "left" ? 1 : -1
            onClicked: Shell.toggle("launcher")
            Cut { anchors.centerIn: parent; width: win.slot - 12; height: width; size: win.plateCorner
                  fill: win.tone.of(parent.pressed ? Style.quiet.press.fill : parent.hovered ? Style.quiet.hover.fill : Style.quiet.fill) }
            readonly property string iconName: String(Config.get("panels.kvarts.menu_icon", "kvarts", win.screen))
            readonly property int iconPx: Config.get("panels.kvarts.menu_icon_size", 40, win.screen)
            readonly property bool logo: iconName === "kvarts"
            Image {
                id: mi
                visible: false; asynchronous: Icons.apart(source)
                width: parent.iconPx; height: parent.iconPx
                sourceSize: Qt.size(parent.iconPx * 2, parent.iconPx * 2)
                smooth: true; mipmap: true
                source: parent.iconName === "letter" ? "" : parent.logo ? "file://" + Quickshell.shellPath("assets/kvarts-logo.svg")
                        : parent.iconName.startsWith("/") ? "file://" + parent.iconName : Quickshell.iconPath(parent.iconName, true)
            }
            MultiEffect {
                anchors.centerIn: parent; width: mi.width; height: mi.height
                anchors.horizontalCenterOffset: win.vertical ? parent.dir * parent.lift : 0
                anchors.verticalCenterOffset: win.vertical ? 0 : parent.dir * parent.lift
                scale: 1 + win.magnify * parent.mag
                transformOrigin: win.pos === "top" ? Item.Top : win.pos === "left" ? Item.Left : win.pos === "right" ? Item.Right : Item.Bottom
                source: mi; visible: parent.iconName !== "letter"
                colorization: parent.logo || Config.get("panels.kvarts.menu_icon_tint", false, win.screen) ? 1 : 0
                colorizationColor: win.tone.of(Theme.inkBright)
            }
            Text { visible: parent.iconName === "letter"; anchors.centerIn: parent; text: "K"; color: win.tone.of(Theme.inkBright)
                   anchors.horizontalCenterOffset: win.vertical ? parent.dir * parent.lift : 0
                   anchors.verticalCenterOffset: win.vertical ? 0 : parent.dir * parent.lift
                   scale: 1 + win.magnify * parent.mag
                   font.family: Theme.fontMono; font.pixelSize: parent.iconPx; font.bold: true }
        }
    }

    Component { id: tasksC
        Grid {
            id: tgrid
            flow: win.vertical ? Grid.TopToBottom : Grid.LeftToRight
            rows: win.vertical ? 100 : 1
            columns: win.vertical ? 1 : 100
            // icons that change place glide there (dragging one to a new slot, or an app opening)
            move: Transition { enabled: win.anim && !tgrid.settling; NumberAnimation { properties: "x,y"; duration: Anim.ms(180); easing.type: Easing.OutCubic } }
            // drag state: which task is being dragged and the slot it would land in (-1: none)
            property int dragFrom: -1
            property int dropAt: -1
            property bool settling: false      // the drop is being applied: nothing glides from its old place
            Repeater {
                model: Windows.groupKeys
                delegate: Item {
                    id: task
                    required property string key
                    readonly property var modelData: Windows.group(key) || ({ app: key, windows: [], pinned: false })
                    required property int index
                    readonly property bool running: modelData.windows.length > 0
                    readonly property bool allMinimized: running && modelData.windows.every(w => w.minimized)
                    readonly property bool isActive: modelData.windows.some(w => w.id === Windows.active)
                    readonly property bool secret: modelData.windows.some(w => w.hidden)     // left out of screen shares
                    readonly property bool attn: modelData.windows.some(w => w.attention)
                    // macOS-style magnification: cosine falloff around the cursor
                    readonly property real reach: win.slot * 2.2
                    // driven by the cursor anywhere over the bar, not by hovering an icon
                    readonly property real rawMag: {
                        if (win.magnify <= 0) return 0
                        if (!barHover.hovered) return 0
                        const _rev = win.layoutRev   // re-evaluate when the bar or any icon moved
                        const c = task.mapToItem(bar, width / 2, height / 2)
                        const p = barHover.point.position
                        const d = Math.abs(win.vertical ? p.y - c.y : p.x - c.x)
                        return d >= reach ? 0 : (Math.cos(Math.PI * d / reach) + 1) / 2
                    }
                    property real mag: rawMag
                    // ---- tell the window manager where this icon is: minimising windows fly to it
                    // only the windows on THIS screen fly to this bar's icon (every bar lists all windows)
                    readonly property var iconWindows: win.screen ? modelData.windows.filter(w => w.output === win.screen.name).map(w => w.id) : []
                    readonly property string windowIds: iconWindows.join(",")
                    // geometry changes only restart the coalescing timer; the key itself carries just the window set and epoch
                    readonly property string iconKey: windowIds + "|" + Windows.epoch
                    onIconKeyChanged: reportT.restart()
                    onXChanged: { win.layoutRev++; reportT.restart() }
                    onYChanged: { win.layoutRev++; reportT.restart() }
                    onWidthChanged: { win.layoutRev++; reportT.restart() }
                    onHeightChanged: { win.layoutRev++; reportT.restart() }
                    Connections { target: win
                        function onLayoutRevChanged() { reportT.restart() }
                        function onShownChanged() { reportT.restart() }
                        function onWidthChanged() { reportT.restart() }
                        function onHeightChanged() { reportT.restart() } }
                    Timer { id: reportT; interval: 250
                        onTriggered: {
                            if (!task.running || !win.screen || task.width <= 0) return
                            const p = task.mapToItem(null, 0, 0)
                            // where the bar's window sits on its screen (the surface anchors to an edge)
                            const ox = win.anchors.left && !win.anchors.right ? 0 : win.anchors.right && !win.anchors.left ? win.screen.width - win.width : (win.screen.width - win.width) / 2
                            const oy = win.anchors.top && !win.anchors.bottom ? 0 : win.anchors.bottom && !win.anchors.top ? win.screen.height - win.height : (win.screen.height - win.height) / 2
                            // where it rests, not where the bar is on its way in or out
                            let x = ox + p.x - (bar.x - bar.restX), y = oy + p.y - (bar.y - bar.restY), w = task.width, h = task.height
                            // the window goes in at the bar's edge (kwin/motion/genie.h): of a hidden bar that is the screen's
                            if (!win.shown) {
                                if (win.vertical) { x = win.pos === "left" ? 0 : win.screen.width - 1; w = 1 }
                                else { y = win.pos === "top" ? 0 : win.screen.height - 1; h = 1 }
                            }
                            Windows.iconAt(task.iconWindows, win.screen.name, Math.round(x), Math.round(y), Math.round(w), Math.round(h))
                        }
                    }
                    // ---- drag to rearrange
                    property real dragX: 0
                    property real dragY: 0
                    readonly property bool dragging: dh.active
                    z: dragging || settle.running ? 50 : 0
                    // while another icon is dragged over, this one steps aside to open its new place
                    property real shift: {
                        const from = tgrid.dragFrom, to = tgrid.dropAt
                        if (from < 0 || index === from) return 0
                        const cell = win.vertical ? height : width
                        if (from < index && index <= to) return -cell
                        if (to <= index && index < from) return cell
                        return 0
                    }
                    Behavior on shift { enabled: win.anim && !tgrid.settling; NumberAnimation { duration: Anim.ms(150); easing.type: Easing.OutCubic } }
                    transform: Translate { x: win.vertical ? 0 : task.shift; y: win.vertical ? task.shift : 0 }
                    ParallelAnimation {      // the dropped icon goes the rest of the way into its place
                        id: settle
                        NumberAnimation { target: task; property: "dragX"; to: 0; duration: Anim.ms(120); easing.type: Easing.OutCubic }
                        NumberAnimation { target: task; property: "dragY"; to: 0; duration: Anim.ms(120); easing.type: Easing.OutCubic }
                    }
                    DragHandler {
                        id: dh
                        target: null
                        dragThreshold: 10
                        xAxis.enabled: !win.vertical
                        yAxis.enabled: win.vertical
                        onTranslationChanged: {
                            if (!active) return
                            // the icon goes no further than the run of apps
                            task.dragX = Math.max(-task.x, Math.min(tgrid.width - task.width - task.x, translation.x))
                            task.dragY = Math.max(-task.y, Math.min(tgrid.height - task.height - task.y, translation.y))
                            const cell = win.vertical ? task.height : task.width
                            const c = task.mapToItem(tgrid, task.width / 2 + translation.x, task.height / 2 + translation.y)
                            const to = Math.floor((win.vertical ? c.y : c.x) / cell)
                            tgrid.dropAt = Math.max(0, Math.min(Windows.groupKeys.count - 1, to))
                        }
                        onActiveChanged: {
                            if (active) {
                                taskTip.dismiss()
                                settle.stop(); task.dragX = 0; task.dragY = 0
                                tgrid.dragFrom = task.index; tgrid.dropAt = task.index
                                return
                            }
                            const to = tgrid.dropAt, x0 = task.x + task.dragX, y0 = task.y + task.dragY
                            tgrid.settling = true
                            tgrid.dragFrom = -1; tgrid.dropAt = -1
                            if (to >= 0 && to !== task.index) Windows.moveGroup(task.key, to)
                            tgrid.forceLayout()
                            // from where it was let go to where it now stands
                            task.dragX = x0 - task.x; task.dragY = y0 - task.y
                            tgrid.settling = false
                            if (win.anim) settle.restart(); else { task.dragX = 0; task.dragY = 0 }
                        }
                    }
                    Behavior on mag { enabled: win.anim; NumberAnimation { duration: Anim.ms(110); easing.type: Easing.OutCubic } }
                    implicitWidth: win.vertical ? win.slot : win.taskCell
                    implicitHeight: win.vertical ? win.taskCell : win.slot

                    // a fast wheel sends dozens of ticks a second: the first goes through at once, the rest are
                    // added up and applied together every 50 ms (finding the streams is the costly part)
                    property real wheelAcc: 0
                    function changeVolume(delta) {
                        wheelAcc += delta
                        if (wheelT.running) return
                        applyVolume()
                        wheelT.start()
                    }
                    Timer { id: wheelT; interval: 50; repeat: true
                            onTriggered: { if (task.wheelAcc !== 0) task.applyVolume(); else stop() } }
                    function applyVolume() {
                        const delta = wheelAcc
                        wheelAcc = 0
                        const id = String(modelData.app).replace(/\.desktop$/, "")
                        const e = Apps.entry(modelData.app)
                        // a launcher's name, the last part of a reverse-domain id, the program it starts, and its window
                        // class (spotify-launcher starts "spotify": only StartupWMClass says so)
                        const names = [id, id.split(".").pop(), e ? e.name : "", e && e.command && e.command.length ? String(e.command[0]).split("/").pop() : "", e ? e.startupClass : ""]
                        const v = Audio.changeAppVolume(modelData.windows.map(w => w.pid), names, delta)
                        volumeChip.text = v < 0 ? I18n.tr("No sound") : Math.round(v * 100) + "%"
                        volumeTimer.restart()
                    }
                    Timer { id: volumeTimer; interval: 1200 }
                    Surface {
                        material: "notice"
                        visible: volumeTimer.running
                        anchors.centerIn: parent; z: 4
                        width: volumeChip.implicitWidth + 12; height: volumeChip.implicitHeight + 6; radius: Theme.rTag
                        Text { id: volumeChip; anchors.centerIn: parent; color: Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                    }
                    // hairline between tasks, on the trailing edge of the place in the row: it stays there while the icons
                    // are dragged and step aside. Positioned with x/y, not anchors: anchors set for one orientation stayed
                    // in place after switching to the other, and stretched it over the cell
                    Rectangle {
                        visible: Config.get("panels.kvarts.separators", true, win.screen) && task.index < Windows.groups.length - 1
                        width: win.vertical ? win.slot - 2 * win.dividerInset : 1
                        height: win.vertical ? 1 : win.slot - 2 * win.dividerInset
                        x: win.vertical ? (parent.width - width) / 2 : parent.width - width
                        y: win.vertical ? parent.height - height : (parent.height - height) / 2
                        transform: Translate { x: win.vertical ? 0 : -task.shift; y: win.vertical ? -task.shift : 0 }
                        color: win.tone.of(Theme.line)
                    }
                    Item {               // everything but the number chip and the hairline animates in/out
                        id: body; anchors.fill: parent
                        // a new task grows in (once, when it is created)
                        transformOrigin: Item.Bottom
                        // the dragged icon follows the pointer
                        transform: Translate { x: task.dragX; y: task.dragY }
                        ParallelAnimation { id: growAnim
                            NumberAnimation { target: body; property: "scale"; from: 0.5; to: 1; duration: Anim.ms(200); easing.type: Easing.OutBack }
                            NumberAnimation { target: body; property: "opacity"; from: 0; to: 1; duration: Anim.ms(160) } }
                        Component.onCompleted: if (win.anim && !task.modelData.pinned) growAnim.start()
                    Cut {                // the active app sits on a plate
                        id: plate
                        readonly property real side: (win.slot - 12) * win.taskScale
                        x: win.titles ? 4 : (parent.width - width) / 2; y: (parent.height - height) / 2
                        width: win.titles ? parent.width - 8 : side; height: side
                        size: win.plateCorner
                        // hover needs the pointer on the bar now: a task that was hovered and then moved keeps containsMouse
                        fill: win.tone.of(ma.pressed ? Style.row.press.fill : task.isActive ? Style.row.on.fill : ma.hovered && barHover.hovered ? Style.row.hover.fill : Style.row.fill)
                        line: win.tone.of(task.attn ? Theme.red : task.isActive && win.plateLine ? Theme.plate : "transparent")
                    }
                    LaunchPulse { id: launch; running: Windows.isLaunching(task.key) }
                    AppIcon {
                        id: ticon
                        // magnified icons also lift away from the screen edge, so they stand out over the bar
                        readonly property real lift: task.mag * win.slot * 0.18
                        readonly property int dir: win.pos === "top" || win.pos === "left" ? 1 : -1
                        x: (win.titles ? 12 : (parent.width - width) / 2) + (win.vertical ? dir * lift : 0)
                        y: (parent.height - height) / 2 - (win.vertical ? 0 : 2) + (win.vertical ? 0 : dir * lift)
                        app: task.modelData.app; icon: Windows.iconOf(task.modelData); size: win.taskIcon
                        // magnification × press squeeze (Windows-11 style, as in the old Plasma bar)
                        // no squeeze when this click is about to minimise / restore: the dip / hop is the only feedback
                        property real press: win.anim && (ma.pressedButtons & Qt.LeftButton) && !task.allMinimized && !task.isActive ? 0.8 : 1
                        scale: 1 + win.magnify * task.mag
                        Behavior on press { NumberAnimation { duration: Anim.ms(130); easing.type: Easing.OutBack; easing.overshoot: 2.5 } }
                        transformOrigin: win.pos === "top" ? Item.Top : win.pos === "left" ? Item.Left : win.pos === "right" ? Item.Right : Item.Bottom
                        // several windows of one app: copies of the icon peek out behind it, like a stack
                        Repeater {
                            model: win.stack ? Math.max(0, Math.min(task.modelData.windows.length - 1, 2)) : 0
                            AppIcon {
                                required property int index
                                readonly property int depth: index + 1
                                app: task.modelData.app; icon: Windows.iconOf(task.modelData); size: win.taskIcon
                                z: -depth; x: depth * 3.5; y: -depth * 3
                                scale: 1 - depth * 0.06; opacity: depth === 1 ? 0.5 : 0.25
                            }
                        }
                        transform: [
                            Scale { origin.x: ticon.width / 2; origin.y: ticon.height / 2; xScale: ticon.press * launch.zoom; yScale: ticon.press * launch.zoom },
                            Translate { x: win.vertical ? -ticon.dir * ticon.off : 0; y: win.vertical ? 0 : -ticon.dir * ticon.off } ]
                        property real bd: 0
                        readonly property real off: bd - launch.lift * win.taskIcon
                        opacity: launch.active ? launch.fade : task.running || ma.hovered ? 1 : 0.8
                        // dip when minimised, hop when restored or when the app opens
                        SequentialAnimation { id: dipAnim
                            NumberAnimation { target: ticon; property: "bd"; to: win.taskIcon * 0.18; duration: Anim.ms(110); easing.type: Easing.OutCubic }
                            PauseAnimation { duration: Anim.ms(40) }
                            NumberAnimation { target: ticon; property: "bd"; to: 0; duration: Anim.ms(150); easing.type: Easing.InOutCubic } }
                        SequentialAnimation { id: hopAnim
                            NumberAnimation { target: ticon; property: "bd"; to: -win.taskIcon * 0.22; duration: Anim.ms(110); easing.type: Easing.OutCubic }
                            PauseAnimation { duration: Anim.ms(40) }
                            NumberAnimation { target: ticon; property: "bd"; to: 0; duration: Anim.ms(150); easing.type: Easing.InOutCubic } }
                        property bool ready: false
                        Component.onCompleted: ready = true
                        Connections {
                            target: task
                            function onAllMinimizedChanged() {
                                if (!ticon.ready || !win.anim) return
                                dipAnim.stop(); hopAnim.stop()
                                if (task.allMinimized) dipAnim.start(); else hopAnim.start()
                            }
                            function onRunningChanged() {
                                if (!ticon.ready || !win.anim || !task.running) return
                                dipAnim.stop(); hopAnim.stop(); hopAnim.start()
                            }
                        }
                    }
                    Rectangle {
                        visible: task.secret
                        x: ticon.x + ticon.width - width * 0.7; y: ticon.y + ticon.height - height * 0.8
                        width: 14; height: 14; radius: 7
                        color: Theme.paper; border.width: 1; border.color: Theme.line
                        Icon { anchors.centerIn: parent; size: 10; weight: 1.8; name: "view-hidden-symbolic"; color: Theme.inkBright }
                    }
                    Text {
                        visible: win.titles
                        x: 12 + win.taskIcon + 8; width: parent.width - x - 8
                        anchors.verticalCenter: parent.verticalCenter
                        elide: Text.ElideRight
                        text: (task.modelData.windows[0] || {}).title || task.modelData.app
                        color: win.tone.of(task.isActive ? Theme.inkBright : Theme.dim)
                        font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                    }
                    // running marker: a dot per window (a dash for the active one). On a vertical bar it stands on the
                    // screen-edge side of the cell as a column, like a dock's marker
                    Grid {
                        visible: win.indicator === "dots" && task.running
                        flow: win.vertical ? Grid.TopToBottom : Grid.LeftToRight
                        rows: win.vertical ? 100 : 1
                        columns: win.vertical ? 1 : 100
                        x: win.vertical ? (win.pos === "left" ? 2 : parent.width - width - 2) : (parent.width - width) / 2
                        y: win.vertical ? (parent.height - height) / 2 : parent.height - height - 4
                        spacing: 2
                        Repeater {
                            model: Math.min(task.modelData.windows.length, win.taskCell >= 36 ? 4 : 1)
                            Rectangle {
                                required property int index
                                readonly property real len: Math.min(task.isActive && index === 0 ? 11 : 4, win.taskCell - 2)
                                width: win.vertical ? 3 : len; height: win.vertical ? len : 3
                                color: win.tone.of(task.attn ? Theme.redBright : task.isActive ? Theme.inkBright : Theme.ink)
                                opacity: task.attn || task.isActive ? 1 : ((task.modelData.windows[index] || {}).minimized ? 0.4 : 0.9)
                            }
                        }
                    }
                    Rectangle {
                        visible: win.indicator === "line" && task.running
                        readonly property real len: Math.min(task.isActive ? 16 : 6, win.taskCell - 2)
                        x: win.vertical ? (win.pos === "left" ? 2 : parent.width - width - 2) : (parent.width - width) / 2
                        y: win.vertical ? (parent.height - height) / 2 : parent.height - height - 4
                        width: win.vertical ? 2 : len; height: win.vertical ? len : 2
                        color: win.tone.of(task.attn ? Theme.redBright : task.isActive ? Theme.inkBright : Theme.faint)
                    }
                    DragHover {
                        anchors.fill: parent
                        armed: Config.get("panels.kvarts.drag_raise", true, win.screen)
                        // starting a program takes longer: passing over a pinned icon must not do it
                        delay: Config.get("panels.kvarts.drag_delay", 500, win.screen) * (task.running ? 1 : 2)
                        onContainsDragChanged: {
                            if (containsDrag) { win.dragIcon = task; return }
                            if (win.dragIcon === task) win.dragIcon = null
                            taskTip.leave(task.key)
                        }
                        // several windows: the card with their pictures, to choose by dragging onto one
                        onTriggered: {
                            if (task.modelData.windows.length > 1 && taskTip.previews) taskTip.openFor(task, task.key)
                            else { taskTip.dismiss(); Windows.raiseGroup(task.modelData) }
                        }
                        onDropped: drop => win.pinDropped(drop)
                    }
                    HitArea {
                        id: ma
                        anchors.fill: parent; least: 0; gap: -3
                        name: { const e = Apps.entry(task.modelData.app); return e ? e.name : task.modelData.app }
                        description: [task.attn ? I18n.tr("Needs attention") : "", task.modelData.windows.map(w => w.title).join(", ")].filter(s => !!s).join(". ")
                        acceptedButtons: Qt.LeftButton | Qt.MiddleButton | Qt.RightButton
                        wheels: true
                        onHoveredChanged: hovered ? taskTip.hover(task, task.key) : taskTip.leave(task.key)
                        // plain wheel: the volume of this program, not of the whole output (Meta + wheel is
                        // the window manager's, it never gets here)
                        onWheel: wheel => {
                            if (!wheel.angleDelta.y) { wheel.accepted = false; return }
                            taskTip.dismiss()
                            task.changeVolume(wheel.angleDelta.y / 120 * 0.05)
                        }
                        onClicked: { taskTip.dismiss(); Windows.toggleGroup(task.modelData) }
                        onMiddleClicked: { taskTip.dismiss(); Windows.launch(task.modelData.app) }
                        onRightClicked: { taskTip.dismiss(); taskMenu.openFor(task, task.key) }
                    }
                    }
                    Rectangle {          // attention: a sign, not only a colour
                        visible: task.attn
                        z: 3; width: Theme.fMicro + 2; height: width; radius: width / 2; color: Theme.red
                        anchors { right: parent.right; top: parent.top; rightMargin: 2; topMargin: 2 }
                        Text { anchors.centerIn: parent; text: "!"; color: Theme.paper; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro; font.weight: Font.Bold }
                    }
                    Rectangle {          // 01, 02, … = Meta+N, on a small chip
                        visible: Config.get("panels.kvarts.show_numbers", true, win.screen) && !win.vertical && win.taskCell >= 28
                        x: 2; y: 1; z: 3
                        width: nt.implicitWidth + 4; height: nt.implicitHeight; color: Theme.paper
                        Text { id: nt; anchors.centerIn: parent
                               text: (task.index + 1 < 10 ? "0" : "") + (task.index + 1)
                               color: Theme.ink; opacity: task.isActive ? 0.95 : 0.45
                               font.family: Theme.fontMono; font.pixelSize: Theme.fMicro }
                    }
                }
            }
        }
    }

    Component { id: layoutC
        KbLayout { slot: win.slot; vertical: win.vertical; bar: win }
    }
    Component { id: statusC
        Item {
            implicitWidth: win.vertical ? win.slot : st.implicitWidth
            implicitHeight: win.vertical ? (st.implicitWidth > 0 ? win.slot : 0) : win.slot
            SystemStatus { id: st; anchors.centerIn: parent; bar: win }
        }
    }

    Component { id: clockC
        Item {
            readonly property bool dateOn: Config.get("panels.kvarts.clock_date", true, win.screen)
            readonly property bool sec: Config.get("general.clock_seconds", false)
            readonly property bool h24: Config.get("general.clock24", true)
            // vertical bar: the hour over the minutes (seconds, AM/PM and a short date small below), all centred
            implicitWidth: win.vertical ? win.slot : times.implicitWidth + 28
            implicitHeight: win.vertical ? vcol.implicitHeight + 16 : win.slot
            ClockArea { bar: win }
            Column {
                id: vcol
                visible: win.vertical
                anchors.centerIn: parent
                spacing: 0
                Text { anchors.horizontalCenter: parent.horizontalCenter; color: win.tone.of(Theme.inkBright)
                       font.family: Theme.fontMono; font.pixelSize: Theme.fRow; lineHeight: 0.95
                       text: Qt.formatDateTime(clock.now, h24 ? "HH" : "h") }
                Text { anchors.horizontalCenter: parent.horizontalCenter; color: win.tone.of(Theme.inkBright)
                       font.family: Theme.fontMono; font.pixelSize: Theme.fRow; lineHeight: 0.95
                       text: Qt.formatDateTime(clock.now, "mm") }
                Text { visible: sec || !h24; anchors.horizontalCenter: parent.horizontalCenter; color: win.tone.of(Theme.dim)
                       font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
                       text: Qt.formatDateTime(clock.now, sec ? (h24 ? "ss" : "ss AP") : "AP") }
                Item { visible: dateOn; width: 1; height: 4 }
                Text { visible: dateOn; anchors.horizontalCenter: parent.horizontalCenter; color: win.tone.of(Theme.dim)
                       font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
                       text: {
                           const f = String(Config.get("panels.kvarts.date_format", "dd.MM.yyyy", win.screen)).replace(/^y+\W*|\W*y+$/g, "")
                           return clock.now.toLocaleDateString(Qt.locale(I18n.lang), f || "dd.MM")
                       } }
            }
            Item {
                id: times
                visible: !win.vertical
                anchors.centerIn: parent
                implicitWidth: win.wideClock ? ct.implicitWidth + (dateOn ? 10 + dt.implicitWidth : 0) : Math.max(ct.implicitWidth, dt.implicitWidth)
                implicitHeight: ct.implicitHeight + (dateOn && !win.wideClock ? dt.implicitHeight : 0)
                Text {
                    id: ct
                    anchors.horizontalCenter: win.wideClock ? undefined : parent.horizontalCenter
                    color: win.tone.of(Theme.inkBright); font.family: win.wideClock ? Theme.fontUi : Theme.fontMono
                    font.pixelSize: win.wideClock ? Theme.fTitle : dateOn ? Theme.fBody : Theme.fLabel; font.weight: win.wideClock ? Font.DemiBold : Font.Normal
                    text: Qt.formatDateTime(clock.now, h24 ? (sec ? "HH:mm:ss" : "HH:mm") : (sec ? "h:mm:ss AP" : "h:mm AP"))
                }
                Text {
                    id: dt
                    visible: dateOn
                    x: ct.implicitWidth + 10; y: win.wideClock ? ct.baselineOffset - baselineOffset : ct.implicitHeight
                    anchors.horizontalCenter: win.wideClock ? undefined : parent.horizontalCenter
                    color: win.tone.of(Theme.dim); font.family: win.wideClock ? Theme.fontUi : Theme.fontMono; font.pixelSize: win.wideClock ? Theme.fLabel : Theme.fMicro
                    text: clock.now.toLocaleDateString(Qt.locale(I18n.lang), Config.get("panels.kvarts.date_format", "dd.MM.yyyy", win.screen))
                }
            }
        }
    }
    Clock { id: clock; seconds: Config.get("general.clock_seconds", false) }
}
