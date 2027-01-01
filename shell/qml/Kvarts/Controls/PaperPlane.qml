import QtQuick

// One picture gives way to another: the old one is a sheet of paper that folds itself into a plane and flies off the screen.
// Used like PictureChange (from, to, progress, seed), and like it kept only while the change runs.
//     PaperPlane { anchors.fill: parent; from: oldItem; to: newItem; progress: p }
//
// The folding is worked out here, once per frame: every crease runs through the nose, so half of the sheet is a row of
// sectors with hinges between them. The shader (paperplane.frag) gets one matrix per sector and only looks up which piece
// of paper a pixel sees. Lengths are in short sides of the screen; the nose is at the end of the long axis.
ShaderEffect {
    id: fx
    required property Item from
    required property Item to
    property real progress: 0
    property real seed: 0          // 0..1: which way it flies, and how steeply
    readonly property bool upright: height > width
    readonly property real ratio: Math.max(width, height) / Math.max(1, Math.min(width, height))
    readonly property size size: Qt.size(width, height)
    readonly property real tall: upright ? 1 : 0
    readonly property real mirror: seed < 0.5 ? -1 : 1
    readonly property var paper: fold(Math.max(0, Math.min(1, progress)))
    readonly property matrix4x4 f0: paper.m[0]
    readonly property matrix4x4 f1: paper.m[1]
    readonly property matrix4x4 f2: paper.m[2]
    readonly property matrix4x4 f3: paper.m[3]
    readonly property matrix4x4 f4: paper.m[4]
    readonly property matrix4x4 f5: paper.m[5]
    readonly property matrix4x4 f6: paper.m[6]
    readonly property matrix4x4 f7: paper.m[7]
    readonly property vector4d shade: paper.shade       // the shadow: where it falls, how soft and how dark it is
    // the sheets do not change any more: taken once
    property bool stillTo: false
    property var oldPic: ShaderEffectSource { sourceItem: fx.from; hideSource: true; live: false }
    property var newPic: ShaderEffectSource { sourceItem: fx.to; hideSource: true; live: !fx.stillTo }
    fragmentShader: Qt.resolvedUrl("paperplane.frag.qsb")

    // 0 → 1 between a and b, soft at both ends
    function part(p, a, b) { const t = Math.max(0, Math.min(1, (p - a) / (b - a))); return t * t * (3 - 2 * t) }
    // the vector turned about an axis of length 1
    function turned(v, axis, a) {
        const c = Math.cos(a)
        return v.times(c).plus(axis.crossProduct(v).times(Math.sin(a))).plus(axis.times(axis.dotProduct(v) * (1 - c)))
    }
    function fold(p) {
        const deg = Math.PI / 180, eye = Qt.vector3d(0, 0, 2.6)
        const X = Qt.vector3d(1, 0, 0), Y = Qt.vector3d(0, 1, 0), Z = Qt.vector3d(0, 0, 1)
        const corners = 177 * deg * part(p, 0.02, 0.24)     // not quite flat, so that no two layers lie in one plane
        const edges = 176 * deg * part(p, 0.2, 0.42)
        const wings = part(p, 0.4, 0.58)
        const f = Math.max(0, (p - 0.52) / 0.47)            // the flight
        const scale = 1 - 0.3 * part(p, 0, 0.3) - 0.3 * part(p, 0.24, 0.6) - 0.08 * Math.min(1, f)

        // how the whole of it lies: x to the nose, y down the screen, z to the eye
        const roll = 46 * deg * part(p, 0.36, 0.62) + 10 * deg * Math.sin(Math.min(1, f) * Math.PI * 1.5)
        const yaw = 14 * deg * part(p, 0.4, 0.66)
        const climb = deg * (-10 * part(p, 0.36, 0.56) + 12 * part(p, 0.52, 0.66) - (24 + 12 * seed) * part(p, 0.62, 0.86))
        const lie = v => turned(turned(turned(v, X, roll), Y, yaw), Z, climb).times(scale)
        // it draws back a little, then shoots away; the end is past the edge by the length of the plane
        const far = ratio / 2 + ratio * scale * 0.65 + 0.05
        const place = Qt.vector3d(far * f * f * (2.3 * f - 1.3), 0.07 * Math.sin(Math.min(1, f * 1.6) * Math.PI) - (0.4 + 0.15 * seed) * f * f * f, 0)
        const middle = 0.12 * ratio * part(p, 0.2, 0.55)     // the folded paper is heavier at the nose: it turns about that
        const nose = place.plus(lie(Qt.vector3d(ratio / 2 - middle, 0, 0))).plus(X.times(middle * (1 - part(p, 0.52, 0.8))))
        const back = eye.minus(nose)
        const light = Qt.vector3d(-0.35, -0.6, 0.72)

        // [where the sector ends, the hinge before it]: first the sheet, then, with everything folded in, the plane. The two
        // layers left out of the plane are between the others and cannot be seen
        const keel = 6, down = 82 * deg * wings, up = down + 7 * deg * wings
        const sectors = p < 0.42 ? [[22.5, 0], [45, edges], [67.5, corners], [90, -edges]]
                                 : [[keel, -down], [22.5, up], [45 - keel, edges], [45, -up]]
        const m = []
        for (const side of [1, -1]) {
            let e1 = Qt.vector3d(-1, 0, 0), e2 = Qt.vector3d(0, side, 0), lo = 0
            for (const [hi, hinge] of sectors) {
                if (hinge !== 0) {
                    const axis = e1.times(Math.cos(lo * deg)).plus(e2.times(Math.sin(lo * deg)))
                    e1 = turned(e1, axis, -side * hinge)
                    e2 = turned(e2, axis, -side * hinge)
                }
                const a = lie(e1), b = lie(e2)
                let n = a.crossProduct(b).normalized().times(-side)      // out of the back of the picture's side is -n
                const front = n.dotProduct(back) > 0
                if (!front) n = n.times(-1)
                // as bright as the wallpaper itself while it lies flat
                const lit = 1 + 0.55 * (n.dotProduct(light) - light.z)
                const inv = Qt.matrix4x4(a.x, b.x, back.x, 0, a.y, b.y, back.y, 0, a.z, b.z, back.z, 0, 0, 0, 0, 1)
                // seen exactly from the side there is nothing to see
                const w = Math.abs(inv.determinant()) < 1e-5 ? null : inv.inverted()
                m.push(w ? Qt.matrix4x4(w.m11, w.m12, w.m13, Math.cos(lo * deg), w.m21, w.m22, w.m23, Math.sin(lo * deg),
                                        w.m31, w.m32, w.m33, Math.cos(hi * deg), lit, side, front ? 1 : 0, Math.sin(hi * deg))
                         : Qt.matrix4x4(0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0))
                lo = hi
            }
        }
        const lift = part(p, 0, 0.6)
        return { m: m, shade: Qt.vector4d(0.05 * lift, 0.11 * lift, 0.01 + 0.07 * lift, 0.34 * part(p, 0, 0.12) * (1 - part(p, 0.88, 0.98))) }
    }
}
