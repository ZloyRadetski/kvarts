.pragma library
// The grid widgets stand on, where a stored place ({ ax, ay, cx, cy, cw, ch, out }) is on it, and the shape of the
// widget editor: the desktop made smaller beside its panel, and the layers of the desktop drawn apart (X-ray).
//
// A place keeps inside the free area, whatever the resolution and the panel become. One with `out` was put over the edge
// or under the panel by hand: it only keeps KEEP cells on the screen, enough to take it again.
// The grid seldom reaches the edges of the free area exactly, and edges stick: cells are not always whole, and with
// `sx` or `sy` the place is counted from the side of the free area named by `ax`, `ay`, not from the side of the grid.
const KEEP = 2
const PULL = 16         // an edge of a moved widget sticks to a line this near, in pixels
const GRIP = 8          // a pulled edge, only this near: under half a cell, so that it can be pulled on past the line

// the free area is the screen without the panel; the grid is centred in it
function geometry(width, height, panelPos, panelZone, cell) {
    const left = panelPos === "left" ? panelZone : 0, top = panelPos === "top" ? panelZone : 0
    const right = width - (panelPos === "right" ? panelZone : 0), bottom = height - (panelPos === "bottom" ? panelZone : 0)
    const midX = Math.round((left + right) / 2), midY = Math.round((top + bottom) / 2)
    return {
        cell: cell, width: width, height: height, midX: midX, midY: midY,
        areaLeft: left, areaTop: top, areaRight: right, areaBottom: bottom,
        left: midX - Math.floor((midX - left) / cell) * cell, right: midX + Math.floor((right - midX) / cell) * cell,
        top: midY - Math.floor((midY - top) / cell) * cell, bottom: midY + Math.floor((bottom - midY) / cell) * cell
    }
}
function clamp(v, lo, hi) { return Math.max(lo, Math.min(Math.max(lo, hi), v)) }
// how far the top left corner of a w × h thing may go: [left, top, right, bottom], whole cells from the middle
function reach(g, w, h, out) {
    if (!out) return [g.left, g.top, g.right - w, g.bottom - h]
    const kx = Math.min(w, KEEP * g.cell), ky = Math.min(h, KEEP * g.cell)
    const up = (v, mid) => mid + Math.ceil((v - mid) / g.cell) * g.cell, down = (v, mid) => mid + Math.floor((v - mid) / g.cell) * g.cell
    return [up(kx - w, g.midX), up(ky - h, g.midY), down(g.width - kx, g.midX), down(g.height - ky, g.midY)]
}
function inside(g, x, y, w, h) { return x >= g.areaLeft && y >= g.areaTop && x + w <= g.areaRight && y + h <= g.areaBottom }
// An entry the standard look ships says which screen width its cells were placed on ("of"): another width scales it.
function fitted(e, width) {
    if (!e.of) return e
    const k = width / e.of, s = v => Math.round((Number(v) || 0) * k)
    return Object.assign({}, e, { of: 0, cx: s(e.cx), cy: s(e.cy), cw: s(e.cw), ch: s(e.ch) })
}
function place(g, e) {
    e = fitted(e, g.width)
    const w = Math.round(e.cw * g.cell), h = Math.round(e.ch * g.cell)
    const r = e.out ? reach(g, w, h, true) : [g.areaLeft, g.areaTop, g.areaRight - w, g.areaBottom - h]
    const left = e.sx ? g.areaLeft : g.left, right = e.sx ? g.areaRight : g.right
    const top = e.sy ? g.areaTop : g.top, bottom = e.sy ? g.areaBottom : g.bottom
    const x = e.ax === "left" ? left + e.cx * g.cell : e.ax === "right" ? right - e.cx * g.cell - w : g.midX + e.cx * g.cell
    const y = e.ay === "top" ? top + e.cy * g.cell : e.ay === "bottom" ? bottom - e.cy * g.cell - h : g.midY + e.cy * g.cell
    return { x: clamp(Math.round(x), r[0], r[2]), y: clamp(Math.round(y), r[1], r[3]), w: w, h: h }
}
function rect(g, e) { const p = place(g, e); return Qt.rect(p.x, p.y, p.w, p.h) }
// the rectangle `r` with its `edges` (Qt.LeftEdge …) pulled by (dx, dy): the other sides stay where they are
function pulled(r, edges, dx, dy, minW, minH, maxW, maxH) {
    const w = edges & Qt.LeftEdge ? clamp(r.width - dx, minW, maxW) : edges & Qt.RightEdge ? clamp(r.width + dx, minW, maxW) : r.width
    const h = edges & Qt.TopEdge ? clamp(r.height - dy, minH, maxH) : edges & Qt.BottomEdge ? clamp(r.height + dy, minH, maxH) : r.height
    return Qt.rect(edges & Qt.LeftEdge ? r.x + r.width - w : r.x, edges & Qt.TopEdge ? r.y + r.height - h : r.y, w, h)
}
// ---- sticking: where a widget in the hand would land
// the nearest of `lines` to v, if it is within `pull`; null otherwise
function stuck(v, lines, pull) {
    let best = null
    for (const l of lines) if (Math.abs(l - v) <= pull && (best === null || Math.abs(l - v) < Math.abs(best - v))) best = l
    return best
}
// The place for the rectangle `r` being moved (`edges` 0) or resized by its `edges`, among the `others` (rectangles).
// An edge near a side of the free area or near an edge of another widget sticks to it; otherwise it goes to the grid.
// Widgets stick together only where they are side by side; lines of their edges are followed from any distance
function landing(g, r, edges, others, minW, minH) {
    const flat = { lo: r.x, size: r.width, from: g.areaLeft, to: g.areaRight, mid: g.midX,
                   low: edges & Qt.LeftEdge, high: edges & Qt.RightEdge, min: minW || 1,
                   spans: others.map(o => ({ a: o.x, b: o.x + o.width, beside: o.y < r.y + r.height + PULL && r.y < o.y + o.height + PULL })) }
    const tall = { lo: r.y, size: r.height, from: g.areaTop, to: g.areaBottom, mid: g.midY,
                   low: edges & Qt.TopEdge, high: edges & Qt.BottomEdge, min: minH || 1,
                   spans: others.map(o => ({ a: o.y, b: o.y + o.height, beside: o.x < r.x + r.width + PULL && r.x < o.x + o.width + PULL })) }
    const along = a => {
        if (!edges) {
            const lines = [a.from, a.to - a.size]
            for (const s of a.spans) {
                lines.push(s.a, s.b - a.size)
                if (s.beside) lines.push(s.b, s.a - a.size)
            }
            const at = stuck(a.lo, lines, PULL)
            return [at !== null ? at : a.mid + Math.round((a.lo - a.mid) / g.cell) * g.cell, a.size]
        }
        if (!a.low && !a.high) return [a.lo, a.size]
        // only the pulled side moves: the opposite one stays where it is
        const fixed = a.low ? a.lo + a.size : a.lo, lines = [a.low ? a.from : a.to]
        for (const s of a.spans) lines.push(s.a, s.b)
        const side = stuck(a.low ? a.lo : a.lo + a.size, lines, GRIP)
        let size = side === null ? 0 : Math.abs(fixed - side)
        if (size < a.min) size = Math.round(a.size / g.cell) * g.cell
        return [a.low ? fixed - size : a.lo, size]
    }
    const x = along(flat), y = along(tall)
    return Qt.rect(x[0], y[0], x[1], y[1])
}
// a place on the screen ({ x, y, w, h }) the way it is stored
function anchored(g, x, y, w, h) {
    const near = 4 * g.cell, tidy = v => Math.round(v / g.cell * 10000) / 10000
    const whole = v => Math.abs(v - Math.round(v / g.cell) * g.cell) < 0.5
    // one axis: which side the place is counted from, how far, and whether from the free area rather than the grid
    const axis = (at, size, mid, lo, hi, from, to, low, high) => {
        const d = at + size / 2 - mid
        let a = Math.abs(d) <= near ? "center" : d < 0 ? low : high
        if (Math.abs(at - from) < 0.5) a = low
        else if (Math.abs(at + size - to) < 0.5) a = high
        if (a === "center") return [a, tidy(at - mid), false]
        const off = a === low ? at - from : to - at - size, inGrid = a === low ? at - lo : hi - at - size
        const side = Math.abs(off) < 0.5 || whole(off) && !whole(inGrid)
        return [a, tidy(side ? off : inGrid), side]
    }
    const i = axis(x, w, g.midX, g.left, g.right, g.areaLeft, g.areaRight, "left", "right")
    const j = axis(y, h, g.midY, g.top, g.bottom, g.areaTop, g.areaBottom, "top", "bottom")
    return { ax: i[0], ay: j[0], cx: i[1], cy: j[1], cw: tidy(w), ch: tidy(h), sx: i[2], sy: j[2], out: !inside(g, x, y, w, h) }
}

