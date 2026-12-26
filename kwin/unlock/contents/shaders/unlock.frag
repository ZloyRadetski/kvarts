#version 140

#include "colormanagement.glsl"

// The lock screen's last picture gives way to the desktop in one wide wave, first where the password was typed.
uniform sampler2D sampler;
uniform int textureWidth;
uniform int textureHeight;
uniform float animationProgress;

in vec2 texcoord0;
out vec4 fragColor;

void main() {
    vec2 size = vec2(textureWidth, textureHeight);
    vec2 p = (texcoord0 - 0.5) * size;
    float far = length(p / size.y - vec2(0.0, -0.35)) / 1.25;
    float t = clamp(animationProgress * 1.8 - min(far, 1.0) * 0.8, 0.0, 1.0);
    float keep = 1.0 - smoothstep(0.0, 1.0, t);
    vec4 tex = texture(sampler, texcoord0);
    fragColor = nitsToDestinationEncoding(sourceEncodingToNitsInDestinationColorspace(tex)) * keep;
}
