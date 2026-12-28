#version 440
// A plate of glass over a picture that is in the same window: the widgets on the wallpaper, the password line of the lock
// screen. Behind other windows KWin draws it (kwin/glass/liquid.h); the maths and the values are the same, so both
// look alike. packages/greeter/kvarts has a copy, because the lock screen cannot reach Kvarts.Controls; a test keeps them equal.
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o glass.frag.qsb glass.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float radius;
    vec2 size;          // of the plate, px
    vec2 at;            // its corner on the picture, px of the picture's item
    vec2 area;          // the picture's item, px
    float ratio;        // px of the picture's item in one px of the plate
    float blur;         // px
    float edge;         // how far in the glass bends, px
    float refraction;
    float rim;
    float dim;          // a factor, for what is white
    float saturation;
    float cut;          // > 0: corners cut off and not round
    float adapt;        // > 0: darkens what is bright only
    float spill;        // how much light from beside the plate falls on its edge
    float ramp;         // > 0: round corners are continuous, see `cornered`
};
layout(binding = 1) uniform sampler2D art;      // a small copy of the picture

vec3 glance(vec2 shift) {
    return texture(art, clamp((at + (qt_TexCoord0 * size + shift) * ratio) / area, 0.0, 1.0)).rgb;
}

vec3 seen(vec2 shift) {
    vec2 from = at + (qt_TexCoord0 * size + shift) * ratio;
    vec3 sum = vec3(0.0);
    for (int i = 0; i < 24; i++) {
        float r = sqrt((float(i) + 0.5) / 24.0) * blur * ratio, a = float(i) * 2.39996;
        sum += texture(art, clamp((from + r * vec2(cos(a), sin(a))) / area, 0.0, 1.0)).rgb;
    }
    return sum / 24.0;
}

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

// ---- liquid glass: this part is the same text in kwin/glass/liquid.h and in glass.frag (a test compares them).
// The bending is `snellsRefraction` of kwin-effects-glass, the two lights of the edge are those of liquid-glass-studio
// (MIT, (c) 2024 Charles Yin); see THIRD-PARTY.md. `p` is from the centre of the plate, `d` the distance to its edge,
// below zero inside, `px` one logical pixel.
float distanceTo(vec2 p, vec2 most, float corner)
{
    if (cut > 0.0) {
        vec2 q = abs(p) - most;
        return max(max(q.x, q.y), (q.x + q.y + corner) * 0.70710678);
    }
    return cornered(abs(p) - most, corner, min(most.x, most.y), ramp);
}

// the direction out of the plate: of a rounder one and taken wide, so that the diagonals of the corners do not show
vec2 outward(vec2 p, vec2 most, float corner)
{
    float least = min(most.x, most.y);
    float r = cut > 0.0 ? corner : clamp(corner * 2.0, min(64.0, least), min(128.0, least));
    float e = max(1.0, min(edge * 0.75, r * 0.6));
    vec2 g = vec2(distanceTo(p + vec2(e, 0.0), most, r) - distanceTo(p - vec2(e, 0.0), most, r),
                  distanceTo(p + vec2(0.0, e), most, r) - distanceTo(p - vec2(0.0, e), most, r));
    return length(g) > 0.001 ? normalize(g) : vec2(0.0);
}

// what is behind, seen through a lens that is thick in the middle and round at the edge; `moved` is where that lies
vec2 moved = vec2(0.0);
vec3 bent(vec2 p, vec2 most, float d, vec2 n)
{
    float least = min(most.x, most.y);
    if (refraction <= 0.0 || edge <= 0.0 || n == vec2(0.0)) {
        return seen(vec2(0.0));
    }
    float band = clamp(edge, 0.1, least * 0.9);
    float s = smoothstep(0.0, 1.0, 1.0 - clamp(-d / band, 0.0, 1.0));
    float concave = 1.0 - sqrt(max(1.0 - s, 0.0));
    float lens = concave * band * 1.5 * refraction;
    // the bevel, a little stronger towards the corners
    vec2 place = p / (2.0 * most);
    vec2 shift = -(n + place * concave * dot(place, place) * 8.0) * lens;
    // the body of the glass bends as well, softly and further in, but never past the other edge
    float reach = min(edge * 2.0, least);
    float deep = 1.0 - clamp(-d / reach, 0.0, 1.0);
    vec2 room = (most + sign(n) * p) / max(abs(n), vec2(0.001));
    shift -= n * min(edge * 0.25 * refraction, max(min(room.x, room.y), 0.0) * 0.85) * (1.0 - sqrt(max(1.0 - deep * deep, 0.0)));
    // Snell's law, and red bends more than blue
    vec3 ray = refract(vec3(0.0, 0.0, -1.0), normalize(vec3(n * concave, 1.0)), 1.0 / (1.0 + refraction));
    vec2 along = length(ray.xy) > 0.001 ? normalize(ray.xy) * lens * 0.4 : vec2(0.0);
    float far = length(shift + along), limit = least * 1.6;
    float fit = far > limit ? limit / far : 1.0;
    moved = (shift + along) * fit;
    vec3 c = seen(moved);
    if (concave > 0.002) {
        c.r = seen((shift + along * 1.2) * fit).r;
        c.b = seen((shift + along * 0.8) * fit).b;
    }
    return c;
}

