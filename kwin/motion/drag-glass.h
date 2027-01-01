// The background of a window is liquid glass while it is dragged or resized. kvarts-jelly.cpp has the window as a picture and bends
// it; the shader here takes the colours of its background (backs.h) out of that picture and puts glass in their place,
// so the glass bends with the window. Text, icons and photos stay. The glass itself is kwin/glass/liquid.h.
#pragma once

#include <core/colorspace.h>
#include <core/renderviewport.h>
#include <core/rendertarget.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <opengl/eglcontext.h>
#include <scene/borderradius.h>
#include <scene/windowitem.h>
#include <window.h>

#include <liquid.h>
#include <material.h>

#include <optional>
#include <unordered_map>

#include "backs.h"

namespace KWin::drag
{
inline const QByteArray vertex = QByteArrayLiteral(R"(#version 140
uniform mat4 modelViewProjectionMatrix;
uniform vec2 from;          // the window's corner in the captured picture
in vec2 position;
in vec2 texcoord;
out vec2 uv;
out vec2 at;
void main()
{
    gl_Position = modelViewProjectionMatrix * vec4(position, 0.0, 1.0);
    uv = texcoord;
    at = position + from;
}
)");

// KWin sets a uniform `saturation` of its own on the shader of a window: that of the glass gets another name
inline const QByteArray fragment = QByteArrayLiteral("#version 140\n#define saturation glassSaturation\n#include \"colormanagement.glsl\"\n" KVARTS_LIQUID R"(
uniform sampler2D own;      // the window with its shadow
uniform mat4 back;          // from its texture coordinates to 0…1, y down
uniform vec2 whole;         // its size
uniform vec4 frame;         // the window without the shadow: centre, half size
uniform vec4 modulation;
uniform vec4 backs[4];      // the colours of its background
uniform int count;
uniform float level;        // 0 = the window as it is, 1 = glass
uniform float spill;        // how much of the light beside the window falls onto its edge
uniform float keep;         // how much of its own colour the glass keeps
uniform vec3 white;         // in the colours of the output
in vec2 uv;

vec4 shown(vec4 c)
{
    return nitsToDestinationEncoding(sourceEncodingToNitsInDestinationColorspace(c));
}

float most(vec3 v)
{
    return max(v.r, max(v.g, v.b));
}

void main()
{
    vec4 w = texture(own, uv);
    vec2 p = (back * vec4(uv, 0.0, 1.0)).xy * whole - frame.xy;
    float corner = cut > 0.0 ? cut : radius;
    float d = distanceTo(p, frame.zw, corner);
    float part = clamp(0.5 - d, 0.0, 1.0) * level;
    if (part <= 0.0) {
        fragColor = shown(w) * modulation;
        return;
    }
    // Each point is a mix of the background and what stands on it. How much of the latter: all of it once the colour is
    // clearly another one, and never less than what the colour can be
    // mixed from, so soft edges of letters stay soft. (Near black and white that is next to nothing: hence 0.25.)
    vec3 c = min(w.rgb / max(w.a, 0.001), vec3(1.0));
    vec3 ground = vec3(0.0);
    float solid = 1.0;
    for (int i = 0; i < count; i++) {
        vec3 k = backs[i].rgb;
        vec3 need = mix((k - c) / max(k, vec3(0.25)), (c - k) / max(1.0 - k, vec3(0.25)), step(k, c));
        float s = clamp(max(smoothstep(0.02, 0.22, most(abs(c - k))), most(need)), 0.0, 1.0);
        if (s < solid) {
            solid = s;
            ground = k;
        }
    }
    float gone = (1.0 - solid) * part * (1.0 - keep);
    w = shown(vec4(clamp(c - ground * gone, 0.0, 1.0 - gone), 1.0 - gone) * w.a);

    vec2 n = outward(p, frame.zw, corner);
    // dark glass under a dark background, light glass under a light one, which carries dark text
    const vec3 weights = vec3(0.2126, 0.7152, 0.0722);
    float bright = smoothstep(0.45, 0.65, dot(ground, weights));
    vec3 g = toned(spilt(bent(p, frame.zw, d, n), d, n, px, spill), px, white.x, bright);
    // what is far from the window's own brightness is held back, or its text could not be read any more
    vec3 like = shown(vec4(ground, 1.0)).rgb;
    g = mix(g, like, 0.8 * clamp(abs(dot(g - like, weights)) / white.x, 0.0, 1.0));
    float rest = (1.0 - w.a) * part;
    vec4 all = vec4(w.rgb + g * rest, w.a + rest);
    all.rgb = mix(all.rgb, lit(all.rgb, d, n, px, white), part);
    fragColor = all * modulation;
}
)");

struct Look {
    liquid::Material material; // of the look in use: `dragged` in glass.json; without one there is no glass
    float keep = 0.05;         // of the window's own background colour, the user's to choose
};

/// one set for the whole effect; needs a current OpenGL context to make and to throw away
struct Shaders {
    std::unique_ptr<GLShader> down, up, window;

