#version 440
// The changes of one picture into another that need more than moving or fading it (PictureChange.qml). Each one is the old picture at
// p = 0 and exactly the new one at p = 1. The colours here (flame, the black of a switched-off tube) are part of the
// drawn effect, not of the interface, so they do not come from the theme.
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o change.frag.qsb change.frag
// and once more with only the glitch and the fade, for the login screen: the driver takes half a second for the whole of this
// when it sees it for the first time, and there it is always the first time
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -DGLITCH -o change.glitch.frag.qsb change.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float progress;
    float kind;     // the place of the effect in PictureChange.kinds
    float seed;     // 0..1, another one for every change: where it begins and how the pieces fly
    vec2 size;
};
layout(binding = 1) uniform sampler2D oldPic;
layout(binding = 2) uniform sampler2D newPic;

const float PI = 3.14159265;

float hash(float n) { return fract(sin(n * 127.1 + seed * 311.7) * 43758.5453); }
float hash2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7)) + seed * 74.7) * 43758.5453); }
float noise(vec2 p)
{
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2(1.0, 0.0)), f.x), mix(hash2(i + vec2(0.0, 1.0)), hash2(i + vec2(1.0, 1.0)), f.x), f.y);
}
vec4 was(vec2 uv) { return texture(oldPic, uv); }
vec4 next(vec2 uv) { return texture(newPic, uv); }

// the old picture runs down in drops, column by column (the screen melt of Doom)
vec4 melt(vec2 uv, float p)
{
    float column = floor(uv.x * 140.0);
    float late = 0.45 * noise(vec2(column / 9.0, 0.5)) + 0.15 * hash(column);
    float t = max(0.0, p * 1.6 - late);
    float fallen = t * t;
    return uv.y < fallen ? next(uv) : was(vec2(uv.x, uv.y - fallen));
}

// big square pixels, the new picture comes while they are biggest
vec4 pixels(vec2 uv, float p)
{
    float k = 1.0 - abs(2.0 * p - 1.0);
    float block = 1.0 + k * k * size.y / 14.0;
    vec2 q = block > 1.5 ? (floor((uv - 0.5) * size / block) + 0.5) * block / size + 0.5 : uv;
    return mix(was(q), next(q), smoothstep(0.4, 0.6, p));
}

// a broken signal: bands jump aside, the colours come apart, one band after another takes the new picture
vec4 glitch(vec2 uv, float p)
{
    float strength = sin(p * PI);
    float tick = floor(p * 18.0);
    float band = floor(uv.y * 14.0 + 3.0 * noise(vec2(uv.y * 9.0, tick)));
    float thin = floor(uv.y * 90.0);
    float jump = (hash(band * 7.0 + tick) - 0.5) * 0.22 * step(0.45, hash(band + tick * 13.0))
               + (hash(thin + tick * 3.0) - 0.5) * 0.03;
    vec2 q = vec2(fract(uv.x + jump * strength), uv.y);
    vec2 split = vec2((0.006 + 0.02 * hash(tick)) * strength, 0.0);
    bool taken = hash(band + 41.0) * 0.98 + 0.01 < smoothstep(0.15, 0.85, p);
    vec4 c = taken ? next(q) : was(q);
    c.r = taken ? next(q + split).r : was(q + split).r;
    c.b = taken ? next(q - split).b : was(q - split).b;
    c.rgb *= 1.0 - 0.18 * strength * step(0.5, fract(uv.y * size.y / 4.0));
    return c;
}

// an old television: the picture falls into a line and a dot, the new one opens out of it
vec4 tube(vec2 uv, float p)
{
    bool second = p > 0.5;
    float q = second ? (1.0 - p) * 2.0 : p * 2.0;
    float high = max(1.0 - smoothstep(0.0, 0.62, q), 0.004);
    float wide = 1.0 - smoothstep(0.62, 0.96, q);
    vec2 d = uv - 0.5;
    vec4 c = vec4(0.0, 0.0, 0.0, 1.0);
    if (abs(d.x) < wide * 0.5 && abs(d.y) < high * 0.5) {
        vec2 at = d / vec2(wide, high) + 0.5;
        c = second ? next(at) : was(at);
        c.rgb = mix(c.rgb, vec3(1.0), smoothstep(0.3, 0.64, q));    // the beam burns brighter as it is squeezed
    }
    // the dot that stays glowing for a moment
    float glow = smoothstep(0.75, 0.96, q) * exp(-length(d * vec2(size.x / size.y, 1.0)) * 60.0);
    c.rgb += glow;
    return c;
}

