import QtQuick
import Kvarts 1.0
import "optionSource.js" as OptionSource

// The settings of one copy of a desktop widget, as the widget is handed them: what options.toml declares, over by
// what is set for this copy, over by what the options window is trying right now (not stored).
QtObject {
    property var info                        // the widget's entry in `widgets`
    property var stored: ({})                // what is set for this copy
    property var trying: ({})
    property Item item                       // the widget, once loaded
    property rect place                      // where it stands on the desktop
    property WidgetColors colors

    readonly property var optionList: info && info.options ? info.options : []
    readonly property var chosen: {
        const out = {}
        for (const o of optionList) out[o.key] = o.default
        return Object.assign(out, OptionSource.migrate(optionList, stored), trying)
    }
    // a widget with `bare: true` writes straight on the wallpaper unless its own plate is on
    readonly property bool plateless: !!(item && item.bare) && chosen.plate !== true
    // null: its colour stays as it is (it has a plate, or a colour of its own was chosen)
    readonly property var ink: !plateless || (chosen.color && chosen.color !== "theme:ink-bright") ? null
        : colors.inkMode === "dark" || colors.inkMode === "auto" && colors.brightAt(place) ? colors.darkInk : colors.lightInk
    // a colour or font with `sources` as what it stands for now, so it follows the theme and the wallpaper; a colour that
    // may be half transparent is stored as #rrggbbaa, and QML reads eight digits as #aarrggbb
    readonly property var cfg: {
        if (ink === null && !optionList.some(o => o.alpha || OptionSource.sourced(o))) return chosen
        const out = Object.assign({}, chosen)
        for (const o of optionList) {
            if (o.kind === "font") out[o.key] = OptionSource.family(out[o.key], { ui: Theme.fontUi, mono: Theme.fontMono })
            else if (OptionSource.sourced(o)) out[o.key] = OptionSource.resolve(out[o.key], colors.themeColors, OptionSource.sourceOf(out[o.key]) === "wallpaper" ? colors.palette : {})
            else if (o.alpha) out[o.key] = ColorPick.qml(out[o.key] ?? "")
        }
        if (ink !== null) out.color = ink
        return out
    }
    // { key: "theme" | "wallpaper" | "own" }, for a widget that draws them differently
    readonly property var cfgSources: {
        const out = {}
        for (const o of optionList) if (OptionSource.sourced(o)) out[o.key] = OptionSource.sourceOf(chosen[o.key])
        return out
    }
    // whether the colours of the wallpaper are to be worked out for it
    readonly property bool wantsPalette: !!(item && "palette" in item) || plateless && colors.inkMode === "auto"
        || optionList.some(o => OptionSource.sourced(o) && OptionSource.sourceOf(chosen[o.key]) === "wallpaper")
}
