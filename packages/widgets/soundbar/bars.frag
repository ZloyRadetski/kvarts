#version 440
// The whole sound bar in one quad: the bars (or the line) are computed per pixel from the 64 band levels,
// so a frame costs sixteen uniforms and no scene-graph changes.
//     qsb --qt6 -o bars.frag.qsb bars.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;      // of the item, px
    vec4 tint;      // colour
    vec4 p1;        // bars: count, gap px, bar width px, corner radius px
    vec4 p2;        // floor px, grow from (0 bottom, 1 middle, 2 top), 1 = line, line width px
    vec4 l0; vec4 l1; vec4 l2; vec4 l3; vec4 l4; vec4 l5; vec4 l6; vec4 l7;
    vec4 l8; vec4 l9; vec4 l10; vec4 l11; vec4 l12; vec4 l13; vec4 l14; vec4 l15;
};

vec4 grp(float g) {
    return g < 1 ? l0 : g < 2 ? l1 : g < 3 ? l2 : g < 4 ? l3 : g < 5 ? l4 : g < 6 ? l5 : g < 7 ? l6 : g < 8 ? l7 : g < 9 ? l8 : g < 10 ? l9 : g < 11 ? l10 : g < 12 ? l11 : g < 13 ? l12 : g < 14 ? l13 : g < 15 ? l14 : l15;
}
// all index maths is in float: GLSL ES 100 (which the driver may pick) has no min/max/% for int
float band(float j) {
    float g = floor(j / 4.0);
    float k = j - g * 4.0;
    vec4 v = grp(g);
    return k < 1.0 ? v.x : (k < 2.0 ? v.y : (k < 3.0 ? v.z : v.w));
}

// the line: smooth through the bands (Catmull-Rom)
float curve(float x) {
    float t = clamp(x / size.x, 0.0, 1.0) * 63.0;
    float j = floor(t);
    float f = t - j;
    float a = band(max(j - 1.0, 0.0)), b = band(j), c = band(min(j + 1.0, 63.0)), d = band(min(j + 2.0, 63.0));
    return clamp(0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f), 0.0, 1.0);
}

// a bar: with at most 64 of them the shell has already put the loudest band of each into its slot; with more, a blend of two
float barLevel(float i, float n) {
    if (n <= 64.0) return band(i);
    float x = n > 1.0 ? i * 63.0 / (n - 1.0) : 0.0;
    float j = floor(x);
    return mix(band(j), band(min(63.0, j + 1.0)), x - j);
}

void main() {
    vec2 px = qt_TexCoord0 * size;
    float H = size.y;
    bool mid = p2.y > 0.5 && p2.y < 1.5;
    float reach = mid ? H * 0.5 : H;
    float fl = p2.x;
    float a;
    if (p2.z > 0.5) {
        // distance of the pixel from the baseline, and the edge of the line there
        float dd = p2.y < 0.5 ? H - px.y : (p2.y > 1.5 ? px.y : abs(px.y - H * 0.5));
        float e0 = max(fl * 0.5, curve(px.x) * reach);
        float slope = (max(fl * 0.5, curve(px.x + 1.0) * reach) - max(fl * 0.5, curve(px.x - 1.0) * reach)) * 0.5;
        float dist = abs(dd - e0) / sqrt(1.0 + slope * slope);
        float stroke = clamp(p2.w * 0.5 - dist + 0.5, 0.0, 1.0);
        float fill = (dd < e0 ? 0.25 : 0.0);
        a = stroke + fill * (1.0 - stroke);
    } else {
        float pitch = p1.y + p1.z;
        float i = floor(px.x / pitch);
        if (i >= p1.x) { fragColor = vec4(0.0); return; }
        float cx = px.x - i * pitch - p1.z * 0.5;
        float len = clamp(barLevel(i, p1.x) * reach, mid ? fl * 0.5 : fl, reach);
        float hh = mid ? len : len * 0.5;
        float py = mid ? px.y - H * 0.5 : (p2.y < 0.5 ? H - px.y : px.y) - len * 0.5;
        float r = min(p1.w, hh);
        vec2 q = abs(vec2(cx, py)) - (vec2(p1.z * 0.5, hh) - r);
        a = clamp(0.5 - (length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r), 0.0, 1.0);
    }
    fragColor = vec4(tint.rgb * tint.a, tint.a) * (a * qt_Opacity);
}