// the old picture catches fire and burns away like paper
vec4 burn(vec2 uv, float p)
{
    vec2 at = uv * vec2(size.x / size.y, 1.0);
    float rough = 0.55 * noise(at * 5.0) + 0.3 * noise(at * 13.0) + 0.15 * noise(at * 37.0);
    vec2 start = vec2(hash(1.0) * size.x / size.y, hash(2.0));
    // 0 where it catches, 1 at the corner farthest from there, so the fire takes the whole time to get across
    float away = length(at - start) / length(max(start, vec2(size.x / size.y, 1.0) - start));
    float d = (0.3 * rough + 0.7 * away) - (p * 1.1 - 0.08);
    if (d < 0.0) {
        vec4 c = next(uv);
        c.rgb += vec3(1.0, 0.35, 0.05) * smoothstep(-0.025, 0.0, d) * 0.7;
        return c;
    }
    vec4 c = was(uv);
    c.rgb = mix(c.rgb, vec3(0.08, 0.04, 0.02), 1.0 - smoothstep(0.02, 0.09, d));                  // charred
    vec3 flame = mix(vec3(1.0, 0.9, 0.45), vec3(0.95, 0.28, 0.02), smoothstep(0.0, 0.028, d));
    c.rgb = mix(c.rgb, flame, 1.0 - smoothstep(0.012, 0.032, d));
    return c;
}

// both are wound into a whirlpool in the middle and unwound
vec4 vortex(vec2 uv, float p)
{
    float ratio = size.x / size.y;
    vec2 d = (uv - 0.5) * vec2(ratio, 1.0);
    float reach = length(vec2(ratio, 1.0)) * 0.5;
    float near = max(0.0, 1.0 - length(d) / reach);
    float strength = sin(p * PI);
    float a = near * near * strength * 11.0 * (seed < 0.5 ? -1.0 : 1.0);
    d = mat2(cos(a), sin(a), -sin(a), cos(a)) * d * (1.0 + 0.25 * strength * near);
    vec2 q = d / vec2(ratio, 1.0) + 0.5;
    return mix(was(q), next(q), smoothstep(0.35, 0.65, p));
}

// a drop falls somewhere: rings run over the water and leave the new picture behind
vec4 ripple(vec2 uv, float p)
{
    float ratio = size.x / size.y;
    vec2 start = vec2(0.2 + 0.6 * hash(3.0), 0.2 + 0.6 * hash(4.0));
    vec2 d = (uv - start) * vec2(ratio, 1.0);
    float r = length(d);
    float far = length(max(start, 1.0 - start) * vec2(ratio, 1.0));
    float x = r - p * (far + 0.3);
    float wave = sin(x * 55.0) * exp(-abs(x) * 9.0) * 0.035 * (1.0 - p) * smoothstep(0.0, 0.06, p);
    vec2 q = uv + d / max(r, 1e-4) * wave / vec2(ratio, 1.0);
    vec4 c = mix(next(q), was(q), smoothstep(-0.01, 0.01, x));
    c.rgb += wave * 3.0;
    return c;
}

// the old picture breaks into pieces that tumble down
vec4 shatter(vec2 uv, float p)
{
    const float across = 11.0, down = 7.0;
    vec2 cell = size / vec2(across, down);
    vec2 at = uv * size;
    float column = floor(at.x / cell.x);
    vec4 c = next(uv);
    // a piece only moves downwards and a little aside: it is looked for in its column, the two beside it and every row
    for (int i = -1; i <= 1; i++) {
        for (int j = 0; j < 7; j++) {
            vec2 id = vec2(column + float(i), float(j));
            if (id.x < 0.0 || id.x >= across)
                continue;
            float r = hash2(id);
            float t = max(0.0, p * 1.55 - 0.02 - 0.3 * r - 0.2 * (1.0 - (id.y + 1.0) / down));
            float a = t * (hash2(id + 17.0) - 0.5) * 5.0;
            vec2 home = (id + 0.5) * cell;
            vec2 now = home + vec2(t * (hash2(id + 5.0) - 0.5) * cell.x * 0.8, t * t * 1.7 * size.y);
            vec2 local = mat2(cos(a), -sin(a), sin(a), cos(a)) * (at - now);
            vec2 half_ = cell * 0.5;
            if (abs(local.x) > half_.x || abs(local.y) > half_.y)
                continue;
            c = was((home + local) / size);
            // the broken edges catch the light as soon as the piece moves
            float edge = min(half_.x - abs(local.x), half_.y - abs(local.y));
            c.rgb += min(t * 8.0, 1.0) * 0.35 * (1.0 - smoothstep(1.0, 2.5, edge));
        }
    }
    return c;
}

float bounced(float t)
{
    const float n = 7.5625, d = 2.75;
    if (t < 1.0 / d) return n * t * t;
    if (t < 2.0 / d) { t -= 1.5 / d; return n * t * t + 0.75; }
    if (t < 2.5 / d) { t -= 2.25 / d; return n * t * t + 0.9375; }
    t -= 2.625 / d;
    return n * t * t + 0.984375;
}
// the new picture drops from above and bounces
vec4 drop(vec2 uv, float p)
{
    float above = 1.0 - bounced(p);
    if (uv.y < 1.0 - above)
        return next(vec2(uv.x, uv.y + above));
    vec4 c = was(uv);
    c.rgb *= mix(0.45, 1.0, smoothstep(0.0, 0.08, uv.y - (1.0 - above)));    // its shadow
    return c;
}

