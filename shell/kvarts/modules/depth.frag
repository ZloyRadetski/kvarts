#version 440
// Parallax with volume (DepthShift.qml): every point of the picture moves by its depth, and a nearer point covers a
// farther one. Compile: qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o depth.frag.qsb depth.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float still;        // the depth that stands still, 0 far … 1 near
    vec2 crop;          // the share of the texture that the item shows
    vec2 shift;         // how much further than the farthest point the nearest one moves, in texture units
};
layout(binding = 1) uniform sampler2D source;
layout(binding = 2) uniform sampler2D map;

const int STEPS = 24;

void main() {
    vec2 at = (qt_TexCoord0 - 0.5) * crop + 0.5;
    // Walk from the near end to the far one: at height h the point that lands here came from `q`. The first height at
    // which the map is at least as near is what is seen.
    float h = 1.0;
    float gap = 1.0 - texture(map, at - shift * (1.0 - still)).r;
    float before = gap;
    for (int i = 0; i < STEPS; i++) {
        if (gap <= 0.0) break;
        before = gap;
        h -= 1.0 / float(STEPS);
        gap = h - texture(map, at - shift * (h - still)).r;
    }
    // between the last two heights, where the two lines cross
    if (gap <= 0.0 && before > 0.0)
        h += (1.0 / float(STEPS)) * (-gap / (before - gap));
    fragColor = texture(source, at - shift * (h - still)) * qt_Opacity;
}
