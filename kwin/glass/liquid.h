// The glass itself, for every KWin effect that draws it: kvarts-glass.cpp (under the surfaces of the shell) and
// kwin/motion/kvarts-jelly.cpp (a window while it is dragged). The passes of the blur, the maths of the lens and the
// pictures of what is behind. Where it comes from is in the head of kvarts-glass.cpp and in THIRD-PARTY.md.
#pragma once

#include <core/rect.h>
#include <opengl/glframebuffer.h>
#include <opengl/glshader.h>
#include <opengl/glshadermanager.h>
#include <opengl/gltexture.h>
#include <opengl/glvertexbuffer.h>

#include <QByteArray>
#include <QMatrix4x4>
#include <QVector2D>

#include <algorithm>
#include <cmath>
#include <memory>
#include <vector>

namespace KWin::liquid
{
// KWin puts its own header in place of the #version line on OpenGL ES
inline const QByteArray vertex = QByteArrayLiteral(R"(#version 140
uniform mat4 modelViewProjectionMatrix;
in vec2 position;
in vec2 texcoord;
out vec2 uv;
out vec2 at;
void main()
{
    gl_Position = modelViewProjectionMatrix * vec4(position, 0.0, 1.0);
    uv = texcoord;
    at = position;
}
)");

// dual Kawase, as in KWin's blur
inline const QByteArray down = QByteArrayLiteral(R"(#version 140
uniform sampler2D texUnit;
uniform float offset;
uniform vec2 halfpixel;
in vec2 uv;
out vec4 fragColor;
void main()
{
    vec4 sum = texture(texUnit, uv) * 4.0;
    sum += texture(texUnit, uv - halfpixel * offset);
    sum += texture(texUnit, uv + halfpixel * offset);
    sum += texture(texUnit, uv + vec2(halfpixel.x, -halfpixel.y) * offset);
    sum += texture(texUnit, uv - vec2(halfpixel.x, -halfpixel.y) * offset);
    fragColor = sum / 8.0;
}
)");

inline const QByteArray up = QByteArrayLiteral(R"(#version 140
uniform sampler2D texUnit;
uniform float offset;
uniform vec2 halfpixel;
in vec2 uv;
out vec4 fragColor;
void main()
{
    vec4 sum = texture(texUnit, uv + vec2(-halfpixel.x * 2.0, 0.0) * offset);
    sum += texture(texUnit, uv + vec2(-halfpixel.x, halfpixel.y) * offset) * 2.0;
    sum += texture(texUnit, uv + vec2(0.0, halfpixel.y * 2.0) * offset);
    sum += texture(texUnit, uv + vec2(halfpixel.x, halfpixel.y) * offset) * 2.0;
    sum += texture(texUnit, uv + vec2(halfpixel.x * 2.0, 0.0) * offset);
    sum += texture(texUnit, uv + vec2(halfpixel.x, -halfpixel.y) * offset) * 2.0;
    sum += texture(texUnit, uv + vec2(0.0, -halfpixel.y * 2.0) * offset);
    sum += texture(texUnit, uv + vec2(-halfpixel.x, -halfpixel.y) * offset) * 2.0;
    fragColor = sum / 12.0;
}
)");

// What a shader of glass begins with, after its #version line. `at` is in device pixels from the corner of the captured
// picture, y down.
#define KVARTS_LIQUID R"(
uniform sampler2D texUnit;
uniform float offset;       // of the last upsample; 0 = the picture as it is
uniform vec2 halfpixel;
uniform vec2 size;          // of the captured picture
uniform float radius;
uniform float cut;          // > 0: chamfered corners instead of round ones
uniform float ramp;         // > 0: round corners are continuous, see `cornered`
uniform float edge;
uniform float refraction;
uniform float rim;
uniform float px;           // a logical pixel
uniform float dim;          // a factor, for what is white
uniform float adapt;        // > 0: darkens what is bright only
uniform float saturation;
in vec2 at;
out vec4 fragColor;

// the picture behind `shift` away from here, roughly
vec3 glance(vec2 shift)
{
    vec2 p = at + shift;
    return texture(texUnit, clamp(vec2(p.x, size.y - p.y) / size, 0.0, 1.0)).rgb;
}

// the same with the last step of the blur
vec3 seen(vec2 shift)
{
    vec2 p = at + shift;
    vec2 uv = clamp(vec2(p.x, size.y - p.y) / size, 0.0, 1.0);
    if (offset <= 0.0) {
        return texture(texUnit, uv).rgb;
    }
    vec3 sum = texture(texUnit, uv + vec2(-halfpixel.x * 2.0, 0.0) * offset).rgb;
    sum += texture(texUnit, uv + vec2(-halfpixel.x, halfpixel.y) * offset).rgb * 2.0;
    sum += texture(texUnit, uv + vec2(0.0, halfpixel.y * 2.0) * offset).rgb;
    sum += texture(texUnit, uv + vec2(halfpixel.x, halfpixel.y) * offset).rgb * 2.0;
    sum += texture(texUnit, uv + vec2(halfpixel.x * 2.0, 0.0) * offset).rgb;
    sum += texture(texUnit, uv + vec2(halfpixel.x, -halfpixel.y) * offset).rgb * 2.0;
    sum += texture(texUnit, uv + vec2(0.0, -halfpixel.y * 2.0) * offset).rgb;
    sum += texture(texUnit, uv + vec2(-halfpixel.x, -halfpixel.y) * offset).rgb * 2.0;
    return sum / 12.0;
}

// ---- corner shape: the same text in kwin/glass/liquid.h, glass.frag, lens.frag, cut.frag and glow.frag (a test compares them)
// A box with round corners of radius `r`: `q` is how far a point lies past the two sides nearest to it (below zero inside
// of them), `least` half the shorter side of the box. Gives the distance to the edge, below zero inside.
// `ramp` > 0: the corner is continuous, as Apple's: it leaves the straight side up to 1.42 r from the end and its curvature
// grows from nothing (a superellipse), and at 45 degrees it passes where the arc does. Where there is no room for that it
// turns back into the arc, so capsules and circles stay what they are.
float cornered(vec2 q, float r, float least, float ramp)
{
    float far = ramp > 0.0 ? max(r, min(r * 1.4198, least)) : r;
    float deep = min(max(q.x, q.y) + far, 0.0);
    vec2 o = max(q + far, 0.0);
    if (far <= r) {
        return deep + length(o) - r;
    }
    float m = max(o.x, o.y);
    if (m <= 0.0) {
        return deep - far;
    }
    float power = -0.693147 / log(1.0 - 0.292893 * r / far); // 3 with all the room, 2 is the arc
    float len = m * pow(pow(o.x / m, power) + pow(o.y / m, power), 1.0 / power);
    // the length grows unlike the distance does between the sides: undone towards the edge, where a line is drawn
    float steep = length(pow(o / len, vec2(power - 1.0)));
    return (deep + len - far) / mix(1.0, steep, clamp(len / far, 0.0, 1.0));
}
// ---- end of corner shape

// ---- liquid glass: this part is the same text in kwin/glass/liquid.h and in glass.frag (a test compares them).
// The bending is `snellsRefraction` of kwin-effects-glass, the two lights of the edge are those of liquid-glass-studio
// (MIT, (c) 2024 Charles Yin); see THIRD-PARTY.md. `p` is from the centre of the plate, `d` the distance to its edge,
// below zero inside, `px` one logical pixel.
float distanceTo(vec2 p, vec2 most, float corner)
{
    if (cut > 0.0) {
        vec2 q = abs(p) - most;
        return max(max(q.x, q.y), (q.x + q.y + corner) * 0.70710678);
    }
    return cornered(abs(p) - most, corner, min(most.x, most.y), ramp);
}

// the direction out of the plate: of a rounder one and taken wide, so that the diagonals of the corners do not show
vec2 outward(vec2 p, vec2 most, float corner)
{
    float least = min(most.x, most.y);
    float r = cut > 0.0 ? corner : clamp(corner * 2.0, min(64.0, least), min(128.0, least));
    float e = max(1.0, min(edge * 0.75, r * 0.6));
    vec2 g = vec2(distanceTo(p + vec2(e, 0.0), most, r) - distanceTo(p - vec2(e, 0.0), most, r),
                  distanceTo(p + vec2(0.0, e), most, r) - distanceTo(p - vec2(0.0, e), most, r));
    return length(g) > 0.001 ? normalize(g) : vec2(0.0);
}

// what is behind, seen through a lens that is thick in the middle and round at the edge; `moved` is where that lies
vec2 moved = vec2(0.0);
vec3 bent(vec2 p, vec2 most, float d, vec2 n)
{
    float least = min(most.x, most.y);
    if (refraction <= 0.0 || edge <= 0.0 || n == vec2(0.0)) {
        return seen(vec2(0.0));
    }
    float band = clamp(edge, 0.1, least * 0.9);
    float s = smoothstep(0.0, 1.0, 1.0 - clamp(-d / band, 0.0, 1.0));
    float concave = 1.0 - sqrt(max(1.0 - s, 0.0));
    float lens = concave * band * 1.5 * refraction;
    // the bevel, a little stronger towards the corners
    vec2 place = p / (2.0 * most);
    vec2 shift = -(n + place * concave * dot(place, place) * 8.0) * lens;
    // the body of the glass bends as well, softly and further in, but never past the other edge
    float reach = min(edge * 2.0, least);
    float deep = 1.0 - clamp(-d / reach, 0.0, 1.0);
    vec2 room = (most + sign(n) * p) / max(abs(n), vec2(0.001));
    shift -= n * min(edge * 0.25 * refraction, max(min(room.x, room.y), 0.0) * 0.85) * (1.0 - sqrt(max(1.0 - deep * deep, 0.0)));
    // Snell's law, and red bends more than blue
    vec3 ray = refract(vec3(0.0, 0.0, -1.0), normalize(vec3(n * concave, 1.0)), 1.0 / (1.0 + refraction));
    vec2 along = length(ray.xy) > 0.001 ? normalize(ray.xy) * lens * 0.4 : vec2(0.0);
    float far = length(shift + along), limit = least * 1.6;
    float fit = far > limit ? limit / far : 1.0;
    moved = (shift + along) * fit;
    vec3 c = seen(moved);
    if (concave > 0.002) {
        c.r = seen((shift + along * 1.2) * fit).r;
        c.b = seen((shift + along * 0.8) * fit).b;
    }
    return c;
}

// Light from beside the plate falls onto its edge: colour of what lies up to 30 px outside, fading out inwards. It only adds,
// and `toned` comes after it, so text on the plate stays as readable as before.
vec3 spilt(vec3 c, float d, vec2 n, float px, float share)
{
    float into = exp(min(d, 0.0) / (16.0 * px));
    if (share <= 0.0 || into < 0.02 || n == vec2(0.0)) {
        return c;
    }
    vec2 side = vec2(-n.y, n.x) * 12.0 * px;
    vec2 out1 = n * (8.0 * px - d), out2 = n * (20.0 * px - d);
    vec3 beside = (glance(out1) * 2.0 + glance(out1 + side) + glance(out1 - side) + glance(out2 + side) + glance(out2 - side)) / 6.0;
    return c + max(beside - c, 0.0) * share * into;
}

// Colourful, and never brighter than `dim` of white, so that text on it can be read. Liquid glass leaves dark pictures as they
// are and holds back the bright ones only. It goes by what is around as well, so letters behind it keep their contrast and
// do not all come out as the same grey. Frosted glass darkens all alike.
// `bright`: 0 dark glass, 1 light glass, which carries dark text. That is the same in the negative: it leaves bright pictures as
// they are and lifts the dark ones, so that nothing is darker than 1 - `dim`.
vec3 toned(vec3 c, float px, float white, float bright)
{
    const vec3 weights = vec3(0.2126, 0.7152, 0.0722);
    c = max(mix(vec3(dot(c, weights)), c, saturation), 0.0);
    if (adapt <= 0.0) {
        return c * dim;
    }
    vec3 near = vec3(0.0), far = vec3(0.0);
    for (int i = 0; i < 8; i++) {
        float a = float(i) * 0.7853982, r = (i / 2 * 2 == i ? 30.0 : 16.0) * px;
        vec3 one = glance(moved + r * vec2(cos(a), sin(a)));
        near += one * one / 8.0;
        one = max(vec3(white) - one, 0.0);
        far += one * one / 8.0;
    }
    float light = sqrt(max(dot(c * c, weights), dot(near, weights))) / white; // about what the eye sees
    float most = max(dim, 0.05), strength = 1.0 / (most * most) - 1.0;
    vec3 dark = c / sqrt(1.0 + light * light * strength);
    if (bright <= 0.0) {
        return dark;
    }
    vec3 lack = max(vec3(white) - c, 0.0);
    float shade = sqrt(max(dot(lack * lack, weights), dot(far, weights))) / white;
    return mix(dark, c + lack * (1.0 - 1.0 / sqrt(1.0 + shade * shade * strength)), bright);
}

// the light on the edge: a soft one all around and a bright line from the top left with its echo at the bottom right
vec3 lit(vec3 c, float d, vec2 n, float px, vec3 white)
{
    float into = 1.2 + min(d, 0.0) / px * 0.185;
    if (rim <= 0.0 || into <= 0.0) {
        return c;
    }
    float soft = clamp(pow(into, 5.0), 0.0, 1.0);
    float side = dot(n, vec2(-0.6, -0.8));
    float glare = clamp(side * side * (side > 0.0 ? 1.08 : 0.86), 0.0, 1.0);
    // it takes a part of the colour behind
    vec3 colour = mix(white, white * c / max(max(c.r, max(c.g, c.b)), 0.001), 0.3);
    return mix(c, colour, rim * soft * (0.14 + 0.86 * glare));
}
// ---- end of liquid glass
)"

