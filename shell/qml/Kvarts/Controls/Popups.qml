pragma Singleton
import QtQuick

// Which menu of this process is up. A click on the panel does not end another menu's pointer grab, and a
// second menu opened then is placed relative to the first one, far from its icon: so the old one goes first.
QtObject {
    property var current: null
    function take(popup) {
        if (current && current !== popup) { current.open = false; current.visible = false }
        current = popup
    }
    // a press elsewhere on the desktop: a menu left up would keep the pointer grab and shift what the desktop reads
    function dismiss() { if (current) { current.open = false; current.visible = false; current = null } }
}
