import QtQuick
import QtQuick.Shapes

// One scene for the login screen and the lock screen: the time, the day as a ruler and the password line, on a plain
// ground or a picture. A wave of dots answers every key. Pure QtQuick, because the lock screen has no Quickshell and no
// Kvarts.Controls; packages/greeter/kvarts and packages/lockscreen/kvarts only translate their host into `face`.
// At rest nothing here moves: no frame is drawn until the time shown changes or a key is pressed.
Item {
    id: scene
    // now, user, layout, waiting, failed, leaving, info, splash, fontUi, fontMono, red, textScale,
    // words: { password, checking, wrong, name, other, caps } (translated by the face),
    // opt(key, default), ms(duration), submit(text), clear(),
    // nextLayout(): null = the layout is only shown, it cannot be switched from here
    // users: names to choose from (null = nobody else), selectUser(i), otherUser(name)
    // left / right: [{ text, run }], the links in the bottom corners; { text, choices, chosen, pick(i) } opens a list
    // tones (optional): colours of the theme { background, ink, dim, line, clock, plate }, used instead of the chosen ones
    // splash: the boot splash this screen goes on from (FromSplash.qml), null = none
    // leds (optional): the folder of the keyboard lights, for Caps Lock
    required property var face

    readonly property var tones: face.tones || null
    function colour(k, d) { return tones && tones[k] ? tones[k] : face.opt(k, "") || d }
    readonly property bool stacked: face.opt("clock_form", "row") === "stack"      // the hours over the minutes
    readonly property bool ruler: face.opt("ruler", true)                          // else the date is words over the clock
    readonly property bool solid: face.opt("field", "line") === "solid"
    readonly property color clockInk: tones && tones.clock ? tones.clock : ink
    readonly property color bg: colour("background", "#000000")     // data: the greeter's own default, no theme token has it
    readonly property color ink: colour("ink", "#ffffff")     // data: the greeter's own default, no theme token has it
    readonly property string picture: face.opt("picture", "")
    // over a picture the quiet colours come closer to the text, or they would be lost in it
    readonly property color dim: over(colour("dim", "#8a8a8a"), 0.65)     // data: the greeter's own default, no theme token has it
    readonly property color line: over(colour("line", "#2a2a2a"), 0.35)     // data: the greeter's own default, no theme token has it
    function over(c, part) { return picture === "" ? c : Qt.tint(c, Qt.rgba(ink.r, ink.g, ink.b, part)) }
    readonly property string side: face.opt("position", "center")
    readonly property bool clockOn: face.opt("clock", true)
    // sizes follow the monitor: 1 on a screen 1080 high
    readonly property real u: Math.max(0.8, height / 1080)
    readonly property int edge: Math.round(40 * u)
    readonly property real t: u * (face.textScale || 1)   // text follows the text size setting too
    // no shaders (KWin restarts a crashed lock screen with software rendering): everything but the waves
    readonly property bool plain: GraphicsInfo.api === GraphicsInfo.Software || GraphicsInfo.api === GraphicsInfo.Null
                                  || sheet.status === ShaderEffect.Error

    property bool entered: false
    // somebody typed before the entrance was over: what one types is shown at once
    property bool hurried: false
    function hurry() {
        if (entered && !entrance.running) return
        if (!entered) { hurried = true; entered = true }
        if (splash) { entrance.stop(); cutShort.start() }
    }
    readonly property var splash: face.splash || null
    Component.onCompleted: {
        if (!splash) entrance.start()
        field.forceActiveFocus()
        if (face.users && face.user === "") { naming = true; namer.forceActiveFocus() }
        // the keyboard lights cannot be listed from QML: every input number is tried once
        for (let i = 0; i < 256; i++) readLamp((face.leds || "/sys/class/leds/") + "input" + i + "::capslock/brightness")
    }

    // Caps Lock: the keyboard's own light, read again after every key
    property var lamps: ({})          // path → is it on
    readonly property bool caps: Object.values(lamps).indexOf(true) >= 0
    function readLamp(path) {
        const x = new XMLHttpRequest()
        x.onreadystatechange = () => {
            if (x.readyState !== XMLHttpRequest.DONE || !x.responseText) return
            const on = x.responseText.trim() !== "0"
            if (scene.lamps[path] !== on) scene.lamps = Object.assign({}, scene.lamps, { [path]: on })
        }
        try { x.open("GET", "file://" + path); x.send() } catch (e) {}
    }
    Timer { id: capsLook; interval: 60; onTriggered: Object.keys(scene.lamps).forEach(scene.readLamp) }

    // a character typed while a link has the keys belongs to the password, never to the link
    function typeIn(event) {
        if (event.text.length !== 1 || event.text <= " " || event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return
        field.forceActiveFocus()
        if (field.readOnly) return
        if (failed) face.clear()
        field.insert(field.cursorPosition, event.text)
        wave()
        event.accepted = true
    }
    // after the boot splash everything waits for the first frame on the monitor and for KWin's curtain, which fades from
    // the splash's own picture into this one (kwin/curtain, FADE)
    SequentialAnimation {
        id: entrance
        // `settle`: the monitor is dark for a while after its mode or HDR changed, and would miss it all
        PauseAnimation { duration: scene.splash && scene.face.ms(200) > 0 ? scene.face.ms(200) + (scene.splash.settle || 0) : 0 }
        ParallelAnimation {
            NumberAnimation { target: from; property: "go"; to: 1; duration: scene.splash ? scene.face.ms(680) : 0; easing.type: Easing.InOutCubic }
            SequentialAnimation {
                PauseAnimation { duration: scene.splash ? scene.face.ms(300) : 0 }
                ScriptAction { script: scene.entered = true }
            }
        }
        // the line under it comes up meanwhile and is the same; a plate has none, so there this one goes out
        PauseAnimation { duration: scene.splash && !scene.onPlate ? scene.face.ms(220) : 0 }
        NumberAnimation { target: from; property: "opacity"; to: 0; duration: scene.splash && scene.onPlate ? scene.face.ms(170) : 0 }
    }
    NumberAnimation { id: cutShort; target: from; property: "opacity"; to: 0; duration: scene.face.ms(100) }
    Connections {
        target: scene.splash && !entrance.running && !scene.entered ? scene.Window.window : null
        function onFrameSwapped() { if (!scene.entered) entrance.start() }
    }
    Timer { interval: 600; running: Boolean(scene.splash); onTriggered: if (!scene.entered) entrance.start() }   // whatever happens to that frame

    // --- waves: a key, a check, a refusal --------------------------------------------------------------------------
    // always from the middle of the line: where a wave starts must not tell which key was pressed
    property int nextRing: 0
    function wave() {
        if (plain || face.ms(700) === 0) return
        [ring0, ring1, ring2, ring3][nextRing].restart()
        nextRing = (nextRing + 1) % 4
    }
    component Ring: NumberAnimation {
        property real at: 0
        target: this; property: "at"; from: 0; to: 1; duration: scene.face.ms(800); easing.type: Easing.OutQuad
    }
    Ring { id: ring0 } Ring { id: ring1 } Ring { id: ring2 } Ring { id: ring3 }
    Timer { interval: 420; repeat: true; triggeredOnStart: true; running: Boolean(scene.face.waiting); onTriggered: scene.wave() }
    readonly property bool failed: Boolean(face.failed)
    onFailedChanged: if (failed) { shake.restart(); wave() }
    SequentialAnimation {
        id: shake
        property real at: 0
        NumberAnimation { target: shake; property: "at"; to: 1; duration: scene.face.ms(60); easing.type: Easing.OutQuad }
        NumberAnimation { target: shake; property: "at"; to: -0.8; duration: scene.face.ms(80); easing.type: Easing.InOutQuad }
        NumberAnimation { target: shake; property: "at"; to: 0.5; duration: scene.face.ms(80); easing.type: Easing.InOutQuad }
        NumberAnimation { target: shake; property: "at"; to: 0; duration: scene.face.ms(110); easing.type: Easing.OutQuad }
    }

    // --- the ground --------------------------------------------------------------------------------------------------
    readonly property string pictureUrl: picture === "" || picture.startsWith("file://") ? picture : "file://" + picture
    readonly property real shade: face.opt("shade", 40) / 100
    Rectangle { anchors.fill: parent; color: scene.bg }
    Image {
        id: ground
        anchors.fill: parent; fillMode: Image.PreserveAspectCrop; asynchronous: true
        source: scene.pictureUrl
        sourceSize: Qt.size(scene.width, scene.height)
        opacity: status === Image.Ready && scene.entered ? 1 - scene.shade : 0
        Behavior on opacity { NumberAnimation { duration: scene.face.ms(600); easing.type: Easing.OutCubic } }
    }

    // whole device pixels per dot, 144 dots from top to bottom
    readonly property real dpr: Screen.devicePixelRatio || 1
    readonly property real cell: Math.max(4, Math.round(height * dpr / 144)) / dpr
    readonly property int cols: 2 * Math.ceil(width / cell / 2)
    readonly property int rows: 2 * Math.ceil(height / cell / 2)
    Item {   // the picture as the waves see it
        id: artPage
        width: scene.cols * 2; height: scene.rows * 2
        Image {
            anchors.fill: parent; fillMode: Image.PreserveAspectCrop; asynchronous: true
            source: scene.plain ? "" : scene.pictureUrl
            sourceSize: Qt.size(artPage.width, artPage.height)
        }
    }
    ShaderEffect {
        id: sheet
        visible: !scene.plain && rings.x + rings.y + rings.z + rings.w > 0
        width: scene.cols * scene.cell; height: scene.rows * scene.cell
        x: (scene.width - width) / 2; y: (scene.height - height) / 2
        fragmentShader: "wave.frag.qsb"
        property var art: ShaderEffectSource { sourceItem: artPage; hideSource: true; smooth: false; textureSize: Qt.size(artPage.width, artPage.height) }
        property real cell: scene.cell
        property size area: Qt.size(width, height)
        property point origin: Qt.point(entry.x + entry.width / 2 - x, entry.y + lineAt.y - y)
        property vector4d rings: Qt.vector4d(ring0.at % 1, ring1.at % 1, ring2.at % 1, ring3.at % 1)
        property color ink: scene.ink
        property real light: ground.status === Image.Ready ? 1 - scene.shade : 0
    }

    // the plate under the password line, when there is one (`field` = glass). Only this window's own picture is behind it.
    // Without a picture or without shaders it is a plain light one.
    readonly property bool onPlate: solid || face.opt("field", "line") === "glass"
    Item {
        id: behind
        width: Math.ceil(scene.width / 4); height: Math.ceil(scene.height / 4)
        Rectangle { anchors.fill: parent; color: scene.bg }
        Image {
            opacity: ground.opacity
            anchors.fill: parent; fillMode: Image.PreserveAspectCrop; asynchronous: true
            source: scene.onPlate && !scene.solid && !scene.plain ? scene.pictureUrl : ""
            sourceSize: Qt.size(behind.width, behind.height)
        }
    }
    readonly property int padding: onPlate ? Math.round(22 * u) : 0

    // --- everything one reads -------------------------------------------------------------------------------------------
    component Label: Text {
        color: scene.dim
        font { family: scene.face.opt("capitals", true) ? scene.face.fontMono : scene.face.fontUi; pixelSize: Math.round(16 * scene.t); weight: Font.Medium; capitalization: scene.face.opt("capitals", true) ? Font.AllUppercase : Font.MixedCase; letterSpacing: scene.face.opt("capitals", true) ? 1.4 : 0 }
    }
    // where the keyboard is: four brackets outside the part (Kvarts.Controls has them as Corners, not at hand here)
    component Brackets: Item {
        id: marks
        anchors.fill: parent; anchors.margins: -Math.round(8 * scene.u)
        Repeater {
            model: 4
            Item {
                required property int index
                readonly property bool atRight: index % 2 === 1
                readonly property bool low: index > 1
                x: atRight ? marks.width - width : 0; y: low ? marks.height - height : 0
                width: Math.round(8 * scene.u); height: width
                Rectangle { width: parent.width; height: 2; y: parent.low ? parent.height - 2 : 0; color: scene.ink }
                Rectangle { width: 2; height: parent.height; x: parent.atRight ? parent.width - 2 : 0; color: scene.ink }
            }
        }
    }
    // words that can be clicked, or reached with Tab and pressed with Enter or Space. `live: false`: just words
    component Link: Label {
        id: link
        property bool live: true
        signal clicked()
        textFormat: Text.PlainText
        color: live && (area.containsMouse || activeFocus) ? scene.ink : scene.dim
        Behavior on color { ColorAnimation { duration: scene.face.ms(90) } }
        activeFocusOnTab: live
        Accessible.role: live ? Accessible.Button : Accessible.StaticText
        Accessible.name: text
        Accessible.onPressAction: if (live) link.clicked()
        Keys.onReturnPressed: link.clicked()
        Keys.onEnterPressed: link.clicked()
        Keys.onSpacePressed: link.clicked()
        Keys.onPressed: event => scene.typeIn(event)
        Brackets { visible: link.activeFocus }
        MouseArea { id: area; enabled: link.live; anchors.fill: parent; anchors.margins: -10; hoverEnabled: true; cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor; onClicked: link.clicked() }
    }
    component Corner: Row {
        property alias links: list.model
        spacing: Math.round(32 * scene.u); y: scene.height - scene.edge - height
        Repeater {
            id: list
            Link {
                required property var modelData
                text: modelData.text
                onClicked: modelData.choices ? choices.open(this, modelData.choices, modelData.chosen, modelData.pick) : modelData.run()
            }
        }
    }
    component Digits: Text {
        color: scene.clockInk
        font { family: scene.face.fontUi; weight: Font.DemiBold; features: ({ "tnum": 1 }) }
    }
    component Digit: Item {
        id: digit
        property string text: ""
        property string old: ""
        property string shown: ""
        property real turn: 1
        width: now.width; height: now.height
        onTextChanged: { old = shown; shown = text; if (scene.entered && old !== "") push.restart() }
        NumberAnimation { id: push; target: digit; property: "turn"; from: 0; to: 1; duration: scene.face.ms(420); easing.type: Easing.InOutCubic }
        Digits { id: now; text: digit.shown; font.pixelSize: Math.max(1, clock.size); opacity: digit.turn * 2 - 1; y: (1 - digit.turn) * clock.size * 0.25 }
        Digits { visible: digit.turn < 1; text: digit.old; font.pixelSize: now.font.pixelSize; opacity: 1 - digit.turn * 2; y: -digit.turn * clock.size * 0.25 }
    }
    Loader {
        id: from
        property real go: 0
        anchors.fill: parent
        active: Boolean(scene.splash) && opacity > 0
        sourceComponent: FromSplash {
            splash: scene.splash; go: from.go; ink: scene.ink
            line: Qt.rect(entry.x, entry.y + lineAt.y, entry.width, lineAt.height)
        }
    }
    MouseArea { anchors.fill: parent; onClicked: field.forceActiveFocus() }
    Keys.onEscapePressed: field.forceActiveFocus()   // from any link, back to the password

    Item {
        id: words
        anchors.fill: parent
        opacity: scene.entered && !scene.face.leaving ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: scene.face.ms(scene.face.leaving ? 170 : scene.hurried ? 100 : scene.splash ? 380 : 600); easing.type: Easing.OutCubic } }

        // "20:48:07" → 20:48 and a small 07. A digit that changes is pushed up by the next one; the seconds just change
        Item {
            id: clock
            visible: scene.clockOn
            readonly property string time: Qt.formatTime(scene.face.now, scene.face.opt("clock_format", "HH:mm"))
            readonly property var parts: time.match(/^(\d+\D\d+)\W?(.*)$/) || ["", time, ""]
            readonly property real room: scene.width * (scene.side === "center" ? 0.86 : 0.5)
            readonly property real size: scene.height * Math.max(10, Math.min(50, scene.face.opt("clock_height", 20))) / 100 / 0.7
            scale: Math.min(1, room / Math.max(1, width + (scene.side === "center" ? tail.width : 0)))
            transformOrigin: scene.side === "left" ? Item.Left : scene.side === "right" ? Item.Right : Item.Center
            width: scene.stacked ? Math.max(line.width, under.width) : line.width; height: line.height + (scene.stacked ? size * 0.84 : 0)
            x: scene.side === "left" ? scene.edge : scene.side === "right" ? scene.width - scene.edge - width : (scene.width - width + (scene.stacked ? 0 : tail.width)) / 2   // the hours and minutes stand in the middle
            y: Math.round(scene.height * (scene.stacked ? 0.42 : 0.4) - height / 2)
            Row {
                id: line
                Repeater { model: scene.stacked ? 2 : clock.parts[1].length; Digit { required property int index; text: (scene.stacked ? clock.pair(0) : clock.parts[1])[index] || "" } }
                Digits {
                    id: tail
                    visible: !scene.stacked
                    text: scene.stacked ? "" : clock.parts[2]; leftPadding: text === "" ? 0 : clock.size * 0.08
                    color: scene.dim
                    font.pixelSize: Math.max(1, clock.size * 0.3)
                    y: capTop(clock.size) - capTop(font.pixelSize)
                    FontMetrics { id: tall; font.family: scene.face.fontUi; font.pixelSize: 100 }
                    function capTop(size) { return (tall.ascent - 70) * size / 100 }   // digits are 0.7 of the font size tall
                }
            }
            function pair(i) { return (parts[1].split(/\D/)[i] || "").padStart(2, "0") }
            Row {
                id: under
                visible: scene.stacked; y: clock.size * 0.84
                Repeater { model: scene.stacked ? 2 : 0; Digit { required property int index; text: clock.pair(1)[index] || "" } }
            }
        }

        Text {
            visible: !scene.ruler && scene.face.opt("date", true)
            anchors.horizontalCenter: clock.horizontalCenter; y: Math.round(scene.height * 0.085)
            text: { const s = Qt.locale().toString(scene.face.now, "dddd, d MMMM"); return s.charAt(0).toUpperCase() + s.slice(1) }
            color: scene.ink; font { family: scene.face.fontUi; pixelSize: Math.round(26 * scene.t); weight: Font.Medium }
        }
        // the day as a ruler, the mark stands at now
        Item {
            id: day
            visible: scene.ruler && (scene.clockOn || scene.face.opt("date", true))
            x: scene.edge; y: scene.edge; width: scene.width - 2 * scene.edge; height: 40 * scene.u
            readonly property real now: (scene.face.now.getHours() * 60 + scene.face.now.getMinutes()) / 1440
            Repeater {
                model: 97
                Rectangle {
                    required property int index
                    x: Math.round(index * (day.width - 1) / 96); width: 1
                    height: Math.round((index % 12 === 0 ? 14 : index % 4 === 0 ? 9 : 5) * scene.u)
                    color: index / 96 <= day.now ? scene.dim : scene.line
                }
            }
            Rectangle {
                id: hand
                x: Math.round(day.now * (day.width - width)); width: Math.max(2, Math.round(3 * scene.u)); height: Math.round(24 * scene.u); color: scene.ink
                Behavior on x { enabled: scene.entered; NumberAnimation { duration: scene.face.ms(210); easing.type: Easing.OutCubic } }
            }
            Label {
                visible: scene.face.opt("date", true)
                y: Math.round(32 * scene.u); color: scene.ink
                x: Math.round(Math.max(0, Math.min(day.width - width, hand.x + hand.width / 2 - width / 2)))
                text: Qt.locale().toString(scene.face.now, "dddd, d MMMM")
            }
        }

        Item {
            id: entry
            // the splash's line comes down through this place: the words wait until it lies where it belongs
            readonly property bool free: !scene.splash || !scene.splash.progress || scene.hurried || from.go > 0.97
            opacity: free ? 1 : 0
            Behavior on opacity { NumberAnimation { duration: scene.face.ms(scene.hurried ? 100 : 200); easing.type: Easing.OutCubic } }
            width: Math.min(scene.width - 2 * scene.edge, Math.round(440 * scene.u)); height: Math.round(120 * scene.u)
            y: Math.round(scene.height * 0.79)
            x: Math.round((scene.side === "left" ? scene.edge : scene.side === "right" ? scene.width - width - scene.edge : (scene.width - width) / 2) + shake.at * 14)
            Item {
                id: slab
                visible: scene.onPlate
                x: field.x - scene.padding; y: field.y; width: field.width + 2 * scene.padding; height: field.height
                readonly property bool clear: visible && !scene.solid && !scene.plain && ground.status === Image.Ready && lens.status !== ShaderEffect.Error
                Rectangle {
                    anchors.fill: parent; radius: height / 2; visible: !slab.clear
                    color: scene.solid && scene.tones ? scene.tones.plate : scene.picture === "" ? Qt.rgba(scene.ink.r, scene.ink.g, scene.ink.b, 0.12) : Qt.rgba(scene.bg.r, scene.bg.g, scene.bg.b, 0.55)
                    border { width: scene.solid ? 0 : 1; color: Qt.rgba(scene.ink.r, scene.ink.g, scene.ink.b, 0.24) }
                }
                ShaderEffect {
                    id: lens
                    anchors.fill: parent; visible: slab.clear
                    // the values of the liquid cards; what they mean is written in the shader
                    fragmentShader: scene.onPlate && !scene.solid ? "glass.frag.qsb" : ""
                    property var art: ShaderEffectSource { sourceItem: behind; hideSource: true; textureSize: Qt.size(behind.width, behind.height) }
                    property size size: Qt.size(width, height)
                    property point at: Qt.point((entry.x + slab.x) / 4, (entry.y + slab.y) / 4)
                    property size area: Qt.size(scene.width / 4, scene.height / 4)
                    property real ratio: 0.25
                    property real radius: height / 2
                    property real blur: 6 * scene.u
                    property real edge: height * 0.45
                    property real refraction: 0.8
                    property real rim: 0.8
                    property real dim: 0.4
                    property real saturation: 1.5
                    property real cut: 0
                    property real ramp: 0     // a capsule has the same shape either way
                    property real adapt: 1
                    property real spill: 0.5
                }
                Rectangle {   // a refusal is seen on the edge, as it is on the line
                    anchors.fill: parent; radius: height / 2; color: "transparent"; visible: scene.failed
                    border { width: 2; color: scene.face.red }
                }
            }
            // the name: a press offers the other accounts and a field for a name that is not listed
            Text {
                id: who
                readonly property bool live: Boolean(scene.face.users)
                function press() {
                    const names = scene.face.users
                    choices.open(who, names.concat([scene.face.words.other]), names.indexOf(scene.face.user), i => {
                        if (i < names.length) scene.face.selectUser(i)
                        else scene.naming = true
                    })
                }
                text: scene.face.user || " "; color: scene.ink; textFormat: Text.PlainText
                width: Math.min(implicitWidth, parent.width * 0.6); elide: Text.ElideRight
                opacity: scene.naming ? 0 : 1
                font { family: scene.face.fontUi; pixelSize: Math.round(22 * scene.t); weight: Font.DemiBold }
                activeFocusOnTab: live && !scene.naming
                Accessible.role: live ? Accessible.Button : Accessible.StaticText
                Accessible.name: text
                Keys.onReturnPressed: if (live) press()
                Keys.onEnterPressed: if (live) press()
                Keys.onSpacePressed: if (live) press()
                Keys.onPressed: event => scene.typeIn(event)
                Brackets { visible: who.activeFocus }
                MouseArea { anchors.fill: parent; enabled: who.live && !scene.naming; cursorShape: enabled ? Qt.PointingHandCursor : Qt.ArrowCursor; onClicked: who.press() }
            }
            TextInput {
                id: namer
                visible: scene.naming
                anchors { left: parent.left; baseline: who.baseline }
                width: parent.width * 0.6; clip: true
                color: scene.ink; font: who.font
                activeFocusOnTab: true
                Accessible.name: scene.face.words.name
                function done() {
                    const name = text.trim()
                    text = ""
                    if (name !== "") scene.face.otherUser(name)
                    scene.naming = scene.face.user === ""
                }
                onVisibleChanged: if (visible) forceActiveFocus()
                onAccepted: { done(); field.forceActiveFocus() }
                onActiveFocusChanged: if (!activeFocus && scene.naming) done()
                Keys.onEscapePressed: { text = ""; scene.naming = scene.face.user === ""; field.forceActiveFocus() }
                Text {
                    visible: namer.text === ""; text: scene.face.words.name; color: scene.dim
                    font: namer.font
                }
            }
            // a password typed on the wrong layout looks like a wrong password: always say which one is on
            Row {
                anchors { right: parent.right; top: who.top; topMargin: Math.round(who.baselineOffset - layoutName.baselineOffset) }
                spacing: Math.round(20 * scene.u)
                Label { visible: scene.caps; text: scene.face.words.caps; color: scene.ink; textFormat: Text.PlainText }
                Link {
                    id: layoutName
                    live: Boolean(scene.face.nextLayout)
                    text: scene.face.layout || ""
                    onClicked: if (live) scene.face.nextLayout()
                }
            }
            TextInput {
                id: field
                anchors { left: parent.left; right: parent.right; top: who.bottom; topMargin: Math.round((scene.onPlate ? 12 : 6) * scene.u)
                          leftMargin: scene.padding; rightMargin: scene.padding }
                height: Math.round(44 * scene.u); clip: true; focus: true
                activeFocusOnTab: true
                Accessible.name: scene.face.words.password
                Keys.onPressed: capsLook.restart()
                Keys.onReleased: capsLook.restart()
                echoMode: TextInput.Password; readOnly: Boolean(scene.face.waiting)
                color: "transparent"; selectionColor: "transparent"; selectedTextColor: "transparent"
                font { family: scene.face.fontUi; pixelSize: 15 }
                cursorDelegate: Item {}
                onTextEdited: { if (scene.failed) scene.face.clear(); scene.wave() }
                onTextChanged: {
                    if (text !== "") scene.hurry()
                    while (secret.count < text.length) secret.insert(Math.max(0, Math.min(secret.count, cursorPosition - 1)), {})
                    if (secret.count > text.length) secret.remove(text.length, secret.count - text.length)
                }
                // what was typed is handed over once and not kept in the field
                onAccepted: {
                    if (scene.face.users && scene.face.user === "") { scene.naming = true; return }   // no name yet: the password waits
                    scene.face.submit(text); text = ""
                }
                Keys.onEscapePressed: { text = ""; scene.face.clear() }
                ListModel { id: secret }
                readonly property int step: Math.round(20 * scene.u)
                readonly property real shift: Math.min(0, width - cursorPosition * step - 4)
                Row {
                    x: field.shift; anchors.verticalCenter: parent.verticalCenter
                    Repeater {
                        model: secret
                        Item {
                            width: field.step; height: field.step
                            Rectangle {
                                anchors.verticalCenter: parent.verticalCenter
                                width: Math.round(13 * scene.u); height: width; radius: width / 2; color: scene.ink
                                NumberAnimation on scale { from: 0; to: 1; duration: scene.face.ms(170); easing.type: Easing.OutBack; easing.overshoot: 2.5 }
                            }
                        }
                    }
                }
                Rectangle {   // stands still: a blinking one would redraw the whole screen all night
                    visible: field.activeFocus && !field.readOnly && field.text !== ""
                    x: field.shift + field.cursorPosition * field.step; anchors.verticalCenter: parent.verticalCenter
                    width: 2; height: Math.round(20 * scene.u); color: scene.ink
                }
                Text {
                    visible: field.text === ""; anchors.verticalCenter: parent.verticalCenter
                    text: scene.face.waiting ? scene.face.words.checking : scene.face.words.password
                    color: scene.dim; font { family: scene.face.fontUi; pixelSize: Math.round(17 * scene.t) }
                }
            }
            Rectangle {
                id: lineAt
                opacity: scene.onPlate ? 0 : 1
                anchors.top: field.bottom; width: parent.width; height: Math.max(2, Math.round(2 * scene.u)); color: scene.line
                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter; height: parent.height
                    width: scene.entered ? parent.width : 0
                    color: scene.failed ? scene.face.red : scene.ink
                    Behavior on width { enabled: !scene.splash; NumberAnimation { duration: scene.face.ms(900); easing.type: Easing.OutCubic } }
                    Behavior on color { ColorAnimation { duration: scene.face.ms(170) } }
                }
            }
            Text {
                anchors { top: lineAt.bottom; topMargin: Math.round(10 * scene.u) }
                width: parent.width; wrapMode: Text.WordWrap
                // what the system itself said comes first: "Wrong password" would hide a locked account
                text: scene.face.info || (scene.failed ? scene.face.words.wrong : "")
                textFormat: Text.PlainText
                color: scene.failed ? scene.face.red : scene.dim
                font { family: scene.face.fontUi; pixelSize: Math.round(16 * scene.t) }
            }
        }

        Corner { x: scene.edge; links: scene.face.left || [] }
        Corner { x: scene.width - scene.edge - width; links: scene.face.right || [] }
    }

    // a name typed by hand; it is asked for at once when there is no account to show
    property bool naming: false
    Binding { target: scene; property: "naming"; value: true; when: Boolean(scene.face.users) && scene.face.user === ""; restoreMode: Binding.RestoreNone }

    // --- a list to choose from: accounts, sessions. It opens above what was pressed -------------------------------------
    Item {
        id: choices
        anchors.fill: parent
        visible: items.length > 0
        property var items: []
        property int chosen: -1
        property var pick: null
        property Item from: null
        function open(at, list, now, then) {
            from = at; chosen = now; pick = then; items = list
            const p = at.mapToItem(choices, 0, 0)
            plate.x = Qt.binding(() => Math.round(Math.max(scene.edge, Math.min(choices.width - scene.edge - plate.width, p.x))))
            plate.y = Qt.binding(() => Math.round(Math.max(scene.edge, p.y - plate.height - 14 * scene.u)))
            const row = rows.itemAt(Math.max(0, now))
            if (row) row.forceActiveFocus()
        }
        function close() {
            items = []
            if (from) from.forceActiveFocus()
        }
        function take(i) {
            const then = pick
            items = []
            field.forceActiveFocus()   // before the pick: the corner's links are made anew by it
            then(i)
        }
        MouseArea { anchors.fill: parent; onClicked: choices.close() }
        Item {
            id: plate
            readonly property real cut: Math.round(10 * scene.u)
            readonly property real pad: Math.round(6 * scene.u)
            readonly property real wide: {
                let most = Math.round(240 * scene.t)
                for (let i = 0; i < rows.count; i++) most = Math.max(most, rows.itemAt(i) ? rows.itemAt(i).implicitWidth : 0)
                return most
            }
            width: wide + 2 * pad; height: list.height + 2 * pad
            Shape {
                anchors.fill: parent
                ShapePath {
                    fillColor: scene.bg; strokeColor: scene.line; strokeWidth: 1
                    startX: plate.cut; startY: 0
                    PathLine { x: plate.width; y: 0 }
                    PathLine { x: plate.width; y: plate.height - plate.cut }
                    PathLine { x: plate.width - plate.cut; y: plate.height }
                    PathLine { x: 0; y: plate.height }
                    PathLine { x: 0; y: plate.cut }
                    PathLine { x: plate.cut; y: 0 }
                }
            }
            MouseArea { anchors.fill: parent }   // a click on the plate itself keeps it open
            Column {
                id: list
                x: plate.pad; y: plate.pad
                Repeater {
                    id: rows
                    model: choices.items
                    Item {
                        id: row
                        required property int index
                        required property string modelData
                        implicitWidth: words_.implicitWidth + Math.round(64 * scene.u)
                        width: plate.wide; height: Math.round(40 * scene.t)
                        Accessible.role: Accessible.ListItem
                        Accessible.name: modelData
                        Accessible.selected: index === choices.chosen
                        Accessible.onPressAction: choices.take(index)
                        function move(by) { rows.itemAt((index + by + rows.count) % rows.count).forceActiveFocus() }
                        Keys.onUpPressed: move(-1)
                        Keys.onDownPressed: move(1)
                        Keys.onTabPressed: move(1)
                        Keys.onBacktabPressed: move(-1)
                        Keys.onReturnPressed: choices.take(index)
                        Keys.onEnterPressed: choices.take(index)
                        Keys.onSpacePressed: choices.take(index)
                        Keys.onEscapePressed: choices.close()
                        Rectangle {
                            anchors.fill: parent; visible: row.activeFocus
                            color: Qt.rgba(scene.ink.r, scene.ink.g, scene.ink.b, 0.1); border { color: scene.ink; width: 2 }     // own: the mark of the keyboard
                        }
                        Text {
                            id: words_
                            x: Math.round(14 * scene.u); anchors.verticalCenter: parent.verticalCenter
                            text: row.modelData; textFormat: Text.PlainText; color: scene.ink
                            font { family: scene.face.fontUi; pixelSize: Math.round(17 * scene.t) }
                        }
                        Text {
                            visible: row.index === choices.chosen
                            anchors { right: parent.right; rightMargin: Math.round(14 * scene.u); verticalCenter: parent.verticalCenter }
                            text: "✓"; color: scene.ink; font.pixelSize: Math.round(17 * scene.t)
                        }
                        MouseArea { anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onEntered: row.forceActiveFocus(); onClicked: choices.take(row.index) }
                    }
                }
            }
        }
    }
}
