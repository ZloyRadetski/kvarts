#version 440
// A disc that grows from the place of the press, kept inside a box with round or cut corners.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float corner;
    vec2 box;
    vec2 at;
    float reach;    // how far the disc has come
    float bow;      // 1: the corners are round
    vec4 color;
};
void main() {
    vec2 p = qt_TexCoord0 * box;
    vec2 e = min(p, box - p);
    vec2 q = vec2(corner) - e;
    float d = min(e.x, e.y);
    if (q.x > 0.0 && q.y > 0.0) d = bow > 0.5 ? corner - length(q) : min(d, (e.x + e.y - corner) * 0.70710678);
    float px = max(fwidth(p.x), 1e-4);
    float inside = clamp(d / px + 0.5, 0.0, 1.0);
    float disc = 1.0 - smoothstep(reach * 0.86, reach, length(p - at));
    fragColor = color * inside * disc * qt_Opacity;
}
