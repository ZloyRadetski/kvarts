import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The page "Depth" of the widget editor: the depth effect with its model, and the parallax, in layers or with volume.
Column {
    id: page
    required property var host              // Widgets.qml
    readonly property var net: host.net     // Depth.qml
    readonly property var info: net.models[net.model]
    spacing: Theme.s3 - 4

    component Label: Text { color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody }
    component Note: Text { color: Theme.dim; wrapMode: Text.Wrap; font.family: Theme.fontUi; font.pixelSize: Theme.fNote }
    // a clock behind and in front of a shape: what the switch is about
    component Sketch: Cut {
        property bool behind: false
        width: 72; height: 48; size: Theme.rCtl; fill: Theme.well; line: Theme.line; clip: true
        Text { z: parent.behind ? 0 : 2; anchors.centerIn: parent; text: "12:45"; font.weight: Font.Bold; color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow }
        Cut { z: 1; width: 28; height: 36; size: Theme.rTile; corners: Cut.TopLeft | Cut.TopRight; anchors { horizontalCenter: parent.horizontalCenter; bottom: parent.bottom; bottomMargin: 1 } fill: Theme.plate }
    }

    function failure(code) {
        return ({
            memory: I18n.tr("Not enough free memory for this model. Close something or choose the fast one."),
            network: I18n.tr("The download failed. Check the connection and try again."),
            checksum: I18n.tr("The downloaded file is damaged. Try again."),
            disk: I18n.tr("The file could not be written. Is the disk full?"),
            picture: I18n.tr("This picture cannot be read."),
            arch: I18n.tr("This processor is not supported.")
        })[code] || I18n.tr("The neural net did not run.")
    }
    function downloading(id) { return id !== "" && page.net.fetching === id }
    readonly property bool depthFetch: page.net.fetching.startsWith("depth-")
    function message() {
        const d = page.net
        if (d.error) return page.failure(d.error)
        if (d.fetching && !page.depthFetch) return I18n.tr("Downloading… {percent}%", { percent: Math.round(d.progress * 100) })
        if (!d.installed) return I18n.tr("The neural net is downloaded once and runs on this computer; pictures are not sent anywhere.")
        if (!d.on) return ""
        if (d.cutting) return I18n.tr("Looking for the subject…")
        if (d.none) return I18n.tr("No subject found in this picture. Try another model or another picture.")
        return I18n.tr("The layers under the desktop and the X-ray show what is behind the subject and what is in front of it.")
    }
    function volumeMessage() {
        const d = page.net
        if (d.mapError) return page.failure(d.mapError)
        if (d.fetching && page.depthFetch) return I18n.tr("Downloading… {percent}%", { percent: Math.round(d.progress * 100) })
        if (!d.mapInstalled) return I18n.tr("The neural net is downloaded once and runs on this computer; pictures are not sent anywhere.")
        if (!Anim.on) return I18n.tr("Animations are off, so nothing moves.")
        if (d.mapping) return I18n.tr("Measuring the depth of the picture…")
        if (d.flat) return I18n.tr("This picture has no depth to it, so it moves as a whole.")
        return I18n.tr("Near things move further than far ones. Close the editor and move the pointer over the bare desktop.")
    }

    SectionLabel { text: I18n.tr("Depth effect") }
    Row { spacing: Theme.s2; Sketch {} Sketch { behind: true } }
    Item {
        width: parent.width; height: Math.max(what.implicitHeight, Theme.ctlH)
        Note { id: what; width: parent.width - toggle.width - Theme.s3; anchors.verticalCenter: parent.verticalCenter; text: I18n.tr("Widgets can hide behind what is in the foreground of the wallpaper.") }
        Toggle {
            id: toggle
            framed: true; name: I18n.tr("Depth effect")
            visible: page.net.installed
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            checked: page.net.on
            onToggled: on => Config.set("desktop.depth", on, page.host.screen)
            HoverHandler { onHoveredChanged: page.net.peek = hovered }
        }
    }
    TextButton {
        visible: !page.net.installed
        enabled: !page.net.fetching
        width: parent.width
        on: true
        text: I18n.tr("Turn on") + (page.info ? " · " + I18n.tr("{mb} MB", { mb: page.info.megabytes }) : "")
        onClicked: page.net.turnOn()
    }
    ProgressBar { visible: page.net.fetching !== "" && !page.depthFetch; width: parent.width; value: page.net.progress }
    TextButton { visible: page.net.fetching !== "" && !page.depthFetch; text: I18n.tr("Cancel"); onClicked: page.net.cancel() }
    Note { visible: text !== ""; width: parent.width; text: page.message(); color: page.net.error ? Theme.redBright : Theme.dim }
    Repeater {
        model: [
            { id: "light", text: I18n.tr("Fast model") },
            { id: "quality", text: I18n.tr("Quality model") },
            { id: "precise", text: I18n.tr("Precise model") }
        ]
        TextButton {
            required property var modelData
            readonly property var info: page.net.models[modelData.id]
            width: page.width
            text: modelData.text + (info ? " · " + I18n.tr("{mb} MB", { mb: info.megabytes }) : "")
            chosen: page.net.model === modelData.id
            onClicked: { page.net.fetchError = ""; Config.set("desktop.depth_model", modelData.id) }
        }
    }
    Note {
        visible: text !== ""
        width: parent.width
        text: page.net.model === "quality" ? I18n.tr("The quality model needs about 6 GB of free memory for a few seconds per picture.")
              : page.net.model === "precise" ? I18n.tr("The precise model has the cleanest edges and keeps only the main subject. It needs about 6 GB of free memory and up to half a minute per picture.")
              : ""
    }
    TextButton {
        visible: page.net.installed
        text: I18n.tr("Delete model")
        onClicked: page.host.asking = page.net.model
    }
    // over the whole editor: the download it takes to get the model back is a big one
    Modal {
        id: ask
        parent: page.host.overlay
        anchors.fill: parent
        open: page.host.asking !== ""
        readonly property var info: page.net.models[page.host.asking]
        title: I18n.tr("Delete model")
        onDismissed: page.host.asking = ""
        Component.onDestruction: if (page.host) page.host.asking = ""
        Text {
            width: parent.width; wrapMode: Text.Wrap; color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            text: I18n.tr("To use it again, {mb} MB have to be downloaded once more.", { mb: ask.info ? ask.info.megabytes : "?" })
        }
        safe: keep
        buttons: [
            TextButton { id: keep; text: I18n.tr("Cancel"); onClicked: page.host.asking = "" },
            TextButton { text: I18n.tr("Delete"); onClicked: { page.net.remove(page.host.asking); page.host.asking = "" } }
        ]
    }

    SectionLabel { text: I18n.tr("Parallax") }
    Item {
        width: parent.width; height: Math.max(drift.implicitHeight, Theme.ctlH)
        Note { id: drift; width: parent.width - moves.width - Theme.s3; anchors.verticalCenter: parent.verticalCenter; text: I18n.tr("The desktop drifts a little as the pointer moves over it.") }
        Toggle {
            id: moves
            framed: true; name: I18n.tr("Parallax")
            anchors { right: parent.right; verticalCenter: parent.verticalCenter }
            checked: page.host.parallax
            onToggled: on => Config.set("desktop.parallax", on, page.host.screen)
        }
    }
    Segmented {
        visible: page.host.parallax
        width: parent.width
        options: [{ id: "light", text: I18n.tr("Weak") }, { id: "medium", text: I18n.tr("Medium") }, { id: "strong", text: I18n.tr("Strong") }]
        current: Config.get("desktop.parallax_strength", "medium", page.host.screen)
        onPicked: id => Config.set("desktop.parallax_strength", id, page.host.screen)
    }
    Segmented {
        id: kind
        visible: page.host.parallax
        width: parent.width
        options: [{ id: "layers", text: I18n.tr("In layers") }, { id: "depth", text: I18n.tr("With volume") }]
        current: Config.get("desktop.parallax_kind", "layers", page.host.screen)
        onPicked: id => Config.set("desktop.parallax_kind", id, page.host.screen)
    }
    Column {
        id: volume
        visible: page.host.parallax && kind.current === "depth"
        width: parent.width
        spacing: page.spacing
        readonly property var info: page.net.models[page.net.mapModel]
        Repeater {
            model: [
                { id: "depth-small", text: I18n.tr("Fast model"), free: true },
                { id: "depth-base", text: I18n.tr("Quality model"), free: false },
                { id: "depth-large", text: I18n.tr("Precise model"), free: false }
            ]
            TextButton {
                required property var modelData
                readonly property var info: page.net.models[modelData.id]
                width: volume.width
                text: modelData.text + (info ? " · " + I18n.tr("{mb} MB", { mb: info.megabytes }) : "")
                      + (modelData.free ? "" : " · " + I18n.tr("non-commercial"))
                chosen: page.net.mapModel === modelData.id
                onClicked: { page.net.fetchError = ""; Config.set("desktop.parallax_model", modelData.id) }
            }
        }
        Note {
            visible: page.net.mapModel !== "depth-small"
            width: parent.width
            text: (page.net.mapModel === "depth-large" ? I18n.tr("It needs about 3 GB of free memory for a few seconds per picture.") + " " : "")
                  + I18n.tr("Depth Anything V2 Base and Large are under CC BY-NC 4.0: for non-commercial use only.")
        }
        TextButton {
            visible: !page.net.mapInstalled
            enabled: !page.net.fetching
            width: parent.width
            on: true
            text: I18n.tr("Download") + (volume.info ? " · " + I18n.tr("{mb} MB", { mb: volume.info.megabytes }) : "")
            onClicked: page.net.fetch(page.net.mapModel)
        }
        ProgressBar { visible: page.depthFetch; width: parent.width; value: page.net.progress }
        TextButton { visible: page.depthFetch; text: I18n.tr("Cancel"); onClicked: page.net.cancel() }
        Note { width: parent.width; text: page.volumeMessage(); color: page.net.mapError ? Theme.redBright : Theme.dim }
        // what the net made of this picture: white is near
        Image {
            visible: page.net.mapped
            width: parent.width; height: visible && implicitWidth > 0 ? width * implicitHeight / implicitWidth : 0
            source: visible ? page.net.map.source : ""
        }
        TextButton {
            visible: page.net.mapInstalled
            text: I18n.tr("Delete model")
            onClicked: page.host.asking = page.net.mapModel
        }
    }
}