// the largest picture of a width × height screen in a box, in its middle
function fit(width, height, x, y, w, h) {
    const k = Math.max(0.05, Math.min(w / Math.max(1, width), h / Math.max(1, height)))
    return { x: Math.round(x + (w - width * k) / 2), y: Math.round(y + (h - height * k) / 2), k: k }
}

// ---- X-ray: the layers of a w × h desktop as sheets of one solid stack, seen in perspective and turned about its middle.
// Sheet i is 0 (the wallpaper) … 3 (in front); t goes from 0 (they lie on each other, untouched) to 1 (apart).
// sx and sy, -1 … 1, turn the stack a little further to the side and up or down
function sheet(i, t, w, h, sx, sy) {
    const size = 1 - 0.45 * t, yaw = (0.5 + 0.14 * sx) * t, pitch = -0.1 * sy * t
    const z = (i - 1.5) * 0.25 * w * t, eye = 3 * Math.max(1, w)      // how near to the viewer the sheet is; how far the viewer
    const c = Math.cos(yaw), s = Math.sin(yaw), cp = Math.cos(pitch), sp = Math.sin(pitch)
    // a point (u, v) from the middle of the sheet comes to (x · (u, v, 1), y · (u, v, 1)) / d · (u, v, 1) from (tx, ty)
    return { cx: w / 2, cy: h / 2, tx: w / 2 + 0.01 * w * t, ty: h / 2,
             x: [size * c, 0, z * s],
             y: [size * sp * s, size * cp, -sp * c * z],
             d: [size * cp * s / eye, -size * sp / eye, 1 - cp * c * z / eye] }
}
function onSheet(q, x, y) {
    const of = r => r[0] * (x - q.cx) + r[1] * (y - q.cy) + r[2], d = of(q.d)
    return { x: q.tx + of(q.x) / d, y: q.ty + of(q.y) / d }
}
// the same as the rows of a matrix for an item whose own corner stands at (x0, y0) of the sheet
function sheetRows(q, x0, y0) {
    const own = r => [r[0], r[1], r[0] * (x0 - q.cx) + r[1] * (y0 - q.cy) + r[2]], d = own(q.d)
    const row = (r, to) => { const o = own(r); return [o[0] + to * d[0], o[1] + to * d[1], 0, o[2] + to * d[2]] }
    return [...row(q.x, q.tx - x0), ...row(q.y, q.ty - y0), 0, 0, 1, 0, d[0], d[1], 0, d[2]]
}
