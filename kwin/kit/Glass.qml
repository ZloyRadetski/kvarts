pragma Singleton
import QtQuick

// Inside KWin there is no glass: KWin does not blur behind what it draws itself. The surfaces are painted dense.
QtObject {
    readonly property bool active: false
}
