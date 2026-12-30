#version 440
// A picture as grain: in every cell a rhombus (or a disc) as large as the picture is bright there. At the bottom the
// bands of the sound may light it up.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float cellSize;
    vec2 box;
    vec2 crop;       // the part of the picture that is seen: it fills the box
    float grow;
    float bow;
    float turned;    // 1: dark grain on a light ground
    float beat;      // how much of the bands is seen
    vec4 color;
    vec4 b0; vec4 b1; vec4 b2; vec4 b3; vec4 b4; vec4 b5; vec4 b6; vec4 b7;
};
layout(binding = 1) uniform sampler2D source;
float of(vec4 four, float i) { return dot(four, vec4(1.0) - min(abs(vec4(0.0, 1.0, 2.0, 3.0) - i), 1.0)); }
void main() {
    vec2 g = qt_TexCoord0 * box / cellSize;
    vec2 c = floor(g);
    vec2 d = abs(g - c - 0.5);
    float px = max(fwidth(g.x), 1e-4);
    vec2 uv = clamp((c + 0.5) * cellSize / box, 0.0, 1.0);
    float lum = dot(texture(source, 0.5 + (uv - 0.5) * crop).rgb, vec3(0.299, 0.587, 0.114));
    lum = sqrt(clamp(mix(lum, 1.0 - lum, turned), 0.0, 1.0));
    float i = floor(uv.x * 31.99);
    float band = of(b0, i) + of(b1, i - 4.0) + of(b2, i - 8.0) + of(b3, i - 12.0)
               + of(b4, i - 16.0) + of(b5, i - 20.0) + of(b6, i - 24.0) + of(b7, i - 28.0);
    float low = step(0.7, uv.y) * beat;
    lum = mix(lum, mix(lum * 0.55, 0.95, step(1.0 - 0.3 * band, uv.y) * step(0.03, band)), low);
    // it opens from the middle
    float come = clamp(grow * 1.8 - length((uv - 0.5) * 2.0) * 0.6, 0.0, 1.0);
    float r = 0.56 * lum * come;
    float cover = bow > 0.5 ? clamp((r * 0.84 - length(d)) / px + 0.5, 0.0, 1.0)
                            : clamp((r - d.x - d.y) / (px * 1.41421356) + 0.5, 0.0, 1.0);
    fragColor = color * cover * step(0.03, r) * qt_Opacity;
}