/// A large plate is thicker than a small one: it bends further in, blurs more and stands higher. `least` is the shorter side
/// in logical pixels, `depth` how much of this the material wants. The same in GlassOver.qml
inline float thickness(float least, float depth)
{
    const float s = std::clamp((least - 48) / 372, 0.0f, 1.0f);
    return 1 + depth * (s * s * (3 - 2 * s) * 0.4f - 0.2f);
}

/// `blur` is 0..1
inline int levelsFor(float blur)
{
    return blur <= 0 ? 0 : std::clamp(int(std::ceil(blur * 4)), 1, 4);
}

inline float offsetFor(float blur)
{
    constexpr float OFFSETS[4][2] = {{1, 2}, {2, 3}, {2, 5}, {3, 8}};
    const int levels = levelsFor(blur);
    return levels ? OFFSETS[levels - 1][0] + (OFFSETS[levels - 1][1] - OFFSETS[levels - 1][0]) * (blur * 4 - (levels - 1)) : 0;
}

/// two triangles; `of` is the size of the picture that lies on them
inline GLVertex2D *quad(GLVertex2D *v, const RectF &r, const QSizeF &of)
{
    const auto vertex = [&](double x, double y) {
        *v++ = GLVertex2D{QVector2D(x, y), QVector2D(x / of.width(), 1 - y / of.height())};
    };
    vertex(r.left(), r.top());
    vertex(r.right(), r.bottom());
    vertex(r.left(), r.bottom());
    vertex(r.left(), r.top());
    vertex(r.right(), r.top());
    vertex(r.right(), r.bottom());
    return v;
}

