#version 440
// The light of a press inside a plate of glass: soft around the pointer, brighter where it meets the edge.
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o glow.frag.qsb glow.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float reach;
    vec2 box;
    vec2 at;
    float cut;      // > 0: corners cut off and not round
    vec4 radii;     // top left, top right, bottom right, bottom left
    vec4 color;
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
void main() {
    vec2 p = qt_TexCoord0 * box;
    vec2 c = p - box * 0.5;
    float r = c.x < 0.0 ? (c.y < 0.0 ? radii.x : radii.w) : (c.y < 0.0 ? radii.y : radii.z);
    vec2 q = abs(c) - box * 0.5;
    float d;
    if (cut > 0.0) {
        d = max(max(q.x, q.y), (q.x + q.y + r) * 0.70710678);
    } else {
        d = cornered(q, r, min(box.x, box.y) * 0.5, ramp);
    }
    float near = 1.0 - smoothstep(0.0, max(reach, 1.0), length(p - at));
    float edge = exp(min(d, 0.0) / 1.5);
    float a = clamp(near * near * 0.7 + near * edge * 1.3, 0.0, 1.0);
    fragColor = color * a * clamp(0.5 - d, 0.0, 1.0) * qt_Opacity;
}
