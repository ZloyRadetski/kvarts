import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// A picture of the user's own: the file is chosen in the widget's settings, "Turn" turns it a quarter.
Item {
    id: root
    readonly property int cols: 16
    readonly property int rows: 12
    readonly property int minCols: 4
    readonly property int minRows: 4
    property var cfg: ({})
    property var store: null
    property int turn: 0
    onStoreChanged: if (store) turn = store.data.turn || 0
    function action(key) {
        if (key !== "rotate") return
        turn = (turn + 90) % 360
        if (store) store.set({ turn: turn })
    }

    // decoded no larger than it is shown, in steps, so that resizing does not read the file at every pixel
    readonly property int side: Math.ceil(Math.max(width, height) * Screen.devicePixelRatio / 256) * 256

    Picture {
        id: picture
        anchors.fill: parent
        turn: root.turn; whole: root.cfg.fit === "fit"
        source: FilePick.url(root.cfg.picture || "")
        // one side is enough to keep the proportions; twice over, so that a wide picture filling a tall place stays sharp
        sourceSize.width: root.side * 2
    }

    WidgetCard {
        anchors.fill: parent
        visible: picture.status !== Image.Ready && picture.status !== Image.Loading
        Text {
            anchors.centerIn: parent; width: parent.width - 20
            horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
            text: picture.status === Image.Error ? I18n.tr("The picture cannot be read") : I18n.tr("Choose a picture in the widget's settings")
            color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
        }
    }
}