/// The pictures of what is behind: [0] as it is, [1..levels] are Kawase steps, `blurred` holds the final upsampled result
/// so the glass shader samples `seen()` in 1 bilinear fetch instead of 8 (24 -> 3 fetches in `bent()`).
struct Backdrop {
    std::vector<std::unique_ptr<GLTexture>> textures;
    std::vector<std::unique_ptr<GLFramebuffer>> framebuffers;
    std::unique_ptr<GLTexture> blurred;
    std::unique_ptr<GLFramebuffer> blurredFbo;
    Rect capture; // where it lies, logical pixels
    int levels = -1;
    float offset = 0;

    /// makes the pictures for a place; `fresh` tells whether they are new, false: there are none
    bool prepare(const Rect &where, float blur, GLenum format, bool &fresh)
    {
        const int wanted = levelsFor(blur);
        fresh = textures.empty() || capture.size() != where.size() || levels != wanted || textures[0]->internalFormat() != format;
        capture = where;
        levels = wanted;
        offset = offsetFor(blur);
        if (fresh && !allocate(format)) {
            textures.clear();
            framebuffers.clear();
            blurredFbo.reset();
            blurred.reset();
            return false;
        }
        return true;
    }

    GLTexture *result() const
    {
        return levels && blurred ? blurred.get() : textures[0].get();
    }

