.pragma library
// What the two menus (PopupMenu, ContextMenu) make of the keyboard.

// up | down | left | right | home | end | enter | escape, or "" for a key a menu has no use for
function name(key) {
    switch (key) {
    case Qt.Key_Up: return "up"
    case Qt.Key_Down: return "down"
    case Qt.Key_Left: return "left"
    case Qt.Key_Right: return "right"
    case Qt.Key_Home: return "home"
    case Qt.Key_End: return "end"
    case Qt.Key_Return:
    case Qt.Key_Enter: return "enter"
    case Qt.Key_Escape: return "escape"
    }
    return ""
}

// the next of `count` rows that `usable(i)` takes, from `from` (-1: none yet) going by `delta`, round the ends; -1: none
function step(count, from, delta, usable) {
    let i = from
    for (let n = 0; n < count; n++) {
        i = i < 0 && delta < 0 ? count - 1 : (i + delta + count) % count
        if (usable(i)) return i
    }
    return -1
}
