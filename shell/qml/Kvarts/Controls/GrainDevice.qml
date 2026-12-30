import QtQuick
import Kvarts 1.0

// The portrait of a device in grain; its charge is the height up to which it is lit.
//     GrainDevice { width: 230; height: 220; grain: 7; kind: "audio-headphones"; charge: 0.72 }
// `kind`: the icon name Bluetooth gives a device; one that is not known is drawn as the Bluetooth sign. `on`: false leaves it dark.
Grain {
    id: root
    property string kind: ""
    property real charge: 1             // 0..1
    property bool on: true
    readonly property string what: /head|earbud/.test(kind) ? "headphones" : /mouse/.test(kind) ? "mouse" : /gam|joystick/.test(kind) ? "gamepad"
        : /keyboard/.test(kind) ? "keyboard" : /phone/.test(kind) ? "phone" : /audio|speaker/.test(kind) ? "speaker" : /computer|laptop/.test(kind) ? "computer" : "sign"
    level: on ? 0.08 + charge * 0.84 : 0
    of: what
    Behavior on level { enabled: Anim.on; NumberAnimation { duration: Anim.ms(500); easing.type: Easing.OutCubic } }
    cell: (x, y, w, h) => {
        const side = Math.min(w, h * 230 / 220), z = shape(what, (x - (w - side) / 2) / side, y / h)
        return z > 0 ? [grain * (0.3 + 0.24 * z), grain * 0.2, 1 - y / h] : null
    }

    // how bright the device is at a spot of its square, 0 = it is not there
    function shape(what, x, y) {
        const box = (a, b, c, d) => x > a && x < c && y > b && y < d
        const disc = (a, b, r) => Math.hypot(x - a, y - b) < r
        if (x < 0 || x > 1) return 0
        if (what === "headphones") {
            const r = Math.hypot(x - 0.5, y - 0.5)
            if (y < 0.52 && r < 0.42 && r > 0.33) return 0.7
            if (box(0.05, 0.5, 0.25, 0.9) && x + y > 0.62 && y - x < 0.78) return x > 0.18 ? 0.55 : 1
            if (box(0.75, 0.5, 0.95, 0.9) && 1 - x + y > 0.62 && y - (1 - x) < 0.78) return x < 0.82 ? 0.55 : 1
            return 0
        }
        if (what === "mouse") {
            if (Math.pow(Math.abs((x - 0.5) / 0.27), 2.6) + Math.pow(Math.abs((y - 0.5) / 0.45), 2.6) > 1) return 0
            if (Math.abs(x - 0.5) < 0.025 && y < 0.46 || Math.abs(y - 0.47) < 0.02) return 0
            return y < 0.46 ? 1 : 0.65
        }
        if (what === "gamepad") {
            if (disc(0.34, 0.44, 0.075) || disc(0.42, 0.56, 0.06) || disc(0.58, 0.56, 0.06) || disc(0.68, 0.42, 0.035) || disc(0.75, 0.35, 0.03)) return 0
            if (box(0.24, 0.26, 0.76, 0.62)) return 0.8
            if (disc(0.24, 0.46, 0.2) || disc(0.76, 0.46, 0.2)) return 1
            return disc(0.15, 0.66, 0.12) || disc(0.85, 0.66, 0.12) ? 0.75 : 0
        }
        if (what === "keyboard") {
            if (y < 0.28 || y > 0.74 || x < 0.02 || x > 0.98) return 0
            const row = (y - 0.28) / 0.115, col = (x - 0.02) / 0.08
            if (row % 1 < 0.2) return 0
            if (Math.floor(row) === 3 && Math.floor(col) > 3 && Math.floor(col) < 9) return 1
            return col % 1 < 0.24 ? 0 : 0.85
        }
        if (what === "phone") return !box(0.29, 0.05, 0.71, 0.95) ? 0 : box(0.34, 0.13, 0.66, 0.85) ? 0.45 : box(0.45, 0.88, 0.55, 0.92) ? 0 : 1
        if (what === "computer") return box(0.14, 0.18, 0.86, 0.68) ? box(0.19, 0.24, 0.81, 0.63) ? 0.45 : 1 : box(0.04, 0.72, 0.96, 0.8) ? 0.8 : 0
        if (what === "speaker") {
            if (!box(0.26, 0.05, 0.74, 0.95)) return 0
            const big = Math.hypot(x - 0.5, y - 0.64), small = Math.hypot(x - 0.5, y - 0.26)
            return big < 0.07 ? 1 : big < 0.18 ? 0.35 : small < 0.09 ? 0.35 : 0.9
        }
        // the Bluetooth sign: a stem and two folds to the right of it
        const near = (ax, ay, bx, by) => {
            const t = Math.max(0, Math.min(1, ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) * (bx - ax) + (by - ay) * (by - ay))))
            return Math.hypot(x - ax - t * (bx - ax), y - ay - t * (by - ay)) < 0.045
        }
        return near(0.5, 0.08, 0.5, 0.92) || near(0.5, 0.08, 0.72, 0.29) || near(0.72, 0.29, 0.28, 0.71) || near(0.28, 0.29, 0.72, 0.71) || near(0.72, 0.71, 0.5, 0.92) ? 0.9 : 0
    }
}