    /// textures[0] down to textures[levels] and back up to `blurred` (leaving textures[0] untouched for partial blits);
    /// the first six vertices cover the whole capture
    void blur(GLShader *down, GLShader *up, GLVertexBuffer *vbo)
    {
        QMatrix4x4 projection;
        projection.ortho(QRectF(0, 0, capture.width(), capture.height()));
        const auto pass = [&](GLShader *shader, GLTexture *read, GLFramebuffer *write) {
            shader->setUniform("halfpixel", QVector2D(0.5 / read->width(), 0.5 / read->height()));
            read->bind();
            GLFramebuffer::pushFramebuffer(write);
            vbo->draw(GL_TRIANGLES, 0, 6);
            GLFramebuffer::popFramebuffer();
        };
        glDisable(GL_BLEND);
        for (GLShader *shader : {down, up}) {
            ShaderBinder binder(shader);
            shader->setUniform("modelViewProjectionMatrix", projection);
            shader->setUniform("offset", offset);
            if (shader == down) {
                for (int i = 1; i <= levels; ++i) {
                    pass(shader, textures[i - 1].get(), framebuffers[i].get());
                }
            } else {
                for (int i = levels; i > 1; --i) {
                    pass(shader, textures[i].get(), framebuffers[i - 1].get());
                }
                if (levels >= 1 && blurredFbo) {
                    pass(shader, textures[1].get(), blurredFbo.get());
                }
            }
        }
    }

private:
    bool allocate(GLenum format)
    {
        framebuffers.clear();
        textures.clear();
        blurredFbo.reset();
        blurred.reset();
        for (int i = 0; i <= levels; ++i) {
            auto texture = GLTexture::allocate(format, QSize(std::max(1, capture.width() >> i), std::max(1, capture.height() >> i)));
            if (!texture) {
                return false;
            }
            texture->setFilter(GL_LINEAR);
            texture->setWrapMode(GL_CLAMP_TO_EDGE);
            auto framebuffer = std::make_unique<GLFramebuffer>(texture.get());
            if (!framebuffer->valid()) {
                return false;
            }
            GLFramebuffer::pushFramebuffer(framebuffer.get());
            glClearColor(0, 0, 0, 1);
            glClear(GL_COLOR_BUFFER_BIT);
            GLFramebuffer::popFramebuffer();
            textures.push_back(std::move(texture));
            framebuffers.push_back(std::move(framebuffer));
        }
        if (levels >= 1) {
            blurred = GLTexture::allocate(format, QSize(std::max(1, capture.width()), std::max(1, capture.height())));
            if (!blurred) {
                return false;
            }
            blurred->setFilter(GL_LINEAR);
            blurred->setWrapMode(GL_CLAMP_TO_EDGE);
            blurredFbo = std::make_unique<GLFramebuffer>(blurred.get());
            if (!blurredFbo->valid()) {
                return false;
            }
            GLFramebuffer::pushFramebuffer(blurredFbo.get());
            glClearColor(0, 0, 0, 1);
            glClear(GL_COLOR_BUFFER_BIT);
            GLFramebuffer::popFramebuffer();
        }
        return true;
    }
};
}
