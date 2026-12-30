import QtQuick
import QtQuick.Effects

// The shadow under a desktop widget, so that it reads over any picture. Under dark letters written straight on the
// wallpaper it is light.
//     layer.effect: WidgetShadow { widget: widgetSettings }
MultiEffect {
    property WidgetSettings widget        // whose shadow it is
    shadowEnabled: true
    shadowColor: widget && widget.ink !== null && Qt.colorEqual(widget.ink, widget.colors.darkInk) ? widget.colors.lightInk : "#000000"   // data: a shadow under the letters
    shadowOpacity: 0.55; shadowBlur: 0.7; shadowVerticalOffset: 2
}