    static std::unique_ptr<Shaders> make()
    {
        auto *m = ShaderManager::instance();
        auto s = std::make_unique<Shaders>();
        s->down = m->loadShaderFromCode(liquid::vertex, liquid::down);
        s->up = m->loadShaderFromCode(liquid::vertex, liquid::up);
        s->window = m->generateCustomShader(ShaderTrait::MapTexture | ShaderTrait::Modulate | ShaderTrait::TransformColorspace, vertex, fragment);
        const auto works = [](const std::unique_ptr<GLShader> &shader, const char *uniform) {
            return shader && shader->uniformLocation(uniform) >= 0;
        };
        if (!works(s->down, "offset") || !works(s->up, "offset") || !works(s->window, "frame")) {
            qWarning("kvarts jelly: the shaders of the glass do not compile, windows stay as they are");
            return nullptr;
        }
        return s;
    }
};

/// of one window
class Glass
{
public:
    bool on = false;

    ~Glass()
    {
        if (!EglContext::currentContext()) {
            effects->makeOpenGLContextCurrent();
        }
    }

    bool gone() const
    {
        return !on && m_level <= 0;
    }

    void step(double seconds)
    {
        const double time = 0.18 * effects->animationTimeFactor();
        m_level = time <= 0 ? on : std::clamp(m_level + (on ? 1 : -1) * float(seconds / time), 0.0f, 1.0f);
    }

    /// Everything the shader needs for this picture of the window. Called from drawWindow, before the window is drawn.
    /// `slack`: how far the window bends out of its place. False: there is no glass in this picture.
    bool ready(const Shaders &s, const Look &look, const RenderTarget &target, const RenderViewport &viewport, const RenderView *view, EffectWindow *w,
               const WindowPaintData &data, double slack)
    {
        const liquid::Material &m = look.material;
        if (gone() || !view || !m.glass) {
            return false;
        }
        if (!m_colours) {
            m_colours = colours(w);
        }
        const double scale = viewport.scale();
        const RectF frame = w->frameGeometry().translated(data.xTranslation(), data.yTranslation()), outer = w->expandedGeometry();
        // a large plate is thicker, as in the shell; light falls in from what lies up to 30 px outside
        const float thick = liquid::thickness(std::min(frame.width(), frame.height()), m.depth);
        // quantize `around` upward in 64 px steps with high-water mark so spring `slack` changes
        // do not destroy and reallocate all 5+ GL textures & FBOs on every single drag frame
        const double rawAround = slack + (m.spill > 0 ? 32.0 : 0.0);
        const double stepped = std::ceil(std::max(64.0, rawAround) / 64.0) * 64.0;
        m_maxAround = std::max(m_maxAround, stepped);
        const double around = m_maxAround;
        const Rect capture = frame.adjusted(-around, -around, around, around).roundedOut().intersected(viewport.renderRect().roundedOut());
        if (m_colours->empty() || capture.width() < 1 || capture.height() < 1) {
            return false;
        }
        liquid::Backdrop &b = m_behind[view];
        bool fresh = false;
        if (!b.prepare(capture, std::min(1.0f, m.blur * thick), target.texture() ? target.texture()->internalFormat() : GL_RGBA8, fresh)) {
            return false;
        }
        b.framebuffers[0]->blitFromRenderTarget(target, viewport, capture, Rect(0, 0, capture.width(), capture.height()));
        if (b.levels) {
            GLVertexBuffer *vbo = GLVertexBuffer::streamingBuffer();
            vbo->reset();
            vbo->setAttribLayout(std::span(GLVertexBuffer::GLVertex2DLayout), sizeof(GLVertex2D));
            auto map = vbo->map<GLVertex2D>(6);
            if (!map) {
                return false;
            }
            liquid::quad(map->data(), RectF(0, 0, capture.width(), capture.height()), QSizeF(capture.width(), capture.height()));
            vbo->unmap();
            vbo->bindArrays();
            b.blur(s.down.get(), s.up.get(), vbo);
            vbo->unbindArrays();
        }

        // whole pixels, as OffscreenEffect places the window
        const auto px = [scale](double v) {
            return std::round(v * scale);
        };
        const RectF place = w->frameGeometry();
        const RectF taken = RectF(capture.x(), capture.y(), capture.width(), capture.height()).scaled(scale);
        const Rect pixels = taken.roundedOut();
        const float half[2] = {float((px(place.right()) - px(place.left())) / 2), float((px(place.bottom()) - px(place.top())) / 2)};
        const float most = std::min(half[0], half[1]);
        const auto [radius, cut] = corners(w);
        const auto encoded = [&](float v) {
            return ColorDescription::sRGB->mapTo(QVector3D(v, v, v), *target.colorDescription(), RenderingIntent::Perceptual);
        };
        const QVector3D white = encoded(1);
        const float dim = m.dim > 0 ? encoded(1 - m.dim).x() / std::max(white.x(), 0.001f) : 1;
        GLShader *g = s.window.get();
        ShaderBinder binder(g);
        g->setUniform("own", 0);
        g->setUniform("texUnit", unit);
        g->setUniform("from", QVector2D(px(place.x()) + data.xTranslation() * scale - pixels.x(), px(place.y()) + data.yTranslation() * scale - pixels.y()));
        g->setUniform("back", m_back);
        g->setUniform("whole", QVector2D(px(outer.right()) - px(outer.left()), px(outer.bottom()) - px(outer.top())));
        g->setUniform("frame", QVector4D(px(place.left()) - px(outer.left()) + half[0], px(place.top()) - px(outer.top()) + half[1], half[0], half[1]));
        for (size_t i = 0; i < m_colours->size(); ++i) {
            const backs::Colour &c = (*m_colours)[i];
            g->setUniform(QByteArray("backs[" + QByteArray::number(int(i)) + "]").constData(), QVector4D(c[0], c[1], c[2], 1));
        }
        g->setUniform("count", int(m_colours->size()));
        g->setUniform("level", m_level * m_level * (3 - 2 * m_level));
        g->setUniform("keep", look.keep);
        g->setUniform("white", white);
        g->setUniform("offset", 0.0f);
        g->setUniform("halfpixel", QVector2D(0.5 / b.result()->width(), 0.5 / b.result()->height()));
        g->setUniform("size", QVector2D(taken.width(), taken.height()));
        g->setUniform("radius", std::min(float(radius * scale), most));
        g->setUniform("cut", std::min(float(cut * scale), most));
        g->setUniform("ramp", 0.f); // the corners of windows are arcs, and the glass has the shape of the window
        g->setUniform("edge", std::min(float(m.edge * thick * scale), most));
        g->setUniform("refraction", m.refraction);
        g->setUniform("rim", m.rim);
        g->setUniform("spill", m.spill);
        g->setUniform("px", float(std::max(0.5, scale)));
        g->setUniform("dim", dim);
        g->setUniform("adapt", m.liquid ? 1.f : 0.f);
        g->setUniform("glassSaturation", m.saturation);
        glActiveTexture(GL_TEXTURE0 + unit);
        b.result()->bind();
        glActiveTexture(GL_TEXTURE0);
        return true;
    }

private:
    static constexpr int unit = 5; // a film in the window takes the first few for itself

