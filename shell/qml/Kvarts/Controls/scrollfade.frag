#version 440
// The content of a list, melting away at its top and bottom (ScrollFade). `source` is premultiplied, so all of it is
// multiplied: the alpha goes, and no colour is laid over what is behind.
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o scrollfade.frag.qsb scrollfade.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float tall;         // of the list, px
    float above;        // how deep the fade at the top is, px; 0: none
    float below;
};
layout(binding = 1) uniform sampler2D source;
void main() {
    float y = qt_TexCoord0.y * tall;
    float a = smoothstep(0.0, max(above, 0.001), y) * smoothstep(0.0, max(below, 0.001), tall - y);
    fragColor = texture(source, qt_TexCoord0) * (a * qt_Opacity);
}