// Light from beside the plate falls onto its edge: colour of what lies up to 30 px outside, fading out inwards. It only adds,
// and `toned` comes after it, so text on the plate stays as readable as before.
vec3 spilt(vec3 c, float d, vec2 n, float px, float share)
{
    float into = exp(min(d, 0.0) / (16.0 * px));
    if (share <= 0.0 || into < 0.02 || n == vec2(0.0)) {
        return c;
    }
    vec2 side = vec2(-n.y, n.x) * 12.0 * px;
    vec2 out1 = n * (8.0 * px - d), out2 = n * (20.0 * px - d);
    vec3 beside = (glance(out1) * 2.0 + glance(out1 + side) + glance(out1 - side) + glance(out2 + side) + glance(out2 - side)) / 6.0;
    return c + max(beside - c, 0.0) * share * into;
}

// Colourful, and never brighter than `dim` of white, so that text on it can be read. Liquid glass leaves dark pictures as they
// are and holds back the bright ones only. It goes by what is around as well, so letters behind it keep their contrast and
// do not all come out as the same grey. Frosted glass darkens all alike.
// `bright`: 0 dark glass, 1 light glass, which carries dark text. That is the same in the negative: it leaves bright pictures as
// they are and lifts the dark ones, so that nothing is darker than 1 - `dim`.
vec3 toned(vec3 c, float px, float white, float bright)
{
    const vec3 weights = vec3(0.2126, 0.7152, 0.0722);
    c = max(mix(vec3(dot(c, weights)), c, saturation), 0.0);
    if (adapt <= 0.0) {
        return c * dim;
    }
    vec3 near = vec3(0.0), far = vec3(0.0);
    for (int i = 0; i < 8; i++) {
        float a = float(i) * 0.7853982, r = (i / 2 * 2 == i ? 30.0 : 16.0) * px;
        vec3 one = glance(moved + r * vec2(cos(a), sin(a)));
        near += one * one / 8.0;
        one = max(vec3(white) - one, 0.0);
        far += one * one / 8.0;
    }
    float light = sqrt(max(dot(c * c, weights), dot(near, weights))) / white; // about what the eye sees
    float most = max(dim, 0.05), strength = 1.0 / (most * most) - 1.0;
    vec3 dark = c / sqrt(1.0 + light * light * strength);
    if (bright <= 0.0) {
        return dark;
    }
    vec3 lack = max(vec3(white) - c, 0.0);
    float shade = sqrt(max(dot(lack * lack, weights), dot(far, weights))) / white;
    return mix(dark, c + lack * (1.0 - 1.0 / sqrt(1.0 + shade * shade * strength)), bright);
}

// the light on the edge: a soft one all around and a bright line from the top left with its echo at the bottom right
vec3 lit(vec3 c, float d, vec2 n, float px, vec3 white)
{
    float into = 1.2 + min(d, 0.0) / px * 0.185;
    if (rim <= 0.0 || into <= 0.0) {
        return c;
    }
    float soft = clamp(pow(into, 5.0), 0.0, 1.0);
    float side = dot(n, vec2(-0.6, -0.8));
    float glare = clamp(side * side * (side > 0.0 ? 1.08 : 0.86), 0.0, 1.0);
    // it takes a part of the colour behind
    vec3 colour = mix(white, white * c / max(max(c.r, max(c.g, c.b)), 0.001), 0.3);
    return mix(c, colour, rim * soft * (0.14 + 0.86 * glare));
}
// ---- end of liquid glass

void main() {
    vec2 p = (qt_TexCoord0 - 0.5) * size;
    float d = distanceTo(p, size * 0.5, radius);
    vec2 n = outward(p, size * 0.5, radius);
    vec3 c = lit(toned(spilt(bent(p, size * 0.5, d, n), d, n, 1.0, spill), 1.0, 1.0, 0.0), d, n, 1.0, vec3(1.0));
    fragColor = vec4(c, 1.0) * clamp(0.5 - d, 0.0, 1.0) * qt_Opacity;
}
