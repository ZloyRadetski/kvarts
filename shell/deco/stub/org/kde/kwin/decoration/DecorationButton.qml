import QtQuick
// What a frame package's Button.qml may read from KWin's DecorationButton; the renderer sets them per state.
Item {
    property bool hovered: false
    property bool pressed: false
    property bool toggled: false
    property bool checkable: false
    property bool checked: toggled
    property int buttonType: 0
    signal clicked()
}
