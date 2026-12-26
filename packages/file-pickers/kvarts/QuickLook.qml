import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// One file over the whole window (Space). The arrows go to the next one.
Rectangle {
    id: root
    required property var picker
    required property Words say
    signal closed()
    signal stepped(int by)
    color: Theme.well

    readonly property var e: picker.entries.length >= 0 ? picker.entryByPath(picker.focusedPath) : null
    readonly property var m: e && picker.meta && picker.meta.path === e.path ? picker.meta : null
    readonly property string picture: !e ? "" : e.kind === "image" ? e.path : e.kind === "video" || e.kind === "audio" ? m && m.thumb || picker.thumbOf(e.path) || "" : ""
    readonly property bool texted: picture === "" && !!m && (m.lines || []).length > 0

    MouseArea { anchors.fill: parent; hoverEnabled: true; onWheel: wheel => root.stepped(wheel.angleDelta.y > 0 ? -1 : 1); onClicked: root.closed() }

    Item {
        id: stage
        anchors { fill: parent; margins: Theme.s4; bottomMargin: foot.height + Theme.s3 }
        Image {
            visible: root.picture !== ""
            anchors.fill: parent
            fillMode: Image.PreserveAspectFit
            sourceSize: Qt.size(1600, 1200)
            asynchronous: true; cache: false; smooth: true
            source: root.picture !== "" ? FilePick.url(root.picture) : ""
        }
        Surface {
            visible: root.texted
            anchors { top: parent.top; bottom: parent.bottom; horizontalCenter: parent.horizontalCenter }
            width: Math.min(parent.width, 820)
            color: Theme.sheet; border.width: Theme.border; border.color: Theme.line
            Flickable {
                anchors { fill: parent; margins: Theme.s3 }
                contentWidth: width; contentHeight: body.implicitHeight
                clip: true; boundsBehavior: Flickable.StopAtBounds
                Text {
                    id: body
                    width: parent.width; wrapMode: Text.WrapAnywhere; textFormat: Text.PlainText
                    text: root.texted ? root.m.lines.join("\n") : ""
                    color: Theme.ink; font.family: Theme.fontMono; font.pixelSize: Theme.fNote
                }
            }
        }
        FileArt {
            visible: root.picture === "" && !root.texted
            anchors.centerIn: parent
            width: 240; height: 240
            picker: root.picker; entry: root.e; back: root.color
        }
    }

    Rectangle {
        id: foot
        anchors { left: parent.left; right: parent.right; bottom: parent.bottom }
        height: 48; color: Theme.sheet
        MouseArea { anchors.fill: parent }
        Rectangle { width: parent.width; height: 1; color: Theme.line }
        Text {
            id: name
            anchors { left: parent.left; leftMargin: 16; verticalCenter: parent.verticalCenter }
            width: Math.min(implicitWidth, parent.width - keys.width - about.implicitWidth - 64)
            text: root.e ? root.e.name : ""; elide: Text.ElideMiddle
            color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.Bold
        }
        Text {
            id: about
            anchors { left: name.right; leftMargin: 14; verticalCenter: parent.verticalCenter }
            text: !root.e ? "" : [root.e.is_dir ? root.say.kind(root.e) : root.say.size(root.e.size), root.m && root.m.width > 0 ? root.m.width + "×" + root.m.height : "", root.m ? root.say.duration(root.m.duration_ms) : ""].filter(x => x).join(" · ")
            color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
        }
        Row {
            id: keys
            anchors { right: parent.right; rightMargin: 12; verticalCenter: parent.verticalCenter }
            spacing: 6
            GlyphButton { quiet: true; icon: "pan-start"; tip: I18n.tr("Previous file"); shortcut: "←"; onClicked: root.stepped(-1) }
            Text {
                anchors.verticalCenter: parent.verticalCenter
                text: I18n.trc("which of how many", "%1 of %2").arg(root.picker.entries.findIndex(x => x.path === root.picker.focusedPath) + 1).arg(root.picker.entries.length)
                color: Theme.dim; font.family: Theme.fontUi; font.pixelSize: Theme.fNote
            }
            GlyphButton { quiet: true; icon: "pan-end"; tip: I18n.tr("Next file"); shortcut: "→"; onClicked: root.stepped(1) }
            Item { width: 6; height: 1 }
            TextButton { asWritten: true; text: I18n.tr("Close"); shortcut: "Esc"; tip: I18n.tr("Back to the files"); onClicked: root.closed() }
        }
    }
}
