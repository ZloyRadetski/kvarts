import Quickshell
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The colour picker's window: one per request. A real window, so KWin moves it with the user's own bindings; the
// kvarts-wm script finds it by its title (no frame, above the others, on the screen with the pointer).
FloatingWindow {
    id: win
    property var host
    property var request
    property string builtin                     // where Kvarts' own packages are
    property string current: request.value
    property bool done: false
    property string typed: ""                    // what was typed in a field and is not yet a colour
    // Enter is OK; over a text that is not a colour it only lets the field go back to the colour it was
    function enterKey() {
        const t = typed
        typed = ""
        if (t === "" || model.enter(t)) finish("accept")
    }

    title: "kvarts-colorpicker"
    color: "transparent"
    readonly property string size: Config.get("picker.size", "medium")
    // the look may ask for a width of its own (`preferredWidth`)
    readonly property real usual: size === "small" ? 260 : size === "large" ? 400 : 320
    readonly property real asked: look.obj && look.obj.preferredWidth > 0 ? Math.max(200, Math.min(640, look.obj.preferredWidth)) : 0
    implicitWidth: asked || usual
    implicitHeight: body.implicitHeight + 28
    minimumSize: Qt.size(implicitWidth, implicitHeight)
    maximumSize: Qt.size(implicitWidth, implicitHeight)

    function live(color) { current = color; frame.start() }
    function finish(state) {
        if (done) return
        done = true
        frame.stop()
        if (state === "accept" && current !== request.value && current !== "" && Config.get("picker.recent", true)) host.remember(current)
        host.answer(request.id, state === "accept" ? current : request.value, state)
    }
    onClosed: finish("cancel")
    // a drag says its colour at most once a frame
    FrameAnimation { id: frame; onTriggered: { stop(); win.host.answer(win.request.id, win.current, "live") } }

    ColorModel {
        id: model
        original: win.request.value
        alpha: win.request.alpha
        palette: win.request.palette
        size: win.size
        format: Config.get("picker.format", "hex")
        formats: ["hex", "rgb", "hsl", "hsv", "oklch"].filter(f => Config.get("picker.show_" + f, true))
        eyedropper: Config.get("picker.eyedropper", true)
        themeColors: Config.get("picker.theme_colors", true)
        userPalette: String(Config.get("picker.palette", "")).split(/[\s,;]+/).filter(c => /^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(c))
        recent: Config.get("picker.recent", true) ? win.host.recent().slice(0, Config.get("picker.recent_count", 10)) : []
        onChanged: c => { win.typed = ""; win.live(c) }
    }
    // The look is a package (slot `color-picker`). One that does not load, is not an Item or has no height gives
    // way to the built-in one; the header, OK and Cancel are the window's, so there is always a way out.
    PackageHost {
        id: look
        slot: "color-picker"
        fallback: win.builtin + "color-pickers/kvarts/Main.qml"
        url: Config.get("pkg.color-picker", "") || fallback
        into: holder
        props: ({ width: win.usual - 2 * Theme.s3, picker: model })
        check: o => !(o instanceof Item) ? "its root is not an Item" : o.implicitHeight > 0 ? "" : "its root has no implicitHeight"
    }
    Binding { target: look.obj; when: look.obj !== null; property: "width"; value: holder.width }

    Surface {
        material: "window"
        anchors.fill: parent
        focus: true
        Keys.onEscapePressed: win.finish("cancel")
        Keys.onReturnPressed: win.enterKey()
        Keys.onEnterPressed: win.enterKey()
        // the fields are the package's: what is typed in the one that has the keys
        Connections {
            target: holder.Window.activeFocusItem
            ignoreUnknownSignals: true
            function onTextEdited() { win.typed = target.text }
        }

        Column {
            id: body
            x: Theme.s3; y: Theme.s2 + Theme.s1; width: parent.width - 2 * Theme.s3
            spacing: 10
            Item {
                width: parent.width; height: close.height
                MouseArea { anchors.fill: parent; onPressed: win.startSystemMove() }
                Text { width: parent.width - close.width - 8; anchors.verticalCenter: parent.verticalCenter; elide: Text.ElideRight
                       text: win.request.title || I18n.tr("Colour")
                       color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold }
                TextButton { id: close; anchors.right: parent.right; text: "×"; onClicked: win.finish("cancel") }
            }
            Item {
                id: holder
                width: parent.width
                implicitHeight: look.obj ? look.obj.implicitHeight : 0
                height: implicitHeight
            }
            Item {
                width: parent.width; height: ok.height
                // before (click to go back) and now
                Row {
                    id: pair
                    anchors.verticalCenter: parent.verticalCenter
                    Repeater {
                        model: [win.request.value, win.current]
                        delegate: Item {
                            required property string modelData
                            required property int index
                            width: 36; height: 24
                            Checker { anchors.fill: parent; visible: win.request.alpha }
                            Rectangle { anchors.fill: parent; color: ColorPick.qml(parent.modelData) || "transparent" }
                            MouseArea {
                                anchors.fill: parent; enabled: parent.index === 0; cursorShape: Qt.PointingHandCursor
                                onClicked: model.revert()
                            }
                        }
                    }
                }
                Cut { anchors.fill: pair; hole: true; size: Theme.rTag; fill: Theme.paper; line: Theme.plate }
                Row {
                    anchors.right: parent.right; spacing: 6
                    TextButton { text: I18n.tr("Cancel"); onClicked: win.finish("cancel") }
                    TextButton { id: ok; text: I18n.tr("OK"); on: true; onClicked: win.finish("accept") }
                }
            }
        }
    }
}
