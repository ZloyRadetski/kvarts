pragma Singleton
import Quickshell
import QtQuick

// Everything visible is a theme. Values come from the resolved theme in kvarts-configd
// (theme file + the user's overrides), so a change in Kvarts Settings repaints the shell live.
Singleton {
    function c(name, fallback) { return Config.get("theme.colors." + name, fallback) }
    /// what darkens the screen behind a window that asks for all the attention; alpha 0…1
    function scrim(alpha) { return Qt.rgba(0, 0, 0, alpha) }

    readonly property bool light: Config.get("theme.light", false)
    readonly property bool both: Config.get("theme.both", false)     // has a dark and a light half: `theme.mode`

    readonly property color well:   c("well",   "#080808")
    readonly property color sheet:  c("sheet",  "#0c0c0c")
    readonly property color paper:  c("paper",  "#111111")
    readonly property color button: c("button", "#191919")
    readonly property color raised: c("raised", "#242424")
    readonly property color line:   c("line",   "#303030")
    readonly property color plate:  c("plate",  "#3a3a3a")
    readonly property color ink:    c("ink",    "#d8d8d8")
    readonly property color inkBright: c("ink-bright", "#f2f2f2")
    readonly property color dim:    c("dim",    "#a3a3a3")
    readonly property color faint:  c("faint",  "#828282")
    readonly property color accent: c("accent", "#f2f2f2")
    readonly property color accentInk: c("accent-ink", "#111111")            // text on the accent
    readonly property color accentSoft: c("accent-soft", "#242424")          // a quiet plate under what is chosen,
    readonly property color accentSoftInk: c("accent-soft-ink", "#f2f2f2")   // and the text on it
    readonly property color red:    c("red",    "#e2342a")
    readonly property color redBright: c("red-bright", "#f0574d")   // text of a danger: `red` is only a fill
    readonly property color gold:   c("gold",   "#c9a25e")

    readonly property color scrimInk: light ? well : ink     // words right on the scrim, it is dark in a light theme too
    /// what is drawn on a fill of this colour
    function on(fill) { return light !== (fill.hslLightness > 0.55) ? accentInk : inkBright }

    readonly property string fontUi:   Config.get("theme.fonts.ui", "Onest")
    readonly property string fontMono: Config.get("theme.fonts.mono", "IBM Plex Mono")
    // page titles and big words: a book serif with Cyrillic, shipped in fonts/
    readonly property string fontSerif: "Cormorant Garamond"
    readonly property real radius: Config.get("theme.shape.radius", 10)
    // the shape of corners: cut at 45 degrees, or round as before. `radius` is the size in both cases
    readonly property bool cutCorners: Config.get("theme.shape.cut", 1) > 0
    // round corners whose curvature grows from the straight side instead of arcs
    readonly property bool continuousCorners: Config.get("theme.shape.continuous", 0) > 0
    readonly property real rTile: radius * Style.size.r_tile     // tiles and cards
    readonly property real rCtl: radius * Style.size.r_ctl      // buttons, fields, the row under the pointer
    readonly property real rTag: radius * Style.size.r_tag
    readonly property real rToggle: radius * Style.size.r_toggle
    readonly property real border: Config.get("theme.shape.border", 1)

    // one look for everything (docs/DESIGN.md): packages take their sizes from here, not numbers of their own
    // `text.scale` in per cent, 90 … 130: every size of text there is grows by it
    readonly property real textScale: Math.max(0.9, Math.min(1.3, Config.get("text.scale", 100) / 100))
    readonly property int fMicro: Math.round(10 * textScale)      // row numbers, chips
    readonly property int fLabel: Math.round(11 * textScale)      // section labels, buttons, second lines
    readonly property int fNote: Math.round(12 * textScale)       // explanations under a title
    readonly property int fBody: Math.round(13 * textScale)
    readonly property int fRow: Math.round(15 * textScale)        // a name in a large row, the search field
    readonly property int fTitle: Math.round(20 * textScale)
    readonly property int fHero: Math.round(34 * textScale)
    // spacing: the only gaps and margins there are
    readonly property int s1: Style.size.s1
    readonly property int s2: Style.size.s2
    readonly property int s3: Style.size.s3
    readonly property int s4: Style.size.s4
    readonly property int s5: Style.size.s5
    readonly property int rowH: Style.size.row        // a row of a menu or a list
    readonly property int itemH: Style.size.item       // a row of a context menu
    readonly property int ctlH: Style.size.control        // buttons and fields
    readonly property int headH: Style.size.head       // the header of a menu
    readonly property real track: Style.label.track     // letter spacing of small labels,
    // a label that is written in capitals in the text itself, as this style writes labels
    function label(t) { return Style.label.caps ? t : t.toLowerCase().replace(/[a-zа-яё]/, c => c.toUpperCase()).replace("ctrl", "Ctrl").replace("+p ", "+P ") }
    readonly property int levelH: Style.slider.big > 0 && !Style.slider.ticks ? Style.slider.big + 36 : 56     // the main level of a menu, see LevelRow
    readonly property int caps: Style.label.caps ? Font.AllUppercase : Font.MixedCase     // and whether they are capitals
}
