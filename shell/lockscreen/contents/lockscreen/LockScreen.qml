import QtQuick
import "state.js" as LockState

// Thin pure-QtQuick host for the `lockscreen` slot, loaded by kscreenlocker_greet via
// PLASMA_DEFAULT_SHELL=org.kvarts.lockscreen. Zero org.kde.plasma.* or Quickshell imports.
Item {
    id: root
    implicitWidth: 1280
    implicitHeight: 720

    // Magical properties and signals expected by kscreenlocker_greet
    property bool viewVisible: true
    property bool suspendToRamSupported: false
    property bool suspendToDiskSupported: false
    signal suspendToRam()
    signal suspendToDisk()

    readonly property var _state: (LockState && LockState.data) ? LockState.data : ({})
    readonly property var _themeData: _state.theme || ({})
    readonly property var _colors: _themeData.colors || ({})
    readonly property var _fonts: _themeData.fonts || ({})
    readonly property var _shape: _themeData.shape || ({})
    readonly property var _i18n: _state.i18n || ({})
    readonly property var _cfgRoot: _state.lockscreen || ({})
    readonly property var _greeterRoot: _state.greeter || ({})
    readonly property bool _hasAuth: typeof authenticator !== "undefined" && authenticator !== null

    // Private secret buffer held only while PAM is spinning up; never exposed on `lock`.
    property string _pendingSecret: ""
    property bool _hasPendingSecret: false
    // kscreenlocker 6.8 never clears authenticator.promptForSecret after respond() or failed(),
    // so track whether PAM actually has an unanswered pending prompt right now.
    property bool _promptPending: false
    property bool _triedFallback: false
    property bool _emergency: false
    // what the system said since the last refusal ("the account is locked for 10 minutes" comes before the password)
    property string _said: ""

    function _isAuthenticating() {
        return _hasAuth && (typeof authenticator.state === "number" ? authenticator.state === 1 : true)
    }

    function _isIdle() {
        return _hasAuth && (typeof authenticator.state === "number" ? authenticator.state === 0 : false)
    }

    function _sendResponse(password) {
        root._promptPending = false
        root._hasPendingSecret = false
        root._pendingSecret = ""
        _authWatchdog.restart()
        authenticator.respond(password)
    }

    function _onPromptReady() {
        if (!_hasAuth || authenticator.unlocked || root._isIdle()) return
        if (root._hasPendingSecret) {
            root._sendResponse(root._pendingSecret)
        } else {
            root._promptPending = true
            lock.waiting = false
            _authWatchdog.stop()
        }
    }

    function _say(message) {
        if (!message) return
        if (root._said.split("\n").indexOf(message) < 0) root._said += (root._said ? "\n" : "") + message
        lock.info = root._said
    }

    function _lookup(obj, dotted, fallback) {
        if (!obj || typeof obj !== "object") return fallback
        const parts = String(dotted).split(".")
        let cur = obj
        for (let i = 0; i < parts.length; i++) {
            if (cur === null || cur === undefined || typeof cur !== "object" || !(parts[i] in cur)) {
                return fallback
            }
            cur = cur[parts[i]]
        }
        return cur === undefined || cur === null ? fallback : cur
    }

    function _submitSecret(password) {
        if (lock.waiting) return
        lock.failed = false
        lock.info = ""
        if (!_hasAuth) {
            lock.waiting = true
            _previewTimer.secret = password
            _previewTimer.restart()
            return
        }
        lock.waiting = true
        _authWatchdog.restart()
        if (authenticator.inPasswordDelay) {
            _pendingSecret = password
            _hasPendingSecret = true
            return
        }
        if (root._promptPending && root._isAuthenticating()) {
            root._sendResponse(password)
        } else {
            _pendingSecret = password
            _hasPendingSecret = true
            authenticator.startAuthenticating()
        }
    }

    Timer {
        id: _authRetry
        interval: 300
        repeat: true
        running: root._hasAuth && root._hasPendingSecret && !authenticator.unlocked
        onTriggered: {
            if (authenticator.inPasswordDelay) return
            if (root._promptPending && root._isAuthenticating()) {
                root._sendResponse(root._pendingSecret)
            } else if (!authenticator.busy && root._isIdle()) {
                authenticator.startAuthenticating()
            }
        }
    }

    Timer {
        id: _authWatchdog
        interval: 10000
        onTriggered: {
            if (lock.waiting) {
                root._promptPending = false
                root._hasPendingSecret = false
                root._pendingSecret = ""
                lock.waiting = false
                const I18n = lock   // the locker translates; named so that kvarts-i18n finds the string
                lock.info = I18n.tr("The password check is not answering. Try again.")
            }
        }
    }

    Timer {
        id: _clock
        interval: 1000
        repeat: true
        running: true
        onTriggered: lock.now = new Date()
    }

    function _pollLayout() {
        const url = _state.layoutFile || ""
        if (!url) return
        const xhr = new XMLHttpRequest()
        xhr.onreadystatechange = function() {
            if (xhr.readyState === XMLHttpRequest.DONE && (xhr.status === 200 || xhr.status === 0)) {
                const txt = String(xhr.responseText || "").trim()
                if (txt.length > 0 && txt !== lock.layout) lock.layout = txt
            }
        }
        xhr.open("GET", url)
        xhr.send()
    }

    Timer {
        id: _layoutPoll
        interval: 300
        repeat: true
        running: true
        triggeredOnStart: true
        onTriggered: root._pollLayout()
    }

    Timer {
        id: _previewTimer
        property string secret: ""
        interval: 400
        onTriggered: {
            lock.waiting = false
            if (secret === "wrong" || secret === "") {
                lock.failed = true
            } else {
                lock.info = lock.tr("Unlocked")
            }
            secret = ""
        }
    }

    // Safe contract exposed to lockscreen packages as `required property var lock`.
    QtObject {
        id: lock
        property date now: new Date()
        readonly property string user: (typeof kscreenlocker_userName !== "undefined" && kscreenlocker_userName) ? kscreenlocker_userName : ""
        readonly property string userImage: (typeof kscreenlocker_userImage !== "undefined" && kscreenlocker_userImage) ? kscreenlocker_userImage : ""
        property bool waiting: false
        property bool failed: false
        property bool unlocked: false
        property string layout: ""
        property string info: ""
        property string prompt: ""
        readonly property bool canSuspend: root.suspendToRamSupported
        readonly property bool canHibernate: root.suspendToDiskSupported

        readonly property var theme: ({
            well:   root._colors.well   || "#151517",     // data: fallback, the locker has no Theme
            sheet:  root._colors.sheet  || "#1a1a1c",     // data: fallback, the locker has no Theme
            paper:  root._colors.paper  || "#1f1f21",     // data: fallback, the locker has no Theme
            line:   root._colors.line   || "#2a2a2a",     // data: fallback, the locker has no Theme
            ink:    root._colors.ink    || "#ffffff",     // data: fallback, the locker has no Theme
            inkBright: root._colors["ink-bright"] || "#ffffff",     // data: fallback, the locker has no Theme
            button: root._colors.button || "#262628",     // data: fallback, the locker has no Theme
            dim:    root._colors.faint  || "#8a8a8a",     // data: fallback, the locker has no Theme
            accent: root._colors.accent || "#ffffff",     // data: fallback, the locker has no Theme
            red:    root._colors.red    || "#e05a5a",     // data: fallback, the locker has no Theme
            redBright: root._colors["red-bright"] || "#f0574d",     // data: fallback, the locker has no Theme
            fontUi:   root._fonts.ui   || "Onest",
            fontMono: root._fonts.mono || "IBM Plex Mono",
            radius: root._shape.radius !== undefined ? root._shape.radius : 6,
            border: root._shape.border !== undefined ? root._shape.border : 1,
            cut: root._shape.cut === undefined || Number(root._shape.cut) > 0
        })

        // Prefer lockscreen.<key>, fall back to greeter.<key> so the lock screen matches the login screen by default
        function cfg(key, fallback) {
            const v = root._lookup(root._cfgRoot, key, undefined)
            if (v !== undefined && v !== "") return v
            const g = root._lookup(root._greeterRoot, key, undefined)
            if (g !== undefined && g !== "") return g
            return fallback
        }
        function tr(text) {
            const v = root._i18n[text]
            return (typeof v === "string" && v.length > 0) ? v : text
        }
        // a built-in duration, scaled by Settings → Animations (0 while they are off)
        function ms(base) {
            const a = root._state.anim || ({})
            return a.enabled === false ? 0 : Math.round(base * (typeof a.scale === "number" ? a.scale : 1))
        }
        function clear() { failed = false; info = "" }
        function submit(password) { root._submitSecret(String(password === undefined || password === null ? "" : password)) }
        function suspend() { if (root.suspendToRamSupported) root.suspendToRam() }
        function hibernate() { if (root.suspendToDiskSupported) root.suspendToDisk() }
    }

    Connections {
        target: root._hasAuth ? authenticator : null
        function onPromptForSecretChanged() {
            if (!authenticator.promptForSecret || authenticator.promptForSecret.length === 0) return
            // kscreenlocker 6.8 emits promptForSecretChanged before storing m_pendingPrompt,
            // so defer responding/marking ready until the next event-loop turn.
            Qt.callLater(root._onPromptReady)
        }
        function onPromptChanged() {
            if (authenticator.prompt) {
                lock.prompt = authenticator.prompt
                lock.info = authenticator.prompt
                Qt.callLater(function() {
                    if (!root._hasAuth || authenticator.unlocked || root._isIdle()) return
                    root._promptPending = true
                    lock.waiting = false
                    _authWatchdog.stop()
                })
            }
        }
        function onStateChanged() {
            if (root._isIdle()) {
                root._promptPending = false
            }
        }
        function onInfoMessageChanged() {
            root._say(authenticator.infoMessage)
        }
        function onErrorMessageChanged() {
            root._say(authenticator.errorMessage)
        }
        function onFailed(what) {
            if (Number(what || 0) !== 0) return
            root._promptPending = false
            root._hasPendingSecret = false
            root._pendingSecret = ""
            lock.waiting = false
            lock.info = root._said
            root._said = ""
            lock.failed = true
            _authWatchdog.stop()
        }
        function onInPasswordDelayChanged() {
            if (!authenticator.inPasswordDelay && !authenticator.unlocked && root._hasPendingSecret) {
                if (root._promptPending && root._isAuthenticating()) {
                    root._sendResponse(root._pendingSecret)
                } else {
                    authenticator.startAuthenticating()
                }
            }
        }
        function onSucceeded() {
            authenticator.stopAuthenticating()
            root._promptPending = false
            root._hasPendingSecret = false
            root._pendingSecret = ""
            root._said = ""
            lock.waiting = false
            lock.failed = false
            lock.unlocked = true
            _authWatchdog.stop()
            _unlockTimer.restart()
        }
    }

    Timer {
        id: _unlockTimer
        interval: 160
        onTriggered: Qt.quit()
    }

    function _loadInitial() {
        const primary = _state.packageUrl || ""
        const fallback = _state.fallbackUrl || ""
        if (primary !== "") {
            pkgLoader.setSource(primary, { lock: lock })
        } else if (fallback !== "") {
            _triedFallback = true
            pkgLoader.setSource(fallback, { lock: lock })
        } else {
            _emergency = true
        }
    }

    Component.onCompleted: {
        if (_hasAuth && _isAuthenticating() && !authenticator.busy && !authenticator.inPasswordDelay
                && authenticator.promptForSecret && authenticator.promptForSecret.length > 0) {
            _promptPending = true
        }
        _loadInitial()
    }

    Rectangle {
        anchors.fill: parent
        color: "#000000"     // data: emergency screen, no theme can be counted on
    }

    Loader {
        id: pkgLoader
        anchors.fill: parent
        visible: !root._emergency
        onStatusChanged: {
            if (status === Loader.Error) {
                console.warn("kvarts-lockscreen: failed to load package:", source)
                const fallback = root._state.fallbackUrl || ""
                if (!root._triedFallback && fallback !== "" && String(source) !== fallback) {
                    root._triedFallback = true
                    setSource(fallback, { lock: lock })
                } else {
                    root._emergency = true
                }
            }
        }
    }

    // Built-in emergency unlock UI: shown only if both the chosen package and built-in fallback fail.
    Rectangle {
        anchors.fill: parent
        color: "#000000"     // data: emergency screen, no theme can be counted on
        visible: root._emergency

        Column {
            anchors.centerIn: parent
            width: 320
            spacing: 16

            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: Qt.formatTime(lock.now, "HH:mm")
                color: "#ffffff"     // data: emergency screen, no theme can be counted on
                font.family: "monospace"
                font.pixelSize: 64
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: lock.user
                color: "#cccccc"     // data: emergency screen, no theme can be counted on
                font.pixelSize: 18
                visible: text !== ""
            }
            Rectangle {
                width: parent.width
                height: 40
                radius: 6
                color: "transparent"
                border.width: 1
                border.color: lock.failed ? "#e05a5a" : "#ffffff"     // data: emergency screen, no theme can be counted on

                TextInput {
                    id: emergencyInput
                    anchors { fill: parent; margins: 10 }
                    verticalAlignment: TextInput.AlignVCenter
                    echoMode: TextInput.Password
                    color: "#ffffff"     // data: emergency screen, no theme can be counted on
                    font.pixelSize: 15
                    readOnly: lock.waiting
                    focus: root._emergency
                    onAccepted: {
                        lock.submit(text)
                        text = ""
                    }
                }
            }
            Text {
                width: parent.width
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: lock.info || (lock.failed ? lock.tr("Wrong password") : "")
                color: lock.failed ? "#e05a5a" : "#8a8a8a"     // data: emergency screen, no theme can be counted on
                font.pixelSize: 13
            }
        }
    }
}
