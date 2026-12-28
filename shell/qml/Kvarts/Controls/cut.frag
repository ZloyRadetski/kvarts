#version 440
// A box with its corners cut at 45 degrees, a fill and a line of even thickness.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float lineWidth;
    vec2 box;
    vec4 cuts;      // top left, top right, bottom left, bottom right
    vec4 fill;
    vec4 line;
    float hole;     // 1: the fill lies outside the shape, in the corners of its box
    float bow;      // 1: the corners are round
    float lineFrom; // the part of the line that is drawn, 0..1 clockwise from the middle of the top side
    float lineTo;
    float ramp;     // > 0: round corners are continuous, see `cornered`
};
// ---- corner shape: the same text in kwin/glass/liquid.h, glass.frag, lens.frag, cut.frag and glow.frag (a test compares them)
// A box with round corners of radius `r`: `q` is how far a point lies past the two sides nearest to it (below zero inside
// of them), `least` half the shorter side of the box. Gives the distance to the edge, below zero inside.
// `ramp` > 0: the corner is continuous, as Apple's: it leaves the straight side up to 1.42 r from the end and its curvature
// grows from nothing (a superellipse), and at 45 degrees it passes where the arc does. Where there is no room for that it
// turns back into the arc, so capsules and circles stay what they are.
float cornered(vec2 q, float r, float least, float ramp)
{
    float far = ramp > 0.0 ? max(r, min(r * 1.4198, least)) : r;
    float deep = min(max(q.x, q.y) + far, 0.0);
    vec2 o = max(q + far, 0.0);
    if (far <= r) {
        return deep + length(o) - r;
    }
    float m = max(o.x, o.y);
    if (m <= 0.0) {
        return deep - far;
    }
    float power = -0.693147 / log(1.0 - 0.292893 * r / far); // 3 with all the room, 2 is the arc
    float len = m * pow(pow(o.x / m, power) + pow(o.y / m, power), 1.0 / power);
    // the length grows unlike the distance does between the sides: undone towards the edge, where a line is drawn
    float steep = length(pow(o / len, vec2(power - 1.0)));
    return (deep + len - far) / mix(1.0, steep, clamp(len / far, 0.0, 1.0));
}
// ---- end of corner shape
// how much of the line is drawn at this pixel, 0..1; `a` and `b` are its distances to the sides, `c` how far the corners
// reach along them and `l` how long their curves are
float along(vec2 a, vec2 b, vec4 c, vec4 l) {
    float w = a.x + b.x, h = a.y + b.y;
    float s1 = w * 0.5 - c.y, s2 = s1 + l.y, s3 = s2 + h - c.y - c.w, s4 = s3 + l.w;
    float s5 = s4 + w - c.w - c.z, s6 = s5 + l.z, s7 = s6 + h - c.z - c.x, s8 = s7 + l.x;
    float all = s8 + w * 0.5 - c.x, s;
    if (b.x < c.y && a.y < c.y) s = s1 + l.y * (a.y + c.y - b.x) / (2.0 * c.y);
    else if (b.x < c.w && b.y < c.w) s = s3 + l.w * (b.x + c.w - b.y) / (2.0 * c.w);
    else if (a.x < c.z && b.y < c.z) s = s5 + l.z * (b.y + c.z - a.x) / (2.0 * c.z);
    else if (a.x < c.x && a.y < c.x) s = s7 + l.x * (a.x + c.x - a.y) / (2.0 * c.x);
    else {
        float m = min(min(a.x, b.x), min(a.y, b.y));
        if (m == a.y) s = b.x < a.x ? a.x - w * 0.5 : s8 + a.x - c.x;
        else if (m == b.x) s = s2 + a.y - c.y;
        else if (m == b.y) s = s4 + b.x - c.w;
        else s = s6 + b.y - c.z;
    }
    // a pixel of softness at both ends
    return clamp(s - lineFrom * all + 0.5, 0.0, 1.0) * clamp(lineTo * all - s + 0.5, 0.0, 1.0);
}
void main() {
    // the item reaches one unit beyond the box on every side: the box is moved onto whole pixels below
    vec2 p = qt_TexCoord0 * (box + 2.0) - 1.0;
    vec2 dx = dFdx(p), dy = dFdy(p);
    vec2 px = vec2(length(vec2(dx.x, dy.x)), length(vec2(dx.y, dy.y)));   // units in a pixel
    float straight = step(abs(dx.y) + abs(dy.x), 1e-4);
    // distances to the four sides in pixels, inwards
    vec2 a = p / px, b = (box - p) / px;
    float sy = dy.y < 0.0 ? -1.0 : 1.0;
    // where the sides are on the screen; each is rounded to the pixel grid
    vec2 f = gl_FragCoord.xy;
    vec2 near = vec2(f.x - a.x, f.y - sy * a.y), far = vec2(f.x + b.x, f.y + sy * b.y);
    a -= straight * vec2(floor(near.x + 0.48) - near.x, sy * (floor(near.y + 0.48) - near.y));
    b += straight * vec2(floor(far.x + 0.48) - far.x, sy * (floor(far.y + 0.48) - far.y));
    float unit = 1.0 / max(px.x, 1e-6);
    vec4 c = floor(cuts * unit + 0.48);
    float side = min(min(a.x, b.x), min(a.y, b.y));
    vec4 k = vec4(a.x + a.y, b.x + a.y, a.x + b.y, b.x + b.y) - c;
    vec4 none = step(c, vec4(0.0)) * 1e6;
    k += none;
    float slope = min(min(k.x, k.y), min(k.z, k.w)) * 0.70710678;
    float d = min(side, slope);
    float least = min(a.x + b.x, a.y + b.y) * 0.5;
    if (bow > 0.5) {
        // the nearest corner; its size is in the same place of `c`
        float r = a.x < b.x ? (a.y < b.y ? c.x : c.z) : (a.y < b.y ? c.y : c.w);
        vec2 q = vec2(r) - min(a, b);
        d = q.x > 0.0 && q.y > 0.0 ? r - length(q) : side;
        if (ramp > 0.0 && r > 0.0) d = -cornered(-min(a, b), r, least, ramp);
    }
    float w = lineWidth > 0.0 ? max(1.0, floor(lineWidth * unit + 0.48)) : 0.0;
    float outer = clamp(d + 0.5, 0.0, 1.0);
    float inner = clamp(d - w + 0.5, 0.0, 1.0);
    vec4 drawn = line;
    if (lineFrom > 0.0 || lineTo < 1.0) {
        // a continuous corner reaches further than its radius and is longer than the arc
        vec4 reach = bow > 0.5 && ramp > 0.0 ? max(c, min(c * 1.4198, vec4(least))) : c;
        drawn *= along(a, b, reach, c * (bow > 0.5 ? 1.57079633 : 1.41421356) + (reach - c) * 1.961);
    }
    // the line lies on the fill
    vec4 ink = drawn + fill * (1.0 - drawn.a);
    fragColor = mix(ink, fill, inner) * outer * qt_Opacity;
    if (w == 0.0) fragColor = fill * outer * qt_Opacity;
    if (hole > 0.5) {
        vec4 ring = w > 0.0 ? drawn * outer * (1.0 - inner) : vec4(0.0);
        fragColor = (ring + fill * (1.0 - outer) * clamp(side + 0.5, 0.0, 1.0)) * qt_Opacity;
    }
}
