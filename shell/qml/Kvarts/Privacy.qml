pragma Singleton
import QtQuick
import Quickshell

// Who is watching the screen, listening to the microphone or using the camera right now. Needs the package permission
// "privacy"; without it the daemon tells only that the screen is watched or a camera is open, not by whom.
//     Privacy.screen, .microphone, .camera    in use now (the instant replay alone does not count as watching the screen)
//     Privacy.active                          any of them
//     Privacy.casts          [{ id, kind: "share" | "recording" | "replay", app, target: { kind, name | id | output }, since }]
//     Privacy.shares         only the programs' ones
//     Privacy.microphones    [{ app, name, device }]
//     Privacy.cameras        the same; programs that open a camera themselves and those that go through PipeWire
//     Privacy.appName(app, name)   the program's name to show ("Unknown program" when nobody could name it)
//     Privacy.stop(id)       end a program's screen share; a recording and the replay are stopped through `Capture`
Singleton {
    id: root
    property bool screen: false
    property var casts: []
    readonly property var shares: casts.filter(c => c.kind === "share")
    readonly property bool microphone: Audio.micInUse
    readonly property var microphones: Audio.micUsers
    property bool _cameraOpen: false
    property var _cameras: []
    readonly property bool camera: _cameraOpen || Audio.cameraInUse
    readonly property var cameras: _cameras.map(c => ({ app: c.app, name: c.app, device: c.device })).concat(Audio.cameraUsers)
    readonly property bool active: screen || microphone || camera

    function appName(app, name) {
        const e = Apps.find(app)
        return e && e.name ? e.name : name || app || I18n.tr("Unknown program")
    }
    function stop(id) { sock.send({ cmd: "stop", id: id }) }

    KvartsSocket {
        id: sock
        name: "privacy"
        onMessage: e => { if (e.type === "state") { root.casts = e.casts; root.screen = e.screen; root._cameras = e.cameras; root._cameraOpen = e.camera } }
        onConnectedChanged: if (!connected) { root.screen = false; root.casts = []; root._cameraOpen = false; root._cameras = [] }
    }
}
