.pragma library
// A colour or font option of a widget with `sources` (options.toml). What is stored is one string: "theme:<token>",
// "wallpaper:<role>" (colours) or an own one, "#rrggbb[aa]" or a font family; the own one is also remembered under
// "<key>.own". The widget is handed the colour or the family itself. The names are checked in
// crates/kvarts-config/src/schema.rs (keep the two in step).
const themeColours = ["accent", "ink-bright", "ink", "dim", "gold", "red", "paper", "well"]
const wallpaperColours = ["accent", "dominant", "light", "dark"]

const sourced = o => !!(o.sources && o.sources.length)
const isOwn = v => typeof v === "string" && v !== "" && !v.startsWith("theme:") && !v.startsWith("wallpaper:")
function sourceOf(v) {
    const s = String(v)
    return s.startsWith("theme:") ? "theme" : s.startsWith("wallpaper:") ? "wallpaper" : "own"
}

// what is stored, in today's form: the older keys (`was`) turned into the value, an empty value left to the default
function migrate(fields, stored) {
    const out = Object.assign({}, stored)
    for (const o of fields) {
        if (!sourced(o)) continue
        const was = o.was
        if (was && (out[was.source] !== undefined || (was.role && out[was.role] !== undefined))) {
            const own = isOwn(out[o.key]) ? out[o.key] : ""
            const from = out[was.source] === undefined ? sourceOf(o.default) : out[was.source]
            if (own) out[o.key + ".own"] = own
            out[o.key] = from === "theme" ? "theme:accent"
                : from === "wallpaper" ? "wallpaper:" + ((was.role && out[was.role]) || "accent")
                : own || "theme:accent"
            delete out[was.source]
            if (was.role) delete out[was.role]
        }
        if (out[o.key] === "") delete out[o.key]
    }
    return out
}

// the stored options after the user has set `key` to `value`
function write(fields, stored, key, value) {
    const out = migrate(fields, stored)
    if (fields.some(o => o.key === key && sourced(o))) {
        const own = isOwn(value) ? value : out[key]
        if (isOwn(own)) out[key + ".own"] = own
    }
    out[key] = value
    return out
}

// the colour a value stands for, as QML writes it. `theme`: { token: colour }, `wallpaper`: { role: colour }, empty
// until the picture has been looked at: the theme's accent stands in
function resolve(value, theme, wallpaper) {
    const s = String(value === undefined ? "" : value)
    const name = s.slice(s.indexOf(":") + 1)
    const from = sourceOf(s)
    if (from === "theme") return theme[name] || theme.accent
    if (from === "wallpaper") return wallpaper[name] || theme.accent
    // QML reads eight digits as #aarrggbb
    return s.length === 9 ? "#" + s.slice(7) + s.slice(1, 7) : s
}

// the family a font value stands for. `fonts`: the theme's { ui, mono }
function family(value, fonts) {
    const s = String(value === undefined ? "" : value)
    return sourceOf(s) === "theme" ? fonts[s.slice(6)] || fonts.ui : s
}