// the new picture opens in a beating heart
vec4 heart(vec2 uv, float p)
{
    float ratio = size.x / size.y;
    float grow = p * length(vec2(ratio, 1.0)) * 0.5 / 0.72 * (1.0 + 0.12 * sin(p * PI * 6.0) * (1.0 - p));
    if (grow < 0.001)
        return was(uv);
    vec2 h = (uv - 0.5) * vec2(ratio, -1.0) / grow + vec2(0.0, 0.05);
    float a = h.x * h.x + h.y * h.y - 1.0;
    float f = a * a * a - h.x * h.x * h.y * h.y * h.y;
    float soft = max(fwidth(f), 1e-5);
    return mix(next(uv), was(uv), smoothstep(-soft, soft, f));
}

// two halves of a theatre curtain drawn apart
vec4 curtain(vec2 uv, float p)
{
    float left = max(1.0 - p, 0.0);
    float side = uv.x < 0.5 ? uv.x : 1.0 - uv.x;     // from the edge of the screen
    float hem = 0.5 * left * (1.0 + 0.05 * sin(p * PI) * sin(uv.y * 7.0 - p * 9.0) - 0.08 * sin(p * PI) * uv.y * uv.y);
    if (side < hem) {
        float along = side / hem * 0.5;
        vec4 c = was(vec2(uv.x < 0.5 ? along : 1.0 - along, uv.y));
        float fold = sin(along * 2.0 * PI * 14.0);
        c.rgb *= 1.0 - min(p * 4.0, 1.0) * (0.28 - 0.28 * fold);
        return c;
    }
    vec4 c = next(uv);
    c.rgb *= mix(0.5, 1.0, max(smoothstep(0.0, 0.06, side - hem), smoothstep(0.85, 1.0, p)));
    return c;
}

// the new picture opens in a circle from the middle, seen through a lens: enlarged and bent at the rim, where the light
// gathers and its colours come apart. The circle takes most of the time, the picture settles until the end
vec4 iris(vec2 uv, float p)
{
    vec2 wide = vec2(size.x / size.y, 1.0);
    vec2 d = (uv - 0.5) * wide;
    float r = length(d);
    vec2 dir = d / max(r, 1e-4);
    float open = min(p / 0.85, 1.0);
    float R = length(wide) * 0.5 * open * (0.35 + 0.65 * open) * 1.02;
    float left = 1.0 - smoothstep(0.55, 1.0, p);       // of the light and the bending
    float x = R - r;
    float soft = 1.5 / size.y;
    float rim = exp(-max(x, 0.0) * 13.0) * left;
    float zoom = 1.0 + 0.3 * pow(1.0 - p, 1.6);
    vec2 at = d / zoom * (1.0 - 0.3 * rim);
    vec2 apart = dir * 0.014 * rim;
    vec4 c = next(at / wide + 0.5);
    c.r = next((at - apart) / wide + 0.5).r;
    c.b = next((at + apart) / wide + 0.5).b;
    c.rgb *= 1.0 + 1.1 * rim;
    c.rgb += vec3(0.5) * exp(-max(x, 0.0) * 160.0) * left;
    // outside, the light of the picture falls a little way into the dark
    vec4 o = was(uv);
    vec2 edge = dir * max(R, 0.0) * 0.7 / zoom;
    o.rgb += next(edge / wide + 0.5).rgb * exp(-max(-x, 0.0) * 16.0) * 0.45 * left * smoothstep(0.0, 0.05, p);
    return mix(o, c, smoothstep(-soft, soft, x));
}

void main()
{
    vec2 uv = qt_TexCoord0;
    // a curve may overshoot
    float p = clamp(progress, 0.0, 1.0);
    int k = int(kind + 0.5);
    vec4 c;
    if (p <= 0.0) c = was(uv);
    else if (p >= 1.0) c = next(uv);
#ifndef GLITCH
    else if (k == 0) c = melt(uv, p);
    else if (k == 1) c = pixels(uv, p);
#endif
    else if (k == 2) c = glitch(uv, p);
#ifndef GLITCH
    else if (k == 3) c = tube(uv, p);
    else if (k == 4) c = burn(uv, p);
    else if (k == 5) c = vortex(uv, p);
    else if (k == 6) c = ripple(uv, p);
    else if (k == 7) c = shatter(uv, p);
    else if (k == 8) c = drop(uv, p);
    else if (k == 9) c = heart(uv, p);
    else if (k == 10) c = curtain(uv, p);
    else if (k == 11) c = iris(uv, p);
#endif
    else c = mix(was(uv), next(uv), p);
    fragColor = c * qt_Opacity;
}
