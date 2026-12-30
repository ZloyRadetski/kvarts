import QtQuick
import Kvarts 1.0
import "widgetGrid.js" as WidgetGrid

// Pictures of the widgets of saved desktops. Each desktop is built beside the window as it would stand on the screen,
// with widgets told to show made-up content (they find `preview` on their parent), photographed and thrown away: nothing
// of it keeps running. The picture is see-through, the wallpaper goes under it. One desktop at a time.
//     DesktopSnapshot { id: shots; grid: WidgetGrid.geometry(…); pixels: 600; desktops: presets.list }
//     Image { source: shots.of(preset.id) }         // "" until it is taken
// It has to stand in a window that is shown.
Item {
    id: root
    property var desktops: []          // presets: [{ id, values }]
    property var grid                  // the grid of the screen they are shown for
    property var screen                // whose settings of the desktop apply
    property int pixels: 600           // the width of a picture
    property bool active: true         // nothing is built while this is false
    // the pictures taken so far; hand in the same object again and they are not taken anew. A grab result's url
    // lives only as long as the result does, so the results are kept beside the urls
    property var kept: ({ urls: {}, taken: {}, held: {} })
    property var urls: ({})            // id -> url
    function of(id) { return urls[id] || "" }

    width: 0; height: 0

    readonly property size area: grid ? Qt.size(grid.width, grid.height) : Qt.size(0, 0)
    readonly property string inkMode: Config.get("desktop.widget_ink", "auto", screen)
    readonly property bool shadow: Config.get("desktop.widget_shadow", true, screen)
    // a picture is taken again when any of this changes
    function mark(d) {
        return JSON.stringify([d.values["desktop.widgets"], d.values["widget.options"], d.values["wallpaper.path"], area.width, area.height, pixels, inkMode, shadow,
                               tones.themeColors, Theme.fontUi, Theme.fontMono, I18n.lang])
    }
    property var job: null             // { id, mark, places, options, picture }

    function next() {
        if (job || !active || !grid || area.width <= 0 || pixels <= 0) return
        const d = desktops.find(d => kept.taken[d.id] !== mark(d))
        if (!d) return
        let places = [], options = {}
        try { places = JSON.parse(d.values["desktop.widgets"] || "[]") } catch (e) {}
        try { options = JSON.parse(d.values["widget.options"] || "{}") || {} } catch (e) {}
        const kinds = Config.get("widgets", {})
        places = places.filter(p => p && kinds[p.kind])
        // the ones behind the subject of the picture come first, as they are drawn
        places = places.filter(p => p.behind).concat(places.filter(p => !p.behind))
        waited = 0
        job = { id: d.id, mark: mark(d), places: places, options: options, kinds: kinds, picture: String(d.values["wallpaper.path"] || "") }
        settle.restart()
    }
    function done(id, was, result) {
        if (result) {
            kept.held[id] = result
            kept.urls = Object.assign({}, kept.urls, { [id]: String(result.url) })
            urls = kept.urls
        }
        kept.taken[id] = was
        job = null
        Qt.callLater(next)
    }

    onDesktopsChanged: Qt.callLater(next)
    onActiveChanged: Qt.callLater(next)
    onPixelsChanged: Qt.callLater(next)
    onGridChanged: Qt.callLater(next)
    Component.onCompleted: { urls = kept.urls; Qt.callLater(next) }
    Connections { target: tones; function onThemeColorsChanged() { Qt.callLater(root.next) } }

    // the widgets come in with short animations, and the wallpaper's colours take a moment
    property int waited: 0
    Timer {
        id: settle
        interval: 800
        onTriggered: {
            if (tones.paletteWant && !tones.answered && ++root.waited < 20) { interval = 100; restart(); return }
            interval = 800
            const id = root.job.id, was = root.job.mark
            const size = Qt.size(root.pixels, Math.round(root.pixels * root.area.height / Math.max(1, root.area.width)))
            if (!stage.grabToImage(result => root.done(id, was, result), size)) root.done(id, was, null)
        }
    }

    WidgetColors {
        id: tones
        picture: root.job ? root.job.picture : ""
        wanted: root.job !== null
        area: root.area
        inkMode: root.inkMode
        // the colours that follow the wallpaper are changing now
        onAnsweredChanged: if (answered && root.job) settle.restart()
    }

    // a widget's store that lives only in memory
    component Sample: QtObject {
        property var data: ({})
        property var options: ({})
        signal reread()
        function set(patch) { data = Object.assign({}, data, patch) }
    }

    Item {
        id: stage
        x: -2 * width - 100000            // beside the window: rendered only for the photograph
        width: root.area.width; height: root.area.height

        Repeater {
            model: root.job ? root.job.places : []
            delegate: Loader {
                id: body
                required property var modelData
                readonly property bool preview: true        // read by the widget as `parent.preview`
                readonly property rect at: WidgetGrid.rect(root.grid, modelData)
                x: at.x; y: at.y; width: at.width; height: at.height
                Sample { id: sample }
                WidgetSettings {
                    id: settings
                    colors: tones
                    info: root.job ? root.job.kinds[body.modelData.kind] : null
                    stored: root.job && root.job.options[body.modelData.uid] || ({})
                    item: body.item
                    place: body.at
                }
                source: settings.info ? settings.info.url : ""
                onLoaded: if ("store" in item) { sample.data = item.sample || ({}); item.store = sample }
                Binding { target: body.item; property: "palette"; value: tones.palette; when: body.item && "palette" in body.item; restoreMode: Binding.RestoreNone }
                Binding { target: body.item; property: "cfgSources"; value: settings.cfgSources; when: body.item && "cfgSources" in body.item; restoreMode: Binding.RestoreNone }
                Binding { target: body.item; property: "cfg"; value: settings.cfg; when: body.item && "cfg" in body.item; restoreMode: Binding.RestoreNone }
                layer.enabled: root.shadow && !!item && !item.noShadow
                layer.effect: WidgetShadow { widget: settings }
            }
        }
    }
}
