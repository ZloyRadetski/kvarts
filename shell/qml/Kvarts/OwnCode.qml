pragma Singleton
import Quickshell
import QtQuick

// Where QML that is not the shell's own may run.
//   OwnCode.trusted(url)   packages and the parts of a rice load only from the user's kvarts data or the system's
//   OwnCode.allowed        may a rice draw parts itself in this process? No, unless the process says so: the one that
//                          draws the password window never does, and the lock and login screens have no loader at all.
Singleton {
    property bool allowed: false
    function trusted(u) {
        const s = String(u)
        if (s.indexOf("..") >= 0) return false
        return s.startsWith("file://" + Quickshell.env("HOME") + "/.local/share/kvarts/") || s.startsWith("file:///usr/share/")
    }
}
