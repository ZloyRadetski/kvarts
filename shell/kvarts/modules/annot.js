.pragma library

// Geometry of what is drawn on a screenshot (ShotEditorWindow.qml): where its handles are, whether the pointer is on
// it, and its copy after a move or a resize. An item is never changed in place: undo keeps the old ones.
//   { tool: "line"|"arrow"|"rect"|"blur", x1, y1, x2, y2 }   { tool: "pen"|"highlight", pts: [{x, y}] }
//   { tool: "text", x, y, w, h, size, text }

function isBox(it) { return it.tool === "rect" || it.tool === "blur" }
function isStroke(it) { return it.tool === "pen" || it.tool === "highlight" }

function bounds(it) {
    if (it.tool === "text") return { x: it.x, y: it.y, w: it.w, h: it.h }
    let x1, y1, x2, y2
    if (isStroke(it)) {
        x1 = y1 = Infinity; x2 = y2 = -Infinity
        for (const p of it.pts) { x1 = Math.min(x1, p.x); y1 = Math.min(y1, p.y); x2 = Math.max(x2, p.x); y2 = Math.max(y2, p.y) }
    } else {
        x1 = Math.min(it.x1, it.x2); y1 = Math.min(it.y1, it.y2); x2 = Math.max(it.x1, it.x2); y2 = Math.max(it.y1, it.y2)
    }
    return { x: x1, y: y1, w: x2 - x1, h: y2 - y1 }
}

// `side`: which way it pulls ("nw", "e", …), "end" for the end of a line. Boxes also have `kx`/`ky`: the fields it moves
function handles(it) {
    if (it.tool === "line" || it.tool === "arrow") return [{ x: it.x1, y: it.y1, side: "end", n: 1 }, { x: it.x2, y: it.y2, side: "end", n: 2 }]
    const b = bounds(it), l = b.x, t = b.y, r = b.x + b.w, d = b.y + b.h
    if (it.tool === "text") return [{ x: r, y: d, side: "se" }]
    const corners = [{ x: l, y: t, side: "nw" }, { x: r, y: t, side: "ne" }, { x: r, y: d, side: "se" }, { x: l, y: d, side: "sw" }]
    if (isStroke(it)) return corners
    // too small a box has only corners, or there would be no edge left to take it by
    const mid = []
    if (b.w > 48) mid.push({ x: l + b.w / 2, y: t, side: "n" }, { x: l + b.w / 2, y: d, side: "s" })
    if (b.h > 48) mid.push({ x: l, y: t + b.h / 2, side: "w" }, { x: r, y: t + b.h / 2, side: "e" })
    const left = it.x1 <= it.x2 ? "x1" : "x2", right = left === "x1" ? "x2" : "x1"
    const top = it.y1 <= it.y2 ? "y1" : "y2", bottom = top === "y1" ? "y2" : "y1"
    return corners.concat(mid).map(h => Object.assign(h, {
        kx: h.side.indexOf("w") >= 0 ? left : h.side.indexOf("e") >= 0 ? right : "",
        ky: h.side.indexOf("n") >= 0 ? top : h.side.indexOf("s") >= 0 ? bottom : "" }))
}

function handleAt(it, x, y) {
    let best = null, near = 10
    for (const h of handles(it)) {
        const d = Math.hypot(h.x - x, h.y - y)
        if (d <= near) { near = d; best = h }
    }
    return best
}

function segDist(x, y, ax, ay, bx, by) {
    const dx = bx - ax, dy = by - ay, l2 = dx * dx + dy * dy
    const t = l2 ? Math.max(0, Math.min(1, ((x - ax) * dx + (y - ay) * dy) / l2)) : 0
    return Math.hypot(x - ax - t * dx, y - ay - t * dy)
}

// `inside`: a box is also taken by its middle, not only by its edge
function hit(it, x, y, inside) {
    if (isStroke(it)) {
        const r = (it.tool === "highlight" ? it.width * 2 : it.width / 2) + 5
        for (let i = 1; i < it.pts.length; i++)
            if (segDist(x, y, it.pts[i - 1].x, it.pts[i - 1].y, it.pts[i].x, it.pts[i].y) <= r) return true
        return false
    }
    if (it.tool === "line") return segDist(x, y, it.x1, it.y1, it.x2, it.y2) <= it.width / 2 + 5
    if (it.tool === "arrow") return segDist(x, y, it.x1, it.y1, it.x2, it.y2) <= it.width / 2 + 5
        || Math.hypot(x - it.x2, y - it.y2) <= Math.max(14, it.width * 4.2) * 0.6
    const b = bounds(it), pad = it.tool === "rect" ? it.width / 2 + 5 : 5
    if (x < b.x - pad || x > b.x + b.w + pad || y < b.y - pad || y > b.y + b.h + pad) return false
    if (it.tool === "text" || inside) return true
    return x < b.x + pad || x > b.x + b.w - pad || y < b.y + pad || y > b.y + b.h - pad
}

function moved(it, dx, dy) {
    if (it.tool === "text") return Object.assign({}, it, { x: it.x + dx, y: it.y + dy })
    if (isStroke(it)) return Object.assign({}, it, { pts: it.pts.map(p => ({ x: p.x + dx, y: p.y + dy })) })
    return Object.assign({}, it, { x1: it.x1 + dx, y1: it.y1 + dy, x2: it.x2 + dx, y2: it.y2 + dy })
}

// `h`: a handle of `it`, pulled by dx, dy. A text only gets its new `size` here: its box is measured by the caller
function resized(it, h, dx, dy) {
    const o = Object.assign({}, it)
    if (it.tool === "text") {
        const k = Math.max((it.w + dx) / Math.max(1, it.w), (it.h + dy) / Math.max(1, it.h))
        o.size = Math.max(8, Math.min(240, Math.round(it.size * k)))
    } else if (h.n) {
        o["x" + h.n] += dx; o["y" + h.n] += dy
    } else if (isStroke(it)) {
        const b = bounds(it), west = h.side.indexOf("w") >= 0, north = h.side.indexOf("n") >= 0
        const ax = west ? b.x + b.w : b.x, ay = north ? b.y + b.h : b.y
        // a flat stroke has nothing to stretch that way
        const kx = b.w < 2 ? 1 : (b.w + (west ? -dx : dx)) / b.w, ky = b.h < 2 ? 1 : (b.h + (north ? -dy : dy)) / b.h
        o.pts = it.pts.map(p => ({ x: ax + (p.x - ax) * kx, y: ay + (p.y - ay) * ky }))
    } else {
        if (h.kx) o[h.kx] += dx
        if (h.ky) o[h.ky] += dy
    }
    return o
}

// which way a box handle pulls after the box was turned inside out by it
function sideNow(it, h) {
    if (!h.kx && !h.ky) return h.side
    const same = handles(it).find(n => (n.kx || "") === h.kx && (n.ky || "") === h.ky)
    return same ? same.side : h.side
}