    /// radius and cut of the corners that kwin/corners gives (see marked() in cut-shader.h), or those of the window
    static std::pair<double, double> corners(EffectWindow *w)
    {
        const Item *box = w->windowItem() ? w->windowItem()->windowContainer() : nullptr;
        const BorderRadius r = box ? box->borderRadius() : BorderRadius();
        if (r.topLeft() == r.bottomRight() && r.topRight() == r.bottomLeft() && r.topRight() > r.topLeft() + 1) {
            const double scale = w->window()->targetScale() > 0 ? w->window()->targetScale() : 1;
            const double a = std::round(r.topLeft() * scale), b = std::round(r.topRight() * scale);
            return {0, (a - 1 + (b - a - 4) / 8) / scale};
        }
        return {r.isNull() ? w->window()->borderRadius().topLeft() : r.topLeft(), 0};
    }

    /// Draws the window once, small, and reads it back. This waits for the graphics card, so once for each time it is
    /// taken: a background seldom changes in a hand.
    std::vector<backs::Colour> colours(EffectWindow *w)
    {
        const RectF frame = w->frameGeometry();
        const double scale = std::min(1.0, 96 / std::max({frame.width(), frame.height(), 1.0}));
        const QSize size(std::max(1, int(frame.width() * scale)), std::max(1, int(frame.height() * scale)));
        auto texture = GLTexture::allocate(GL_RGBA8, size);
        if (!texture) {
            return {};
        }
        // OffscreenEffect turns its picture the same way
        texture->setContentTransform(OutputTransform::Normal);
        m_back = texture->matrix(NormalizedCoordinates).inverted();
        GLFramebuffer framebuffer(texture.get());
        if (!framebuffer.valid()) {
            return {};
        }
        RenderTarget target(&framebuffer);
        RenderViewport viewport(frame, scale, target, QPoint());
        GLFramebuffer::pushFramebuffer(&framebuffer);
        glClearColor(0, 0, 0, 0);
        glClear(GL_COLOR_BUFFER_BIT);
        WindowPaintData data;
        const bool drawn = effects->drawWindow(target, viewport, w, Effect::PAINT_WINDOW_TRANSFORMED | Effect::PAINT_WINDOW_TRANSLUCENT, Region::infinite(), data);
        std::vector<uint8_t> pixels(size_t(size.width()) * size.height() * 4);
        glPixelStorei(GL_PACK_ALIGNMENT, 4);
        glReadPixels(0, 0, size.width(), size.height(), GL_RGBA, GL_UNSIGNED_BYTE, pixels.data());
        GLFramebuffer::popFramebuffer();
        return drawn ? backs::find(pixels.data(), pixels.size() / 4) : std::vector<backs::Colour>();
    }

    float m_level = 0;
    double m_maxAround = 64.0;
    std::optional<std::vector<backs::Colour>> m_colours;
    QMatrix4x4 m_back;
    std::unordered_map<const RenderView *, liquid::Backdrop> m_behind; // a screen and a recording never share one
};
}
