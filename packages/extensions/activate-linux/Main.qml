import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0

// Realistic click-through "Activate Linux" overlay over all windows.
// Runs in its own isolated unit (`kvarts-ext@activate-linux.service`) with zero permissions.
Scope {
    id: root

    readonly property string rawTitle: String(Config.pkg("title", "")).trim()
    readonly property string rawSubtitle: String(Config.pkg("subtitle", "")).trim()
    readonly property bool showSubtitle: Boolean(Config.pkg("show_subtitle", true))
    readonly property string heading: rawTitle !== "" ? rawTitle : I18n.tr("Activate Linux")
    readonly property string subtitle: !showSubtitle ? "" : (rawSubtitle !== "" ? rawSubtitle : I18n.tr("Go to Settings to activate Linux."))

    readonly property string screensMode: String(Config.pkg("screens", "all"))
    readonly property string corner: String(Config.pkg("corner", "bottom-right"))
    readonly property string colorMode: String(Config.pkg("color_mode", "classic"))
    readonly property bool contrast: Boolean(Config.pkg("contrast", true))
    readonly property real opacityLevel: Math.max(0.1, Math.min(1.0, Number(Config.pkg("opacity", 48)) / 100.0))
    readonly property real textScale: Math.max(0.7, Math.min(1.8, Number(Config.pkg("scale", 100)) / 100.0))
    readonly property int marginX: Math.max(8, Math.min(200, Number(Config.pkg("margin_x", 48))))
    readonly property int marginY: Math.max(8, Math.min(200, Number(Config.pkg("margin_y", 64))))

    // Classic mode reproduces the neutral silver-grey Windows watermark tone that stays readable on both
    // bright and dark windows when paired with a subtle dark contrast edge.
    readonly property color headColor: colorMode === "theme" ? Theme.inkBright : Qt.rgba(0.87, 0.87, 0.87, 1.0) // data: classic Windows watermark silver
    readonly property color subColor: colorMode === "theme" ? Theme.ink : Qt.rgba(0.84, 0.84, 0.84, 1.0) // data: classic Windows watermark silver
    readonly property color edgeColor: Theme.scrim(0.34)
    readonly property color dropColor: Theme.scrim(0.28)
    readonly property int headPx: Math.round(Theme.fTitle * 1.15 * textScale)
    readonly property int subPx: Math.round(Theme.fRow * 0.94 * textScale)

    Variants {
        model: Quickshell.screens
        PanelWindow {
            id: win
            required property var modelData
            screen: modelData

            readonly property bool onThisScreen: root.screensMode !== "primary" || win.screen === Quickshell.screens[0]
            readonly property bool hasText: root.heading.length > 0 || root.subtitle.length > 0
            visible: onThisScreen && hasText

            color: "transparent"
            exclusionMode: ExclusionMode.Ignore
            WlrLayershell.layer: WlrLayer.Overlay
            WlrLayershell.namespace: "kvarts-ext-activate-linux"
            WlrLayershell.keyboardFocus: WlrKeyboardFocus.None
            // empty input mask: mouse clicks pass straight through to windows underneath
            mask: Region {}

            anchors {
                top: root.corner === "top-left" || root.corner === "top-right"
                bottom: root.corner === "bottom-left" || root.corner === "bottom-right"
                left: root.corner === "top-left" || root.corner === "bottom-left"
                right: root.corner === "top-right" || root.corner === "bottom-right"
            }
            margins {
                top: root.marginY
                bottom: root.marginY
                left: root.marginX
                right: root.marginX
            }

            // 4 px slack prevents outline/shadow clipping at the layer surface edges
            implicitWidth: col.implicitWidth + 4
            implicitHeight: col.implicitHeight + 4

            // Subtle 1 px drop-shadow layer underneath (pure CPU software-renderer friendly)
            Column {
                x: 2
                y: 2
                visible: root.contrast
                spacing: Math.max(1, Math.round(2 * root.textScale))
                opacity: root.opacityLevel

                Text {
                    visible: root.heading.length > 0
                    text: root.heading
                    textFormat: Text.PlainText
                    color: root.dropColor
                    font.family: Theme.fontUi
                    font.pixelSize: root.headPx
                    font.weight: Font.Normal
                    font.letterSpacing: -0.2
                }
                Text {
                    visible: root.subtitle.length > 0
                    text: root.subtitle
                    textFormat: Text.PlainText
                    color: root.dropColor
                    font.family: Theme.fontUi
                    font.pixelSize: root.subPx
                    font.weight: Font.Normal
                }
            }

            Column {
                id: col
                x: 1
                y: 1
                spacing: Math.max(1, Math.round(2 * root.textScale))
                opacity: root.opacityLevel

                Text {
                    visible: root.heading.length > 0
                    text: root.heading
                    textFormat: Text.PlainText
                    color: root.headColor
                    style: root.contrast ? Text.Outline : Text.Normal
                    styleColor: root.edgeColor
                    font.family: Theme.fontUi
                    font.pixelSize: root.headPx
                    font.weight: Font.Normal
                    font.letterSpacing: -0.2
                }
                Text {
                    visible: root.subtitle.length > 0
                    text: root.subtitle
                    textFormat: Text.PlainText
                    color: root.subColor
                    style: root.contrast ? Text.Outline : Text.Normal
                    styleColor: root.edgeColor
                    font.family: Theme.fontUi
                    font.pixelSize: root.subPx
                    font.weight: Font.Normal
                }
            }
        }
    }
}
