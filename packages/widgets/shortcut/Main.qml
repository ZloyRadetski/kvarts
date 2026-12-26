import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// An application on the desktop: it and, if wanted, an icon of one's own are chosen in the widget's settings.
Item {
    id: root
    readonly property int cols: 6
    readonly property int rows: 6
    readonly property int minCols: 3
    readonly property int minRows: 3
    property var cfg: ({})
    readonly property string app: cfg.app || ""
    readonly property var entry: Apps.entry(app)
    readonly property bool named: cfg.label !== false && app !== ""

    WidgetCard {
        anchors.fill: parent
        visible: root.app === "" || hit.containsMouse
    }
    AppIcon {
        id: pic
        visible: root.app !== ""
        anchors.horizontalCenter: parent.horizontalCenter
        y: (parent.height - height - (root.named ? name.height + 4 : 0)) / 2
        size: Math.max(16, Math.min(128, Math.min(parent.width, parent.height - (root.named ? name.height + 4 : 0)) - 16))
        app: root.app
        icon: root.cfg.icon || ""
    }
    Text {
        id: name
        visible: root.named
        anchors { top: pic.bottom; topMargin: 4; horizontalCenter: parent.horizontalCenter }
        width: parent.width - 8; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
        text: root.entry ? root.entry.name : root.app
        color: Theme.inkBright; style: Text.Outline; styleColor: Theme.well
        font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
    }
    Text {
        visible: root.app === ""
        anchors.centerIn: parent; width: parent.width - 12
        horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
        text: I18n.tr("Choose an application in the widget's settings")
        color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fLabel
    }
    MouseArea {
        id: hit
        anchors.fill: parent; enabled: root.app !== ""; hoverEnabled: true; cursorShape: Qt.PointingHandCursor
        onClicked: Apps.launch(root.app)
    }
}
