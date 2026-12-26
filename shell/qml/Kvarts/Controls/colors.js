.pragma library
// Colour notations. What Settings reads from its typed fields is crates/kvarts-settings/src/color.rs (keep the two
// in step). A colour is [r, g, b], 0..255, with a fourth number (alpha) only when it is not opaque.
const formats = ["hex", "rgb", "hsl", "hsv", "oklch"]

const byte = x => Math.max(0, Math.min(255, Math.round(x * 255)))
const two = x => x.toString(16).padStart(2, "0")
const alphaOf = c => c.length > 3 ? c[3] : 255
const withAlpha = (c, a) => a < 255 ? [c[0], c[1], c[2], a] : [c[0], c[1], c[2]]
// "#rrggbb", or "#rrggbbaa" (CSS order) when it is not opaque
const hex = c => "#" + withAlpha(c, alphaOf(c)).map(two).join("")

function fromHsv(h, s, v) {
    const f = n => { const k = (n + (((h % 360) + 360) % 360) / 60) % 6; return v - v * s * Math.max(0, Math.min(1, k, 4 - k)) }
    return [byte(f(5)), byte(f(3)), byte(f(1))]
}

function toHsv(c) {
    const [r, g, b] = c.map(x => x / 255)
    const max = Math.max(r, g, b), d = max - Math.min(r, g, b)
    let h = 0
    if (d !== 0) h = max === r ? 60 * ((((g - b) / d) % 6 + 6) % 6) : max === g ? 60 * ((b - r) / d + 2) : 60 * ((r - g) / d + 4)
    return [h, max === 0 ? 0 : d / max, max]
}

const linear = x => { x /= 255; return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4) }
const gamma = x => byte(x <= 0.0031308 ? x * 12.92 : 1.055 * Math.pow(x, 1 / 2.4) - 0.055)

function toOklch(c) {
    const [r, g, b] = c.map(linear)
    const l = Math.cbrt(0.41222147 * r + 0.53633254 * g + 0.05144599 * b)
    const m = Math.cbrt(0.2119035 * r + 0.6806995 * g + 0.10739696 * b)
    const s = Math.cbrt(0.08830246 * r + 0.28183755 * g + 0.6299787 * b)
    const a = 1.9779985 * l - 2.4285922 * m + 0.4505937 * s
    const bb = 0.025904037 * l + 0.78277177 * m - 0.80867577 * s
    const chroma = Math.hypot(a, bb)
    const hue = chroma < 0.0005 ? 0 : (Math.atan2(bb, a) * 180 / Math.PI + 360) % 360
    return [0.21045426 * l + 0.7936178 * m - 0.004072047 * s, chroma, hue]
}

function fromOklch(light, chroma, hue) {
    const a = chroma * Math.cos(hue * Math.PI / 180), b = chroma * Math.sin(hue * Math.PI / 180)
    const l = Math.pow(light + 0.39633778 * a + 0.21580376 * b, 3)
    const m = Math.pow(light - 0.105561346 * a - 0.06385417 * b, 3)
    const s = Math.pow(light - 0.08948418 * a - 1.2914855 * b, 3)
    return [gamma(4.0767417 * l - 3.3077116 * m + 0.23096993 * s),
            gamma(-1.268438 * l + 2.6097574 * m - 0.3413194 * s),
            gamma(-0.0041960863 * l - 0.7034186 * m + 1.7076147 * s)]
}

function format(c, as) {
    const [h, s, v] = toHsv(c)
    const n = x => Math.round(x)
    const a = alphaOf(c), part = (a / 255).toFixed(2)
    if (as === "rgb") return a < 255 ? `rgba(${c[0]}, ${c[1]}, ${c[2]}, ${part})` : `rgb(${c[0]}, ${c[1]}, ${c[2]})`
    if (as === "hsv") return `hsv(${n(h)}, ${n(s * 100)}%, ${n(v * 100)}%${a < 255 ? ", " + part : ""})`
    if (as === "hsl") {
        const l = v * (1 - s / 2)
        const sl = l <= 0 || l >= 1 ? 0 : (v - l) / Math.min(l, 1 - l)
        return `hsl${a < 255 ? "a" : ""}(${n(h)}, ${n(sl * 100)}%, ${n(l * 100)}%${a < 255 ? ", " + part : ""})`
    }
    if (as === "oklch") {
        const [l, ch, hue] = toOklch(c)
        return `oklch(${(l * 100).toFixed(1)}% ${ch.toFixed(3)} ${hue.toFixed(1)}${a < 255 ? " / " + part : ""})`
    }
    return hex(c)
}

// how QML writes the colour of `text`: it reads eight digits as #aarrggbb. "" when `text` is not a colour
function qml(text) {
    const c = parse(text)
    if (!c) return ""
    return c.length > 3 ? "#" + two(c[3]) + c.slice(0, 3).map(two).join("") : hex(c)
}

// any of the notations, `rrggbb` without `#`, a bare `r, g, b`; null when it is not a colour
function parse(text) {
    const t = String(text).trim().toLowerCase()
    const d = t.startsWith("#") ? t.slice(1) : t
    if (/^[0-9a-f]+$/.test(d) && [3, 6, 8].includes(d.length) && (t.startsWith("#") || d.length === 6)) {
        const step = d.length === 3 ? 1 : 2
        const rgb = [0, 1, 2].map(i => parseInt(d.substr(i * step, step), 16) * (step === 1 ? 17 : 1))
        return d.length === 8 ? withAlpha(rgb, parseInt(d.substr(6, 2), 16)) : rgb
    }
    const call = /^([a-z]*)\s*\((.*)\)$/.exec(t)
    if (!call && t.includes("(")) return null
    const name = call ? call[1] : "rgb"
    const parts = (call ? call[2] : t).split(/[,\s\/]+/).filter(p => p !== "")
    if (parts.length < 3 || parts.length > 4) return null
    const n = parts.map(p => { const x = p.replace(/%+$/, "").replace(/(deg|°)$/, ""); return x === "" ? NaN : Number(x) })
    if (!n.every(isFinite)) return null
    const pct = parts.map(p => p.endsWith("%"))
    const unit = i => Math.max(0, Math.min(1, n[i] / 100))
    const a = parts.length > 3 ? byte(pct[3] ? unit(3) : Math.max(0, Math.min(1, n[3]))) : 255
    const done = c => c && withAlpha(c, a)
    if (name === "rgb" || name === "rgba") {
        const ch = [0, 1, 2].map(i => pct[i] ? n[i] * 2.55 : n[i])
        return ch.every(x => x >= 0 && x <= 255) ? done(ch.map(Math.round)) : null
    }
    if (name === "hsv" || name === "hsb") return done(fromHsv(n[0], unit(1), unit(2)))
    if (name === "hsl" || name === "hsla") {
        const l = unit(2), v = l + unit(1) * Math.min(l, 1 - l)
        return done(fromHsv(n[0], v === 0 ? 0 : 2 * (1 - l / v), v))
    }
    if (name === "oklch") return done(fromOklch(pct[0] ? unit(0) : Math.max(0, Math.min(1, n[0])), Math.max(0, n[1]), n[2]))
    return null
}
