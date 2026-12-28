import Quickshell
import Quickshell.Wayland
import QtQuick
import Kvarts 1.0
import Kvarts.Controls 1.0

// The password window of the `polkit` slot: draws what `Auth` says
PanelWindow {
    id: win
    anchors { top: true; bottom: true; left: true; right: true }
    exclusionMode: ExclusionMode.Ignore
    WlrLayershell.layer: WlrLayer.Overlay
    WlrLayershell.namespace: "kvarts-polkit"
    WlrLayershell.keyboardFocus: Auth.active ? WlrKeyboardFocus.Exclusive : WlrKeyboardFocus.None
    color: Theme.scrim(Config.get("polkit.kvarts.dim", 55) / 100 * fx.p)
    visible: Auth.active || fx.active

    function submit() { if (!Auth.waiting) return; Auth.submit(field.text); field.text = "" }
    // PAM asks in English even in another language: the usual question is translated, anything else is shown as it is
    function label(prompt) {
        const p = prompt.replace(/:\s*$/, "")
        return p === "Password" ? I18n.tr("Password") : p
    }
    function nextUser() { Auth.selectUser((Auth.users.indexOf(Auth.user) + 1) % Auth.users.length) }

    // who asks, as authd found it from the process; the text of the request is the requester's own and names nobody
    readonly property var req: Auth.request || ({})
    property bool details: false

    // what was typed never outlives the request it was typed for
    Connections { target: Auth; function onIdChanged() { field.text = ""; win.details = false; if (Auth.active) { field.forceActiveFocus(); Keyboard.look() } } }
    onVisibleChanged: if (visible) { field.forceActiveFocus(); Keyboard.look() }

    // every refused answer shakes the card: `failed` is cleared when the next one is sent
    Connections { target: Auth; function onFailedChanged() { if (Auth.failed) shake.restart() } }
    Shake { id: shake }

    Fx { id: fx; target: card; shown: Auth.active; event: "polkit"; edge: "none" }
    MouseArea { anchors.fill: parent }   // a click beside the card does nothing, on purpose

    Surface {
        material: "window"
        id: card
        anchors.centerIn: parent
        anchors.horizontalCenterOffset: shake.offset
        width: 420; height: body.implicitHeight + 2 * Theme.s4

        Column {
            id: body
            x: Theme.s4; y: Theme.s4; width: parent.width - 2 * Theme.s4
            spacing: Theme.s2 + Theme.s1
            // from wherever Tab has taken the focus
            Keys.onEscapePressed: Auth.cancel()
            SectionHead { width: parent.width; title: I18n.tr("Password required") }
            Row {
                width: parent.width; spacing: Theme.s2
                AppIcon { id: icon; visible: !!win.req.program_installed; icon: win.req.program_icon || ""; size: 32 }
                Text {
                    width: parent.width - (icon.visible ? icon.width + parent.spacing : 0)
                    anchors.verticalCenter: parent.verticalCenter
                    wrapMode: Text.WrapAtWordBoundaryOrAnywhere; textFormat: Text.PlainText
                    text: !win.req.program ? I18n.tr("It is not known which program is asking.")
                        : win.req.program_installed ? I18n.tr("{program} is asking.", { program: win.req.program })
                        : I18n.tr("A program that is not installed system-wide is asking: {path}", { path: win.req.program })
                    color: Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow; font.weight: Font.DemiBold
                }
            }
            Text {
                width: parent.width; wrapMode: Text.WordWrap; text: Auth.message; textFormat: Text.PlainText
                color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            Text {
                visible: Auth.users.length <= 1
                text: I18n.tr("User: {name}", { name: Auth.user }); textFormat: Text.PlainText
                color: Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            TextButton {
                visible: Auth.users.length > 1
                width: Math.min(implicitWidth, parent.width)
                asWritten: true; text: I18n.tr("User: {name} (click to change)", { name: Auth.user })
                onClicked: { win.nextUser(); field.forceActiveFocus() }
            }
            Surface {
                width: parent.width; height: 36; radius: Theme.radius * Style.field.radius
                color: Style.field.fill; border.color: Auth.failed ? Theme.red : field.activeFocus ? Style.field.focus.line : Theme.line
                TextInput {
                    id: field
                    anchors { fill: parent; leftMargin: 10; rightMargin: layout.visible ? layout.width + 8 : 10 }
                    activeFocusOnTab: true
                    Keys.onPressed: event => { Keyboard.look(); event.accepted = false }
                    verticalAlignment: TextInput.AlignVCenter; clip: true; focus: true
                    echoMode: Auth.secret ? TextInput.Password : TextInput.Normal
                    readOnly: !Auth.waiting
                    color: Auth.secret ? "transparent" : Theme.inkBright; font.family: Theme.fontUi; font.pixelSize: Theme.fRow
                    selectionColor: Auth.secret ? "transparent" : Theme.accent
                    selectedTextColor: Auth.secret ? "transparent" : Theme.inkBright
                    cursorDelegate: Rectangle { width: 1; color: Theme.inkBright; visible: field.cursorVisible && !Auth.secret }
                    SecretDots { input: field; visible: Auth.secret }
                    onAccepted: win.submit()
                }
                // a password typed on the wrong layout looks like a wrong password: always say which one is on
                TextButton {
                    id: layout
                    visible: Keyboard.layouts.length > 1
                    anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                    height: parent.height - 8; radius: Theme.rTag
                    text: Keyboard.code
                    onClicked: Keyboard.next()
                }
                Text {
                    x: 10; anchors.verticalCenter: parent.verticalCenter; visible: field.text === ""
                    text: Auth.waiting ? win.label(Auth.prompt) : I18n.tr("Checking…")
                    color: Theme.faint; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
                }
            }
            Text {
                visible: Keyboard.capsLock
                text: I18n.tr("Caps Lock is on.")
                color: Theme.redBright; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            Text {
                width: parent.width; wrapMode: Text.WordWrap; visible: text !== ""; textFormat: Text.PlainText
                text: Auth.info || (Auth.failed ? I18n.tr("That did not work, try again") : "")
                color: Auth.failed ? Theme.redBright : Theme.ink; font.family: Theme.fontUi; font.pixelSize: Theme.fBody
            }
            // the technical names, for those who want to check
            Text {
                width: parent.width; visible: win.details; textFormat: Text.PlainText
                wrapMode: Text.WrapAtWordBoundaryOrAnywhere; maximumLineCount: 8; elide: Text.ElideRight
                text: [I18n.tr("Action: {id}", { id: Auth.action }),
                    win.req.program_path ? I18n.tr("Program: {path}", { path: win.req.program_path }) : "",
                    win.req.detail || ""].filter(t => t).join("\n")
                color: Theme.dim; font.family: Theme.fontMono; font.pixelSize: Theme.fMicro
            }
            TextButton { quiet: true; text: I18n.tr("Details"); chosen: win.details; onClicked: win.details = !win.details }
            Row {
                anchors.right: parent.right
                spacing: 8
                TextButton { text: I18n.tr("Cancel"); onClicked: Auth.cancel() }
                TextButton { text: I18n.tr("Allow"); on: true; onClicked: win.submit() }
            }
        }
    }
}
