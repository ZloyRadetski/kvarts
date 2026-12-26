pragma Singleton
import Quickshell
import QtQuick

// Everything visible is a theme. Values come from the resolved theme in kvarts-configd
// (theme file + the user's overrides), so a change in Kvarts Settings repaints the shell live.
Singleton {
    function c(name, fallback) { return Config.get("theme.colors." + name, fallback) }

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
    readonly property color red:    c("red",    "#e2342a")
    readonly property color redBright: c("red-bright", "#f0574d")   // text of a danger: `red` is only a fill
    readonly property color gold:   c("gold",   "#c9a25e")

    readonly property string fontUi:   Config.get("theme.fonts.ui", "Onest")
    readonly property string fontMono: Config.get("theme.fonts.mono", "IBM Plex Mono")
    // page titles and big words: a book serif with Cyrillic, shipped in fonts/
    readonly property string fontSerif: "Cormorant Garamond"
    readonly property real radius: Config.get("theme.shape.radius", 10)
    // the shape of corners: cut at 45 degrees, or round as before. `radius` is the size in both cases
    readonly property bool cutCorners: Config.get("theme.shape.cut", 1) > 0
    readonly property real rTile: radius * 0.8     // tiles and cards
    readonly property real rCtl: radius * 0.6      // buttons, fields, the row under the pointer
    readonly property real rTag: radius * 0.5
    readonly property real rToggle: radius * 0.3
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
    readonly property int s1: 4
    readonly property int s2: 8
    readonly property int s3: 16
    readonly property int s4: 24
    readonly property int s5: 40
    readonly property int rowH: 44        // a row of a menu or a list
    readonly property int itemH: 32       // a row of a context menu
    readonly property int ctlH: 28        // buttons and fields
    readonly property int headH: 44       // the header of a menu
    readonly property real track: 1.4     // letter spacing of capital labels
}
