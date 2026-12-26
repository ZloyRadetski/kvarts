.pragma library
// The grid widgets stand on, where a stored place ({ ax, ay, cx, cy, cw, ch, out }) is on it, and the shape of the
// widget editor: the desktop made smaller beside its panel, and the layers of the desktop drawn apart (X-ray).
//
// A place keeps inside the free area, whatever the resolution and the panel become. One with `out` was put over the edge
// or under the panel by hand: it only keeps KEEP cells on the screen, enough to take it again.
const KEEP = 2

// the free area is the screen without the panel; the grid is centred in it
function geometry(width, height, panelPos, panelZone, cell) {
    const left = panelPos === "left" ? panelZone : 0, top = panelPos === "top" ? panelZone : 0
    const right = width - (panelPos === "right" ? panelZone : 0), bottom = height - (panelPos === "bottom" ? panelZone : 0)
    const midX = Math.round((left + right) / 2), midY = Math.round((top + bottom) / 2)
    return {
        cell: cell, width: width, height: height, midX: midX, midY: midY,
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
function inside(g, x, y, w, h) { return x >= g.left && y >= g.top && x + w <= g.right && y + h <= g.bottom }
function place(g, e) {
    const w = e.cw * g.cell, h = e.ch * g.cell, r = reach(g, w, h, e.out)
    const x = e.ax === "left" ? g.left + e.cx * g.cell : e.ax === "right" ? g.right - e.cx * g.cell - w : g.midX + e.cx * g.cell
    const y = e.ay === "top" ? g.top + e.cy * g.cell : e.ay === "bottom" ? g.bottom - e.cy * g.cell - h : g.midY + e.cy * g.cell
    return { x: clamp(x, r[0], r[2]), y: clamp(y, r[1], r[3]), w: w, h: h }
}
function rect(g, e) { const p = place(g, e); return Qt.rect(p.x, p.y, p.w, p.h) }
// a place on the grid ({ x, y, w, h }) the way it is stored
function anchored(g, x, y, w, h) {
    const near = 4 * g.cell
    const dx = x + w / 2 - g.midX, dy = y + h / 2 - g.midY
    const ax = Math.abs(dx) <= near ? "center" : dx < 0 ? "left" : "right"
    const ay = Math.abs(dy) <= near ? "center" : dy < 0 ? "top" : "bottom"
    return {
        ax: ax, ay: ay,
        cx: Math.round((ax === "left" ? x - g.left : ax === "right" ? g.right - x - w : x - g.midX) / g.cell),
        cy: Math.round((ay === "top" ? y - g.top : ay === "bottom" ? g.bottom - y - h : y - g.midY) / g.cell),
        cw: Math.round(w / g.cell), ch: Math.round(h / g.cell), out: !inside(g, x, y, w, h)
    }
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
