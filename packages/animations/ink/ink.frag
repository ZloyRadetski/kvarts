#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float p;        // 0 hidden … 1 shown
    vec2 size;      // of the item, px
    vec2 origin;    // where the drop lands, 0…1
    vec4 tint;      // colour of the wet rim
};
layout(binding = 1) uniform sampler2D source;

float hash(vec2 v) { return fract(sin(dot(v, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 v) {
    vec2 i = floor(v), f = fract(v);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 v) { return 0.55 * noise(v) + 0.3 * noise(v * 2.3) + 0.15 * noise(v * 5.1); }

void main() {
    vec4 c = texture(source, qt_TexCoord0);
    vec2 px = (qt_TexCoord0 - origin) * size;
    float d = length(px);
    float far = length(max(origin, 1.0 - origin) * size);
    vec2 around = d > 0.0 ? px / d : vec2(1.0, 0.0);
    // an ink blot: uneven lobes round the circle, a ragged fringe, a fairly crisp edge
    float pc = clamp(p, 0.0, 1.0);   // curves may overshoot
    float ease = 1.0 - pow(1.0 - pc, 2.5);
    float lobes = noise(around * 1.6 + 5.0) * 0.6 + noise(around * 3.4 + 11.0) * 0.4;   // 0…1, smooth round the circle
    float shape = 0.62 + 0.76 * lobes;                                                  // 0.62 … 1.38
    float r = ease * far * 1.75 * shape;
    float fringe = (fbm(px / 22.0) - 0.5) * 46.0 + (fbm(px / 70.0 + 7.0) - 0.5) * 70.0;
    float wet = r + fringe * (1.0 - pc) * smoothstep(0.0, 0.15, pc) - d;
    float shown = smoothstep(-1.5, 1.5, wet);
    shown = max(shown * smoothstep(0.0, 0.03, pc), step(0.999, pc));
    fragColor = c * shown * qt_Opacity;
}
