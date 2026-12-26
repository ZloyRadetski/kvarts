#version 440
// The desktop's wallpaper comes through the login screen in one wide wave from where the password was typed. The same
// movement as kwin/unlock.
//   /usr/lib/qt6/bin/qsb --glsl "100 es,120,150" --hlsl 50 --msl 12 -o reveal.frag.qsb reveal.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float progress;
    vec2 size;
};
layout(binding = 1) uniform sampler2D source;

void main() {
    vec2 p = (qt_TexCoord0 - 0.5) * size;
    float far = length(p / size.y - vec2(0.0, 0.35)) / 1.25;
    float t = clamp(progress * 1.8 - min(far, 1.0) * 0.8, 0.0, 1.0);
    fragColor = texture(source, qt_TexCoord0) * smoothstep(0.0, 1.0, t) * qt_Opacity;
}
