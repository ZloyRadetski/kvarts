.pragma library

// Where the highlight is now and where it was a moment ago, for every `Glide` and `Corners` of the program. A slot is
// one kind of highlight: "pointer" or "keys".
var here = {}, last = {}, drops = {}

function top(item) { while (item.parent) item = item.parent; return item }

function place(item) {
    const t = top(item)
    return { top: t, rect: item.mapToItem(t, 0, 0, item.width, item.height) }
}

function gap(a, b) {
    return Math.max(0, b.x - a.x - a.width, a.x - b.x - b.width, b.y - a.y - a.height, a.y - b.y - b.height)
}

// The highlight comes to `item`. Returns the place to run from, or null if it just appears.
// `reach`: the widest gap it crosses.
function arrive(slot, item, reach) {
    const was = here[slot]
    here[slot] = item
    let from = was && was !== item && was.visible ? place(was)
             : last[slot] && Date.now() - last[slot].time < 120 ? last[slot] : null
    if (!from) return null
    const to = place(item)
    if (from.top !== to.top) return null
    const d = drops[slot]
    // still on the way: it goes on from where it is
    const rect = d && d.parent === to.top ? d.now : from.rect
    if (gap(from.rect, to.rect) > reach) return null
    return { top: to.top, rect: rect }
}

function leave(slot, item) {
    if (here[slot] !== item) return
    here[slot] = null
    last[slot] = place(item)
    last[slot].time = Date.now()
}

function gone(slot, item) { if (here[slot] === item) here[slot] = null }

// one drop per slot: the new one replaces the old
function fly(slot, drop) {
    if (drops[slot]) drops[slot].destroy()
    drops[slot] = drop
}

function landed(slot, drop) { if (drops[slot] === drop) drops[slot] = null }
