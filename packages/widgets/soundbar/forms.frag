#version 440
// The looks of the sound bar beyond plain bars and the line (those are in bars.frag, which stays small because it is the
// default). One quad again: everything is worked out per pixel from the 64 band levels.
//     qsb --qt6 -o forms.frag.qsb forms.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;      // of the item, px
    vec4 tint;      // colour
    vec4 p1;        // bars: count, gap px, bar width px, corner radius px
    vec4 p2;        // floor px, grow from (0 bottom, 1 middle, 2 top), look (see main), line width px
    vec4 p3;        // phase of what moves by itself (0 to 200 pi), mean level, free, free
    vec4 l0; vec4 l1; vec4 l2; vec4 l3; vec4 l4; vec4 l5; vec4 l6; vec4 l7;
    vec4 l8; vec4 l9; vec4 l10; vec4 l11; vec4 l12; vec4 l13; vec4 l14; vec4 l15;
};
const float PI = 3.14159265;

vec4 grp(float g) {
    return g < 1 ? l0 : g < 2 ? l1 : g < 3 ? l2 : g < 4 ? l3 : g < 5 ? l4 : g < 6 ? l5 : g < 7 ? l6 : g < 8 ? l7 : g < 9 ? l8 : g < 10 ? l9 : g < 11 ? l10 : g < 12 ? l11 : g < 13 ? l12 : g < 14 ? l13 : g < 15 ? l14 : l15;
}
// index maths in float, as in bars.frag: GLSL ES 100 has no min/max/% for int
float band(float j) {
    float g = floor(j / 4.0);
    float k = j - g * 4.0;
    vec4 v = grp(g);
    return k < 1.0 ? v.x : (k < 2.0 ? v.y : (k < 3.0 ? v.z : v.w));
}
// the level at t = 0 (low tones) .. 1 (high ones), smooth through the bands (Catmull-Rom)
float at(float t) {
    t = clamp(t, 0.0, 1.0) * 63.0;
    float j = floor(t);
    float f = t - j;
    float a = band(max(j - 1.0, 0.0)), b = band(j), c = band(min(j + 1.0, 63.0)), d = band(min(j + 2.0, 63.0));
    return clamp(0.5 * (2.0 * b + (c - a) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (3.0 * b - a - 3.0 * c + d) * f * f * f), 0.0, 1.0);
}
// the level of bar i of n: with at most 64 the widget has put one level per bar
float barLevel(float i, float n) {
    if (n <= 64.0) return band(i);
    return at(n > 1.0 ? i / (n - 1.0) : 0.0);
}
float cover(float d) { return clamp(0.5 - d, 0.0, 1.0); }          // of a pixel, from a signed distance in px
float over(float a, float b) { return a + b * (1.0 - a); }
float box(vec2 p, vec2 h, float r) {
    r = min(r, min(h.x, h.y));
    vec2 q = abs(p) - h + r;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

// ---- looks made of columns
float columns(vec2 px, float look) {
    float pitch = p1.y + p1.z, i = floor(px.x / pitch);
    if (i >= p1.x) return 0.0;
    float cx = px.x - i * pitch - p1.z * 0.5, w = p1.z, H = size.y, fl = p2.x;
    float lev = barLevel(i, p1.x);
    if (look < 2.5) {                                              // split: a bar and its dimmer reflection
        float mid = H * 0.6, dd = mid - px.y;
        float up = max(fl, lev * (mid - 1.0)), down = max(fl, lev * (H - mid - 1.0));
        return over(cover(box(vec2(cx, dd - 1.0 - up * 0.5), vec2(w, up) * 0.5, p1.w)),
                    0.4 * cover(box(vec2(cx, -dd - 1.0 - down * 0.5), vec2(w, down) * 0.5, p1.w)));
    }
    bool mid = p2.y > 0.5 && p2.y < 1.5;
    float reach = mid ? H * 0.5 : H;
    float dd = p2.y < 0.5 ? H - px.y : (mid ? abs(px.y - H * 0.5) : px.y);
    if (look < 3.5) {                                              // dots: a dot on a thin stem
        float r = clamp(w * 0.5, 1.0, reach * 0.25);
        float y = r + lev * (reach - 2.0 * r);
        float stem = cover(abs(cx) - max(0.5, w * 0.1)) * (dd < y ? 0.3 : 0.0);
        return over(cover(length(vec2(cx, dd - y)) - r), stem);
    }
    if (look < 4.5) {                                              // segments: blocks that light up
        float block = max(3.0, w * 0.5), step = block + max(1.0, min(p1.y, block * 0.6));
        float n = max(1.0, floor((reach + step - block) / step));
        float k = floor(dd / step);
        if (k >= n) return 0.0;
        float on = k < max(1.0, floor(lev * n + 0.5)) ? 1.0 : 0.0;
        return on * cover(box(vec2(cx, dd - k * step - block * 0.5), vec2(w, block) * 0.5, min(p1.w, 1.5)));
    }
    float a = 0.0;                                                 // sparks: they rise as high as the band is loud
    float r = clamp(w * 0.3, 1.0, 6.0);
    for (int k = 0; k < 4; k++) {
        float seed = hash(vec2(i, float(k)));
        float rise = fract(p3.x * (0.12 + 0.03 * float(k)) + seed);
        float size1 = r * (1.0 - 0.5 * rise);
        float y = r + rise * lev * (reach - 2.0 * r);
        a = over(a, (1.0 - rise) * min(1.0, lev * 8.0) * cover(length(vec2(cx + (seed - 0.5) * (w - 2.0 * size1), dd - y)) - size1));
    }
    return over(a, cover(length(vec2(cx, dd - r)) - r));
}

// ---- looks made of curves along the width
float stroke(float d, float slope, float half_) { return cover(abs(d) / sqrt(1.0 + slope * slope) - half_); }

float curves(vec2 px, float look) {
    float H = size.y, W = size.x;
    float lev = at(px.x / W), before = at((px.x - 1.0) / W), after = at((px.x + 1.0) / W);
    float rise = (after - before) * 0.5;
    if (look < 5.5) {                                              // wave: a filled hill
        bool mid = p2.y > 0.5 && p2.y < 1.5;
        float reach = mid ? H * 0.5 : H;
        float dd = p2.y < 0.5 ? H - px.y : (mid ? abs(px.y - H * 0.5) : px.y);
        float e = max(p2.x, lev * reach);
        return cover((dd - e) / sqrt(1.0 + rise * rise * reach * reach));
    }
    if (look < 7.5 && look > 6.5) {                                // curtain: hangs from the top, bright at its hem
        float reach = H - p2.w, e = max(p2.x, lev * reach), k = sqrt(1.0 + rise * rise * reach * reach);
        float body = cover((px.y - e) / k) * (0.15 + 0.5 * clamp(px.y / max(e, 1.0), 0.0, 1.0));
        return over(stroke(px.y - e, rise * reach, p2.w * 0.5), body);
    }
    float y = px.y - H * 0.5;
    if (look < 6.5) {                                              // ribbon: three translucent waves, a third of a turn apart
        float k = 2.0 * PI * max(1.0, floor(W / H * 0.35 + 0.5)) / W, a = 0.0;
        for (int n = 0; n < 3; n++) {
            float th = k * px.x + p3.x * (1.0 + 0.25 * float(n)) + float(n) * 2.0 * PI / 3.0;
            float A = H * 0.3 * lev, half_ = p2.w * 0.5 + H * 0.12 * lev;
            float slope = H * 0.3 * rise * sin(th) + A * cos(th) * k;
            a = over(a, (n == 0 ? 0.8 : 0.4) * stroke(y - A * sin(th), slope, half_));
        }
        return a;
    }
    // helix: two strands and the rungs between them
    float k = 2.0 * PI / (H * 1.5), lw = clamp(H * 0.035, 1.0, 5.0);
    float A = (H * 0.5 - lw * 2.0) * (0.2 + 0.8 * lev), th = k * px.x + p3.x * 0.5;
    float s = A * sin(th), slope = (H * 0.5 - lw * 2.0) * 0.8 * rise * sin(th) + A * cos(th) * k;
    float near = 0.5 + 0.5 * cos(th);                              // which strand is in front here
    float a = over(stroke(y - s, slope, lw * 0.5) * mix(0.45, 1.0, near), stroke(y + s, -slope, lw * 0.5) * mix(1.0, 0.45, near));
    float gap = H * 0.17, rx = (floor(px.x / gap) + 0.5) * gap;
    float ry = (H * 0.5 - lw * 2.0) * (0.2 + 0.8 * at(rx / W)) * abs(sin(k * rx + p3.x * 0.5));
    a = over(a, 0.35 * cover(max(abs(px.x - rx) - max(0.5, lw * 0.25), abs(y) - ry)));
    return over(a, cover(length(vec2(px.x - rx, abs(y) - ry)) - lw));
}

// ---- looks that go around. The low tones are at the top, both halves alike, so the ring has no seam
float frame(vec2 px) {
    vec2 c = px - size * 0.5, h = size * 0.5;
    float deep = min(min(size.x, size.y) * 0.25, 60.0);            // how far inwards the loudest dash goes
    float dx = h.x - abs(c.x), dy = h.y - abs(c.y);
    if (min(dx, dy) > deep) return 0.0;
    float half_ = 2.0 * h.x + 2.0 * h.y;                           // from the middle of the top to the middle of the bottom
    bool side = dx < dy;
    float len = side ? 2.0 * h.y : 2.0 * h.x;
    float pitch = len / max(1.0, floor(len / (p1.y + max(p1.z, 2.0)) + 0.5));
    float u = side ? px.y : px.x;
    float mid = (floor(u / pitch) + 0.5) * pitch;                  // the middle of this dash along its edge
    float s = side ? h.x + mid : (c.y < 0.0 ? abs(mid - h.x) : half_ - abs(mid - h.x));
    float t = max(3.0, at(s / half_) * deep);
    return cover(box(vec2(u - mid, min(dx, dy) - t * 0.5), vec2(max(1.0, pitch - p1.y), t) * 0.5, min(p1.w, 1.5)));
}

float polar(vec2 px, float look) {
    vec2 c = px - size * 0.5;
    float R = min(size.x, size.y) * 0.5 - 1.0, r = length(c);
    if (r > R + 1.0) return 0.0;
    float ang = atan(c.x, -c.y);                                   // 0 at the top, -pi .. pi
    if (look < 11.5) {                                             // radial: bars standing on a ring
        float r0 = R * 0.45;
        float thin = min(1.0, R * 0.11 / (p1.y + p1.z));             // a small ring gets thinner bars, not just a few
        float n = max(8.0, floor(2.0 * PI * r0 / ((p1.y + p1.z) * thin)));
        float da = 2.0 * PI / n, mid = (floor(ang / da) + 0.5) * da;
        float len = max(p2.x, at(abs(mid) / PI) * (R - r0));
        vec2 q = vec2(r * sin(ang - mid), r * cos(ang - mid) - r0 - len * 0.5);
        return cover(box(q, vec2(min(p1.z * thin, r0 * da * 0.9), len) * 0.5, p1.w));
    }
    if (look < 12.5) {                                             // orb: a ring the sound pushes out, a softer one inside
        float t = abs(ang) / PI, lev = at(t);
        float slope = (at(t + 0.01) - at(t - 0.01)) / (0.02 * PI) * (ang < 0.0 ? -1.0 : 1.0);
        float lw = max(p2.w, R * 0.035);
        float e = R * 0.62 + lev * (R * 0.38 - lw), k = R * 0.38 / max(r, R * 0.25);
        float a = stroke(r - e, slope * k, lw * 0.5);
        a = over(a, 0.12 * cover(r - e));
        float inner = R * (0.3 + 0.22 * p3.y) + 0.15 * lev * R;
        return over(a, 0.45 * stroke(r - inner, slope * 0.15 * R / max(r, R * 0.25), lw * 0.35));
    }
    // spiral: three turns outwards from the low tones to the high ones, thick where it is loud
    float turns = 3.0, step = R * 0.9 / turns, a = 0.0;
    float u = fract((ang + p3.x * 0.2) / (2.0 * PI));
    for (int n = 0; n < 4; n++) {
        float t = (float(n) + u) / turns;
        if (t > 1.0) break;
        float half_ = p2.w * 0.4 + at(t) * step * 0.36;
        half_ *= smoothstep(0.0, 0.04, t) * smoothstep(0.0, 0.04, 1.0 - t);
        a = max(a, cover(abs(r - R * 0.05 - t * turns * step) - half_) * min(1.0, half_));
    }
    return a;
}

void main() {
    vec2 px = qt_TexCoord0 * size;
    float look = p2.z, a;
    // 2 split, 3 dots, 4 segments, 9 sparks | 5 wave, 6 ribbon, 7 curtain, 8 helix | 10 frame | 11 radial, 12 orb, 13 spiral
    if (look < 4.5 || (look > 8.5 && look < 9.5)) a = columns(px, look);
    else if (look < 8.5) a = curves(px, look);
    else if (look < 10.5) a = frame(px);
    else a = polar(px, look);
    fragColor = vec4(tint.rgb * tint.a, tint.a) * (a * qt_Opacity);
}
