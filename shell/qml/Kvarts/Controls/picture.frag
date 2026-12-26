#version 440
// A picture inside a box with cut (or round) corners.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float corner;   // the size of a corner
    vec2 box;
    vec2 part;      // how much of the picture is seen: 1 = its whole width, height
    float bow;      // 1: the corners are round
};
layout(binding = 1) uniform sampler2D source;
void main() {
    vec2 p = qt_TexCoord0 * box;
    vec2 q = min(p, box - p);                       // distances to the nearest sides
    float side = min(q.x, q.y);
    float d = bow > 0.5 ? (q.x < corner && q.y < corner ? corner - length(vec2(corner) - q) : side)
                        : min(side, corner > 0.0 ? (q.x + q.y - corner) * 0.70710678 : 1e6);
    float px = max(length(vec2(dFdx(p.x), dFdy(p.x))), 1e-6);     // units in a pixel
    // the straight sides are the edge of the item itself: only a slope is softened
    float edge = d < side ? clamp(d / px + 0.5, 0.0, 1.0) : 1.0;
    fragColor = texture(source, (qt_TexCoord0 - 0.5) * part + 0.5) * edge * qt_Opacity;
}
