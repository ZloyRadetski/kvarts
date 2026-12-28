import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0
import "optionSource.js" as OptionSource

// The small window by a widget in the editor: one row for each option the widget declares in options.toml.
//   options: [{ key, kind, title, desc, default, min, max, step, unit, choices, when }]
//   values:  { key: value } (what is set, with the defaults filled in)
//   changed(key, value) asks for a new value; the owner stores it and passes `values` back.
//   `header` is a title over a group; `action` is a button, acted(key) says it was pressed.
//   An `app` is chosen in the window of installed applications, an `icon` in the icon window.
//   A `list` of `item`s (text, file, app, zone) is edited with ListField.
//   A text with `browse` (file, image, folder) is chosen in the system file chooser.
//   Taller than `maxHeight`, the rows scroll.
//   A colour with `sources` is set from the theme, the wallpaper or by hand (optionSource.js); `themeColors` and
//   `wallpaperColors` paint the swatches. A font is the theme's interface or monospace one, or an own family.
//   preview: { key: value } tried while the user drags or types, not stored: the owner lays it over `values`.
// Rows are built once for a list of options: a new value only shows or hides them (`when`), so a drag goes on.
Surface {
    material: "menu"
    id: root
    property var options: []
    property var values: ({})
    signal changed(string key, var value)
    signal acted(string key)
    property real maxHeight: 100000
    property var themeColors: ({})
    property var wallpaperColors: ({})
    function sourceName(s, font) { return s === "theme" ? I18n.tr("Theme") : s === "wallpaper" ? I18n.tr("Wallpaper") : font ? I18n.tr("Own font") : I18n.tr("Own colour") }
    function themeFont(name) { return name === "mono" ? Theme.fontMono : Theme.fontUi }
    function colourName(source, name) {
        if (source === "wallpaper") return ({ "accent": I18n.tr("Vivid"), "dominant": I18n.tr("Main"), "light": I18n.tr("Light"), "dark": I18n.tr("Dark") })[name] || name
        return ({ "accent": I18n.tr("Accent"), "ink-bright": I18n.tr("Bright text"), "ink": I18n.tr("Text"), "dim": I18n.tr("Dim text"),
                  "gold": I18n.tr("Gold"), "red": I18n.tr("Red"), "paper": I18n.tr("Surface"), "well": I18n.tr("Deep background") })[name] || name
    }
    property var preview: ({})
    property var queued: ({})       // the latest of what is not in `preview` yet: it gets there once a frame
    // compared as text: the same options handed over again must not rebuild the rows
    readonly property string signature: JSON.stringify(options)
    function applies(o) { return !o.when || o.when.every(c => Array.isArray(c.is) ? c.is.includes(values[c.key]) : values[c.key] === c.is) }

    function draft(key, value) {
        if (!visible) return
        queued[key] = value
        frame.start()
    }
    function show() {
        frame.stop()
        if (Object.keys(queued).length === 0) return
        preview = Object.assign({}, preview, queued)
        queued = ({})
    }
    function forget(key) {
        delete queued[key]
        if (!(key in preview)) return
        const rest = Object.assign({}, preview)
        delete rest[key]
        preview = rest
    }
    // stored first, then the preview goes: the widget never sees the old value in between
    function change(key, value) { delete queued[key]; changed(key, value); forget(key) }
    function commit(key) {
        const v = key in queued ? queued[key] : preview[key]
        if (v !== undefined) change(key, v)
    }
    function drop() { frame.stop(); queued = ({}); if (Object.keys(preview).length > 0) preview = ({}) }
    onVisibleChanged: if (!visible) drop()
    FrameAnimation { id: frame; onTriggered: root.show() }

    width: 260
    height: Math.min(col.height + 20, maxHeight)
    // sliders take the wheel themselves, what they leave scrolls the rows; a drag is never taken for a scroll
    function scroll(by) { flick.contentY = Math.max(0, Math.min(flick.contentHeight - flick.height, flick.contentY + by)) }
    MouseArea { anchors.fill: parent; onWheel: wheel => root.scroll(-wheel.angleDelta.y / 2) }

    Flickable {
        id: flick
        x: 10; y: 10; width: parent.width - 20; height: parent.height - 20
        contentWidth: width; contentHeight: col.height
        interactive: false
        clip: contentHeight > height
        onContentHeightChanged: root.scroll(0)
        onHeightChanged: root.scroll(0)

    Column {
        id: col
        width: flick.width
        spacing: 10
        Repeater {
            model: JSON.parse(root.signature)
            delegate: Column {
                id: row
                required property var modelData
                readonly property var o: modelData
                readonly property var v: root.values[o.key]
                readonly property bool font: o.kind === "font"
                readonly property bool sourced: (o.kind === "color" || font) && OptionSource.sourced(o)
                readonly property string from: sourced ? OptionSource.sourceOf(v) : ""
                readonly property string named: from === "theme" || from === "wallpaper" ? String(v).slice(from.length + 1) : ""
                // another source: its colour is the field's default, else the accent; own starts from the colour last set by hand
                function choose(source) {
                    const first = font ? ":ui" : ":accent"
                    if (source === "own") {
                        if (from !== "own") {
                            const kept = root.values[o.key + ".own"]
                            const now = font ? root.themeFont(named) : String(OptionSource.resolve(v, root.themeColors, root.wallpaperColors))
                            root.draft(o.key, kept || (!font && now.length === 9 ? "#" + now.slice(3) + now.slice(1, 3) : now))
                            root.show()
                        }
                        if (font) ownFont.open(); else own.open()
                    } else if (from !== source) {
                        own.close()
                        ownFont.close()
                        root.change(o.key, OptionSource.sourceOf(o.default) === source ? o.default : source + first)
                    }
                }
                width: col.width
                spacing: 4
                visible: root.applies(o)
                SectionLabel { visible: row.o.kind === "header"; width: parent.width; height: visible ? implicitHeight : 0; text: row.o.kind === "header" ? row.o.title : "" }
                Item {
                    visible: row.o.kind !== "header" && !(row.o.kind === "action" && !row.o.button)
                    width: parent.width; height: Math.max(name.implicitHeight, toggle.visible ? toggle.height : 0)
                    Text { id: name; width: parent.width - (toggle.visible ? 44 : 0); elide: Text.ElideRight; text: row.o.title
                           color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel }
                    Toggle { id: toggle; framed: true; name: row.o.title; visible: row.o.kind === "toggle"; anchors.right: parent.right; checked: row.v === true
                             onToggled: on => root.change(row.o.key, on) }
                    Text { visible: row.o.kind === "slider" || row.o.kind === "number"; anchors.right: parent.right
                           text: (Math.round(Number(row.v) * 100) / 100) + (row.o.unit || ""); color: Theme.inkBright; font.family: Theme.fontMono; font.pixelSize: Theme.fLabel }
                }
                TextButton { visible: row.o.kind === "action"; text: row.o.button || row.o.title; onClicked: root.acted(row.o.key) }
                LevelSlider {
                    visible: row.o.kind === "slider" || row.o.kind === "number"
                    width: parent.width; height: visible ? implicitHeight : 0
                    readonly property real lo: row.o.min === null ? 0 : row.o.min
                    readonly property real hi: row.o.max === null ? 1 : row.o.max
                    value: hi > lo ? (Number(row.v) - lo) / (hi - lo) : 0
                    step: row.o.step ? row.o.step / (hi - lo) : 0.05
                    readonly property real notches: row.o.step ? (hi - lo) / row.o.step : 0
                    steps: Math.abs(notches - Math.round(notches)) < 0.01 ? Math.round(notches) : 0
                    onMoved: v => {
                        let x = lo + v * (hi - lo)
                        if (row.o.step) x = lo + Math.round((x - lo) / row.o.step) * row.o.step
                        x = Math.max(lo, Math.min(hi, x))
                        // the wheel and the arrows have no release to wait for
                        if (dragging) root.draft(row.o.key, x); else root.change(row.o.key, x)
                    }
                    onReleased: root.commit(row.o.key)
                    onCanceled: root.forget(row.o.key)
                }
                Flow {
                    visible: row.o.kind === "choice"
                    width: parent.width; spacing: 4
                    Repeater {
                        model: row.o.kind === "choice" ? row.o.choices : []
                        TextButton { required property var modelData; text: modelData.label; chosen: row.v === modelData.value; onClicked: root.change(row.o.key, modelData.value) }
                    }
                }
                Row {
                    visible: row.o.kind === "text" && !!row.o.browse
                    height: visible ? implicitHeight : 0; spacing: 4
                    FileButton {
                        width: Math.min(implicitWidth, col.width - 40)
                        value: row.o.browse ? String(row.v ?? "") : ""
                        what: row.o.browse || "file"
                        title: row.o.title
                        onPicked: path => root.change(row.o.key, path)
                    }
                    TextButton { visible: String(row.v ?? "") !== ""; text: "×"; tip: I18n.tr("Clear"); onClicked: root.change(row.o.key, "") }
                }
                Field {
                    visible: row.o.kind === "text" && !row.o.browse
                    width: parent.width; height: visible ? implicitHeight : 0
                    text: row.o.kind === "text" ? String(row.v ?? "") : ""
                    onEdited: root.draft(row.o.key, text)
                    onAccepted: root.change(row.o.key, text)
                }
                Row {
                    visible: row.o.kind === "app"
                    height: visible ? implicitHeight : 0; spacing: 4
                    AppButton {
                        maxWidth: col.width - 40
                        value: row.o.kind === "app" ? String(row.v ?? "") : ""
                        title: row.o.title
                        onPicked: app => root.change(row.o.key, app)
                    }
                    TextButton { visible: String(row.v ?? "") !== ""; text: "×"; tip: I18n.tr("Clear"); onClicked: root.change(row.o.key, "") }
                }
                Row {
                    visible: row.o.kind === "icon"
                    height: visible ? 40 : 0; spacing: 4
                    IconButton {
                        value: row.o.kind === "icon" ? String(row.v ?? "") : ""
                        title: row.o.title
                        onPreviewed: v => root.draft(row.o.key, v)
                        onPicked: v => root.change(row.o.key, v)
                        onCanceled: root.forget(row.o.key)
                    }
                    TextButton { visible: String(row.v ?? "") !== ""; text: "×"; tip: I18n.tr("Clear"); anchors.verticalCenter: parent.verticalCenter; onClicked: root.change(row.o.key, "") }
                }
                ListField {
                    visible: row.o.kind === "list"
                    width: parent.width; height: visible ? implicitHeight : 0
                    value: row.o.kind === "list" ? row.v : []
                    item: row.o.item || "text"
                    what: row.o.browse || "file"
                    max: row.o.max || 0
                    title: row.o.title
                    onEdited: list => root.change(row.o.key, list)
                }
                // a colour with sources: where it is from, then which colour of the theme or the wallpaper
                Flow {
                    visible: row.sourced && row.o.sources.length > 1
                    width: parent.width; spacing: 4
                    Repeater {
                        model: row.sourced ? row.o.sources : []
                        TextButton { required property string modelData; text: root.sourceName(modelData, row.font); chosen: row.from === modelData; onClicked: row.choose(modelData) }
                    }
                }
                Flow {
                    visible: !row.font && row.named !== ""
                    width: parent.width; spacing: 6
                    Repeater {
                        model: row.from === "theme" ? OptionSource.themeColours : row.from === "wallpaper" ? OptionSource.wallpaperColours : []
                        Cut {
                            id: swatch
                            required property string modelData
                            readonly property bool on: row.named === modelData
                            width: 24; height: 24; size: Theme.rCtl
                            fill: OptionSource.resolve(row.from + ":" + modelData, root.themeColors, root.wallpaperColors) || "transparent"
                            lineWidth: on ? 2 : 1; line: on ? Theme.inkBright : (hit.containsMouse || activeFocus ? Theme.ink : Theme.line)
                            activeFocusOnTab: true
                            function take() { root.change(row.o.key, row.from + ":" + modelData) }
                            Keys.onSpacePressed: take()
                            Keys.onReturnPressed: take()
                            Press { down: hit.pressed }
                            MouseArea { id: hit; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: swatch.take() }
                        }
                    }
                }
                Text {
                    visible: !row.font && row.named !== ""
                    text: row.named === "" ? "" : root.colourName(row.from, row.named)
                    color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
                }
                // a font: one of the theme's two, or the family chosen in the font window
                Flow {
                    visible: row.font && row.from === "theme"
                    width: parent.width; spacing: 4
                    Repeater {
                        model: row.font ? ["ui", "mono"] : []
                        TextButton {
                            required property string modelData
                            text: modelData === "mono" ? I18n.tr("Monospace") : I18n.tr("Interface")
                            labelFont: root.themeFont(modelData); chosen: row.named === modelData
                            onClicked: root.change(row.o.key, "theme:" + modelData)
                        }
                    }
                }
                FontButton {
                    id: ownFont
                    visible: row.font && row.from === "own"
                    width: Math.min(implicitWidth, col.width)
                    height: visible ? implicitHeight : 0
                    value: row.font && row.from === "own" ? String(row.v) : ""
                    title: row.o.title
                    onPreviewed: f => root.draft(row.o.key, f)
                    onPicked: f => root.change(row.o.key, f)
                    onCanceled: root.forget(row.o.key)
                }
                // a colour: a button (opens the system picker) and its #rrggbb; empty = what the widget uses by itself
                Row {
                    visible: row.o.kind === "color" && (!row.sourced || row.from === "own")
                    height: visible ? 28 : 0; spacing: 8
                    ColorButton {
                        id: own
                        anchors.verticalCenter: parent.verticalCenter
                        value: row.o.kind === "color" ? String(row.v ?? "") : ""
                        alpha: row.o.alpha === true
                        palette: row.o.palette || []
                        title: row.o.title
                        onPreviewed: c => root.draft(row.o.key, c)
                        onPicked: c => root.change(row.o.key, c)
                        onCanceled: root.forget(row.o.key)
                    }
                    Field {
                        width: 110; anchors.verticalCenter: parent.verticalCenter
                        placeholder: row.o.alpha === true ? "#rrggbbaa" : "#rrggbb"
                        text: row.o.kind === "color" ? String(row.v ?? "") : ""
                        readonly property bool valid: text === "" || /^#[0-9a-fA-F]{6}$/.test(text) || (row.o.alpha === true && /^#[0-9a-fA-F]{8}$/.test(text))
                        // a colour with sources is never empty: "theme" is how it is left to the theme
                        onEdited: if (valid && !(row.sourced && text === "")) root.draft(row.o.key, text)
                        onAccepted: if (valid && !(row.sourced && text === "")) root.change(row.o.key, text)
                    }
                    TextButton { visible: !row.sourced && String(row.v ?? "") !== ""; text: "×"; tip: I18n.tr("Clear"); anchors.verticalCenter: parent.verticalCenter; onClicked: root.change(row.o.key, "") }
                }
            }
        }
    }
    }

    Rectangle {
        visible: flick.contentHeight > flick.height
        x: root.width - 5; width: Style.scroll.track
        y: flick.y + flick.height * flick.visibleArea.yPosition
        height: flick.height * flick.visibleArea.heightRatio
        color: Theme.dim
    }
}
