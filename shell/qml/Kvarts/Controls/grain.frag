#version 440
// A picture of small rhombi (or discs), one in every cell of a grid. `map` has one block a cell: how large the grain
// is when lit (red), at which level it lights up (green), how large it is when not lit (blue), all in cells.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float cellSize;
    vec2 box;
    vec2 from;       // where the first cell begins
    vec2 cells;      // how many there are
    float level;
    float grow;      // 0..1: the picture arrives, the cells that light up first come first
    float bow;       // 1: discs
    vec4 color;
    vec4 endColor;   // the lit colour at the right side
    vec4 offColor;
};
layout(binding = 1) uniform sampler2D map;
void main() {
    vec2 g = (qt_TexCoord0 * box - from) / cellSize;
    vec2 c = floor(g);
    vec2 d = abs(g - c - 0.5);
    float px = max(fwidth(g.x), 1e-4);
    float within = step(0.0, c.x) * step(0.0, c.y) * step(c.x + 0.5, cells.x) * step(c.y + 0.5, cells.y);
    vec4 m = texture(map, (c + 0.5) / cells);
    // the edge of what is lit is a few cells soft
    float lit = clamp((level * 1.06 - m.g) / 0.06, 0.0, 1.0);
    float r = mix(m.b, m.r, lit) * clamp(grow * 1.6 - 0.6 * m.g, 0.0, 1.0);
    float cover = bow > 0.5 ? clamp((r * 0.84 - length(d)) / px + 0.5, 0.0, 1.0)
                            : clamp((r - d.x - d.y) / (px * 1.41421356) + 0.5, 0.0, 1.0);
    vec4 on = mix(color, endColor, clamp(qt_TexCoord0.x, 0.0, 1.0));
    fragColor = mix(offColor, on, lit) * cover * step(0.02, r) * within * qt_Opacity;
}
