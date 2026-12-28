import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The frame of a picker window with a list to search in (font, application, icon): header, search, the list,
// OK and Cancel. A window adds its list as `content` (fill the parent), what goes under it as `footer`.
FloatingWindow {
    id: win
    property var host
    property var request
    property string heading: ""        // the header when the request brings none
    property string current: request.value
    property bool done: false
    readonly property string query: search.text.trim().toLowerCase()
    property alias content: body.data
    property alias footer: foot.data
    property alias extra: more.data    // buttons beside OK and Cancel
    signal moved(int by)               // Up and Down
    signal aside(int by)               // Left and Right, when the search field has no use for them
    property var found: []             // the values the list shows now, in its order
    property bool failed: false        // the list could not be had

    color: "transparent"
    implicitWidth: 340
    implicitHeight: 460
    minimumSize: Qt.size(implicitWidth, implicitHeight)
    maximumSize: Qt.size(implicitWidth, implicitHeight)

    // try a value at the asker
    function take(value) {
        if (value === current) return
        current = value
        host.answer(request.id, current, "live")
    }
    // the neighbour of the chosen one among `values`, shown in `view`
    function step(values, view, by) {
        if (values.length === 0) return
        const i = Math.max(0, Math.min(values.length - 1, values.indexOf(current) + by))
        take(values[i])
        view.positionViewAtIndex(i, ListView.Contain)
    }
    function finish(state) {
        if (done) return
        done = true
        host.answer(request.id, state === "accept" ? current : request.value, state)
    }
    onClosed: finish("cancel")

    Surface {
        material: "window"
        anchors.fill: parent
        Keys.onEscapePressed: win.finish("cancel")
        Keys.onUpPressed: win.moved(-1)
        Keys.onDownPressed: win.moved(1)
        Keys.onLeftPressed: win.aside(-1)
        Keys.onRightPressed: win.aside(1)

        Item {
            id: head
            x: Theme.s3; y: Theme.s2 + Theme.s1; width: parent.width - 2 * Theme.s3; height: Theme.ctlH
            MouseArea { anchors.fill: parent; onPressed: win.startSystemMove() }
            Text { width: parent.width - close.width - 8; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight
                   text: win.request.title || win.heading
                   color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
            TextButton { id: close; anchors.right: parent.right; text: "×"; onClicked: win.finish("cancel") }
        }
        Field {
            id: search
            anchors { top: head.bottom; topMargin: 8; left: head.left; right: head.right }
            placeholder: I18n.tr("Search")
            // after a search Enter takes what was found, not what the list no longer shows
            onAccepted: {
                if (win.query !== "" && win.found.indexOf(win.current) < 0) {
                    if (win.found.length === 0) return
                    win.take(win.found[0])
                }
                win.finish("accept")
            }
            Component.onCompleted: focusNow()
        }
        Item {
            id: body
            anchors { top: search.bottom; topMargin: 8; bottom: foot.top; bottomMargin: 8; left: head.left; right: head.right }
        }
        Text {
            anchors.centerIn: body
            width: body.width; wrapMode: Text.Wrap; horizontalAlignment: Text.AlignHCenter
            visible: win.found.length === 0 && (win.failed || win.query !== "")
            text: win.failed ? I18n.tr("Could not load the list") : I18n.tr("Nothing found")
            color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
        }
        Item {
            id: foot
            anchors { bottom: buttons.top; bottomMargin: 8; left: head.left; right: head.right }
            height: childrenRect.height
        }
        Row {
            id: buttons
            anchors { bottom: parent.bottom; bottomMargin: Theme.s3; right: head.right }
            spacing: 6
            Row { id: more; spacing: 6 }
            TextButton { text: I18n.tr("Cancel"); onClicked: win.finish("cancel") }
            TextButton { text: I18n.tr("OK"); on: true; onClicked: win.finish("accept") }
        }
    }
}
