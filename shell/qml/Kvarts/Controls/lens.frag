#version 440
// A drop of clear glass over a piece of the same window: what lies under it is a little larger, bends at the edge, and the
// edge catches light. Unlike glass.frag it keeps what is clear clear: under it may be the glass that KWin draws.
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o lens.frag.qsb lens.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float radius;
    vec2 size;          // of the drop, px
    float pad;          // how much more than the drop the picture shows on each side, px
    float edge;         // how far in it bends, px
    float force;        // 0: a flat pane, 1: a drop
    float zoom;
    float cut;          // > 0: corners cut off and not round
    float ramp;         // > 0: round corners are continuous, see `cornered`
    vec4 light;
};
layout(binding = 1) uniform sampler2D art;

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

float distanceTo(vec2 p)
{
    vec2 q = abs(p) - size * 0.5;
    if (cut > 0.0) {
        return max(max(q.x, q.y), (q.x + q.y + radius) * 0.70710678);
    }
    return cornered(q, radius, min(size.x, size.y) * 0.5, ramp);
}

vec4 seen(vec2 p)
{
    return texture(art, clamp((p + size * 0.5 + pad) / (size + 2.0 * pad), 0.0, 1.0));
}

void main()
{
    vec2 p = (qt_TexCoord0 - 0.5) * size;
    float d = distanceTo(p);
    vec2 g = vec2(distanceTo(p + vec2(1.0, 0.0)) - distanceTo(p - vec2(1.0, 0.0)), distanceTo(p + vec2(0.0, 1.0)) - distanceTo(p - vec2(0.0, 1.0)));
    vec2 n = length(g) > 0.001 ? normalize(g) : vec2(0.0);

    // flat in the middle, round at the edge; red bends less than blue
    float s = 1.0 - clamp(-d / max(edge, 0.1), 0.0, 1.0);
    float bend = (1.0 - sqrt(max(1.0 - s * s, 0.0))) * edge * force;
    vec2 at = p / mix(1.0, zoom, force);
    vec4 c = seen(at - n * bend);
    c.r = seen(at - n * bend * 0.86).r;
    c.b = seen(at - n * bend * 1.14).b;
    c.a = max(c.a, max(c.r, c.b));

    // the body holds a breath of light, the edge a bright line from the top left and its echo at the bottom right
    float side = dot(n, vec2(-0.6, -0.8));
    float line = clamp(1.5 + d, 0.0, 1.0) * (0.22 + 0.78 * side * side);
    float glow = s * s * 0.16;
    float a = clamp((0.05 + glow + line * 0.85) * force, 0.0, 1.0) * light.a;
    c = c * (1.0 - a) + vec4(light.rgb * a, a);
    fragColor = c * clamp(0.5 - d, 0.0, 1.0) * qt_Opacity;
}
