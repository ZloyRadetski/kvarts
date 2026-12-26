#version 440
// The dots of the login and lock screen. There are none at rest: a wave of them runs over the screen after a key, a check
// or a refusal; and the mark the boot splash ends with, in the same dots, goes out when the login screen comes.
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o wave.frag.qsb wave.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float cell;
    vec2 area;
    vec2 origin;    // the waves start here (the line one types on)
    vec4 rings;     // progress of the last four waves, 0 or 1 = none
    vec4 ink;
    float gone;     // 0 the mark is there … 1 it is not
    float light;    // strength of the background picture, 0 = none
};
layout(binding = 1) uniform sampler2D mark;     // one texel per dot
layout(binding = 2) uniform sampler2D art;      // the background picture, two texels per dot each way

float noise(vec2 v) { return fract(sin(dot(v, vec2(12.9898, 78.233))) * 43758.5453); }

float wave(vec2 at, float reach) {
    float d = length(at - origin) / reach, lift = 0.0;
    for (int i = 0; i < 4; i++) {
        float g = rings[i];
        float w = (d - g * 1.25) / 0.055;
        lift += exp(-w * w) * (1.0 - g) * (1.0 - g) * step(0.001, g);
    }
    return min(lift, 1.0);
}

void main() {
    vec2 p = qt_TexCoord0 * area;
    vec2 id = floor(p / cell), mid = (id + 0.5) * cell;
    float reach = length(area) * 0.5;

    float digit = texture(mark, mid / area).a;
    float t = smoothstep(0.0, 1.0, clamp(gone * 1.7 - length(mid - area * 0.5) / reach * 0.5 - noise(id) * 0.2, 0.0, 1.0));
    float r = digit * (1.0 - t) > 0.02 ? min(0.5642 * sqrt(digit * (1.0 - t)), 0.45) : 0.0;
    float edge = fwidth(p.x) * 0.6;

    // over a picture the wave is made of the picture's own dots, twice as fine and as large as the picture is bright there
    float size = cell, lift = wave(mid, reach);
    if (light > 0.0) {
        size = cell * 0.5;
        mid = (floor(p / size) + 0.5) * size;
        lift = wave(mid, reach);
        float tone = dot(texture(art, mid / area).rgb, vec3(0.299, 0.587, 0.114)) * light;
        r = max(r, (0.5642 * sqrt(tone) + 0.1) * smoothstep(0.0, 0.6, lift));
    } else {
        r = max(r, 0.24 * lift);
    }
    // a dot smaller than its soft edge fades out, or the tail of a wave would lie on the whole screen as a haze
    float a = r > 0.0 ? clamp(r * size / edge, 0.0, 1.0) * (1.0 - smoothstep(r * size - edge, r * size + edge, length(p - mid))) : 0.0;
    fragColor = vec4(ink.rgb, 1.0) * a * qt_Opacity;
}
