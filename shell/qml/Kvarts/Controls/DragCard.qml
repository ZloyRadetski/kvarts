import Quickshell
import QtQuick
import Kvarts 1.0

// What is being dragged: up to three stacked thumbnails, a name or a count, and where it would land.
// Drawn in the window while a drag stays inside it, and grabbed as the picture of a drag that leaves it
// (see ExternalDrag).
//   items   [{ name, icon, thumb }] up to three of the dragged files
//   count   how many files are dragged
//   copy    a copy, not a move
//   target  { label } of the folder it would land in, or null
Surface {
    id: card
    property var items: []
    property int count: 0
    property bool copy: false
    property var target: null

    width: row.implicitWidth + 20
    height: Math.max(Theme.rowH, row.implicitHeight + 12)
    material: "menu"
    border.color: target ? Theme.accent : Style.matter.menu.line

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 10

        Item {
            anchors.verticalCenter: parent.verticalCenter
            width: 30 + Math.max(0, (card.items || []).length - 1) * 7
            height: 32

            Repeater {
                model: card.items || []
                delegate: Surface {
                    id: thumbCard
                    required property var modelData
                    required property int index
                    x: index * 7; y: index * 2; z: 3 - index
                    width: 28; height: 28
                    radius: Theme.rTag
                    color: Theme.well
                    
                    Image {
                        anchors.fill: parent
                        anchors.margins: thumbCard.modelData.thumb ? 1 : 4
                        fillMode: thumbCard.modelData.thumb ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                        sourceSize: Qt.size(56, 56)
                        cache: false
                        smooth: true
                        readonly property string icoName: thumbCard.modelData.icon || "text-x-generic"
                        readonly property string viaTheme: Icons.path(icoName)
                        source: thumbCard.modelData.thumb ? FilePick.url(thumbCard.modelData.thumb)
                                : (viaTheme ? FilePick.url(viaTheme) : Quickshell.iconPath(icoName, true))
                    }
                    Cut { anchors.fill: parent; visible: !!thumbCard.modelData.thumb; hole: true; size: thumbCard.radius; fill: card.color; line: Theme.line }
                }
            }
        }

        Column {
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            Text {
                text: {
                    const its = card.items || []
                    const verb = card.copy ? "+ " : ""
                    if (card.count === 1 && its.length > 0 && its[0].name) return verb + its[0].name
                    return verb + I18n.tr("%1 items").arg(card.count)
                }
                elide: Text.ElideMiddle
                width: Math.min(implicitWidth, 200)
                color: Theme.inkBright
                font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            Text {
                visible: card.target !== null
                text: card.target ? ("→ " + (card.target.label || "")) : ""
                elide: Text.ElideRight
                width: Math.min(implicitWidth, 200)
                color: Theme.dim
                font.family: Theme.fontMono; font.pixelSize: Theme.fLabel
            }
        }
    }
}
