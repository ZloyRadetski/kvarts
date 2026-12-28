import Quickshell
import QtQuick
import Kvarts.Controls 1.0

// The fade at the edges of a list (ScrollFade): where it is, how deep, and that it takes nothing while nothing is hidden
ShellRoot {
    FloatingWindow {
        visible: true; implicitWidth: 200; implicitHeight: 200
        Flickable {
            id: list
            width: 200; height: 100; contentWidth: 200; contentHeight: 100
            Rectangle { width: 200; height: list.contentHeight }
        }
        ScrollFade { id: fade; of: list; size: 20 }
    }
    function check(n, ok) { console.log(ok ? "ok" : "FAIL", n) }
    Timer {
        running: true; interval: 200
        onTriggered: {
            check("all of it fits: no fade and no layer", fade.above === 0 && fade.below === 0 && !fade.on && !list.layer.enabled)
            list.contentHeight = 300
            check("more below", fade.above === 0 && fade.below === 20)
            list.contentY = 5
            check("as deep at the top as what is hidden there", fade.above === 5 && fade.below === 20)
            list.contentY = 200
            check("at the end only the top melts", fade.above === 20 && fade.below === 0)
            check("the layer is there only where the renderer can fade", list.layer.enabled === fade.able)
            const margin = fade.able ? 20 : 0
            list.contentY = 0
            check("what has the keyboard is scrolled clear of the fade", fade.reveal(150, 30) === 80 + margin)
            check("never past the end", fade.reveal(290, 10) === 200)
            fade.size = 0
            check("size 0: cut as before", !fade.on && !list.layer.enabled && fade.reveal(150, 30) === 80)
            Qt.quit()
        }
    }
}
