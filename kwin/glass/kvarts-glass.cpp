// Glass under the surfaces of the Kvarts shell: frosted (blur) or liquid (blur, refraction at the edge, rim).
//
// The blur region a surface asks for (ext-background-effect) says where. The shape of each plate is drawn here from a
// signed distance function, so the rectangles of the region never show. How it looks comes from
// $KVARTS_RUNTIME_DIR/glass.json (lengths in logical pixels, "off": true switches everything off):
//   { "materials": { "panel": { "kind": "glass|frosted", "blur": 0..1, "refraction": 0..1, "edge": px, "dim": 0..1,
//                               "saturation": 0..2, "rim": 0..1, "tint": "#rrggbb", "opacity": 0..1,
//                               "shadow": 0..1, "spill": 0..1, "depth": 0..1, "flip": 0..1 } },
//     "surfaces": { "<layer scope>": { "material": "panel", "radius": px, "cut": px, "plates": [[x,y,w,h]] } },
//     "popups": { "material": "menu" }, "windows": { "material": "panel" }, "cut": false, "continuous": false, "fade": 160,
//     "dragged": { one material } }, for the windows of programs: kwin/motion reads it, not this effect.
// The shell asks for blur only under a plate it has painted thin, as glass. Where the material named here for its surface is
// not glass, the plate is one of another material (a menu card in an ordinary window): the glass of a menu is drawn.
// A material without "tint" or "opacity" tints nothing. Popups and ordinary windows of the shell get glass too.
// Without "radius" and "cut" in its entry, the corners of each plate are measured from the region: a rounded rectangle
// comes as a staircase, and the area it lacks tells the radius. "cut": true makes those corners 45° cuts.
// "continuous": true draws round corners with a curvature that grows from the straight side (`cornered` in liquid.h). The
// region is still one of arcs, so the radius is measured as before; only the shape drawn from it changes.
// Glass comes in over "fade" ms when a surface gets a region: the lens and the light on its edge grow, it does not only
// become less clear. It goes the same way, faster, when the region becomes empty.
// The picture behind is taken wider than the plate (`marginOf`) for the shadow and for the light from beside the plate.
// Under a full screen window nothing is drawn or computed; surfaces above it keep their glass.
// "flip" > 0: the glass turns light when what is behind the surface is brighter than that on the whole, and dark again when it
// is a little darker (`BACK`). The surface has to turn its own colours with it, so $KVARTS_RUNTIME_DIR/glass-light tells:
// { "<layer scope>@<output>": 1 } for each surface that is light now. How bright it is behind is read from the smallest of
// the blurred pictures, at most every LOOK ms and only after that picture has changed; nothing waits for the GPU.
// While loaded and working, $KVARTS_RUNTIME_DIR/glass-active exists: without it the shell draws denser surfaces.
//
// "dim" of frosted glass darkens everything alike. Liquid glass is as clear as the picture behind it is dark, and what is
// white comes through at 1 - dim: text stays readable and the picture keeps its colours.
//
// The dual Kawase passes, the refraction and the handling of the textures are taken from kwin-effects-glass
// (https://github.com/4v3ngR/kwin-effects-glass, commit a589608; authors: the KWin development team, taj_ny,
// DaddelZeit, iGerman00, 4v3ngR and contributors), a fork of KWin's blur effect. GPL-2.0-or-later, used here under
// GPL-3.0-or-later. The light on the edge is that of liquid-glass-studio (https://github.com/iyinchao/liquid-glass-studio,
// Copyright (c) 2024 Charles Yin, MIT; the licence is in THIRD-PARTY.md).
#include <core/colorspace.h>
#include <core/rendertarget.h>
#include <core/renderviewport.h>
#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <layershellv1window.h>
#include <opengl/glframebuffer.h>
#include <opengl/glshader.h>
#include <opengl/glshadermanager.h>
#include <opengl/gltexture.h>
#include <opengl/glvertexbuffer.h>
#include <scene/backgroundeffectitem.h>
#include <scene/scene.h>
#include <scene/windowitem.h>
#include <scene/workspacescene.h>
#include <wayland/backgroundeffect_v1.h>
#include <wayland/layershell_v1.h>
#include <wayland/surface.h>
#include <wayland_server.h>
#include <window.h>
#include <workspace.h>

#include "liquid.h"
#include "material.h"
#include "shell-window.h"

#include <KPluginFactory>
#include <QPointer>
#include <QColor>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileSystemWatcher>
#include <QHash>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSaveFile>
#include <QStandardPaths>
#include <QTimer>

#include <algorithm>
#include <cmath>
#include <deque>
#include <memory>
#include <set>
#include <unordered_map>
#include <vector>

namespace KWin
{

// KWin does not export LayerShellV1Window::shellSurface(), and nothing else tells the namespace of a panel. An explicit
// instantiation may name a private member; should KWin drop it, this does not compile instead of misbehaving.
LayerSurfaceV1Interface *surfaceOf(const LayerShellV1Window *w);
template<LayerSurfaceV1Interface *LayerShellV1Window::*member>
struct Reach {
    friend LayerSurfaceV1Interface *surfaceOf(const LayerShellV1Window *w)
    {
        return w->*member;
    }
};
template struct Reach<&LayerShellV1Window::m_shellSurface>;

// the pass to the screen
static const QByteArray s_glass = QByteArrayLiteral("#version 140\n" KVARTS_LIQUID R"(
uniform vec4 plate;         // centre, half size
uniform vec4 tint;          // in the colours of the output
uniform vec3 white;         // ordinary white, the same
uniform float opacity;
uniform float spill;
uniform float shadow;       // > 0: draws the shadow around the plate and not the plate
uniform float reach;        // of the shadow
uniform float bright;       // 0 dark glass, 1 light glass
void main()
{
    vec2 p = at - plate.xy;
    float corner = cut > 0.0 ? cut : radius;
    float d = distanceTo(p, plate.zw, corner);
    if (shadow > 0.0) {
        if (d <= -0.5) {
            discard;
        }
        // two of them: a wide one that lies lower and a narrow one that marks the edge
        float wide = clamp(1.0 - (distanceTo(p - vec2(0.0, reach * 0.25), plate.zw, corner) + reach * 0.2) / (reach * 0.95), 0.0, 1.0);
        float close = clamp(1.0 - d / (reach * 0.22), 0.0, 1.0);
        // deeper over what is bright; the colours behind bleed into it
        vec3 under = seen(vec2(0.0));
        float light = clamp(sqrt(max(dot(under, vec3(0.2126, 0.7152, 0.0722)), 0.0) / white.x), 0.0, 1.0);
        float a = shadow * (wide * wide * 0.62 + close * close * 0.18) * (0.45 + 0.55 * light) * clamp(d + 0.5, 0.0, 1.0) * opacity;
        fragColor = vec4(under * under / white.x * 0.35 * a, a);
        return;
    }
    float mask = clamp(0.5 - d, 0.0, 1.0);
    if (mask <= 0.0) {
        fragColor = vec4(0.0);
        return;
    }
    vec2 n = outward(p, plate.zw, corner);
    vec3 c = toned(spilt(bent(p, plate.zw, d, n), d, n, px, spill), px, white.x, bright);
    c = lit(mix(c, tint.rgb, tint.a), d, n, px, white);
    float a = mask * opacity;
    fragColor = vec4(c * a, a);
}
)");

class KvartsGlass : public Effect
{
    Q_OBJECT
public:
    KvartsGlass()
    {
        const QString dir = liquid::runtimeDir();
        QDir().mkpath(dir);
        m_file = dir + QStringLiteral("/glass.json");
        m_active = dir + QStringLiteral("/glass-active");
        m_lights = dir + QStringLiteral("/glass-light");
        QFile::remove(m_active);
        QFile::remove(m_lights);
        m_look.setSingleShot(true);
        connect(&m_look, &QTimer::timeout, this, &KvartsGlass::look);

        m_down = ShaderManager::instance()->loadShaderFromCode(liquid::vertex, liquid::down);
        m_up = ShaderManager::instance()->loadShaderFromCode(liquid::vertex, liquid::up);
        m_glass = ShaderManager::instance()->loadShaderFromCode(liquid::vertex, s_glass);
        m_valid = m_down && m_down->uniformLocation("offset") >= 0 && m_up && m_up->uniformLocation("offset") >= 0 && m_glass && m_glass->uniformLocation("plate") >= 0;
        if (!m_valid) {
            qWarning("kvarts glass: the shaders do not compile");
            return;
        }

        m_time.start();
        loadConfig();
        m_watcher.addPath(dir);
        watchFile();
        connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, &KvartsGlass::reload);
        connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, &KvartsGlass::reload);

        connect(effects, &EffectsHandler::windowAdded, this, &KvartsGlass::watch);
        connect(effects, &EffectsHandler::windowDeleted, this, &KvartsGlass::forget);
        connect(effects, &EffectsHandler::stackingOrderChanged, this, [this] { m_stackingAt = ++m_clock; });
        for (EffectWindow *w : effects->stackingOrder()) {
            watch(w);
        }

        if (auto *manager = backgroundEffects()) {
            manager->addBlurCapability();
            m_capability = true;
        }
        QFile active(m_active);
        m_valid = m_capability && active.open(QIODevice::WriteOnly);
        effects->addRepaintFull();
    }

    ~KvartsGlass() override
    {
        QFile::remove(m_active);
        QFile::remove(m_lights);
        effects->makeOpenGLContextCurrent();
        m_tones.clear();
        m_windows.clear();
        if (m_capability) {
            if (auto *manager = backgroundEffects()) {
                manager->removeBlurCapability();
            }
        }
        effects->addRepaintFull();
    }

    static bool supported()
    {
        return effects->isOpenGLCompositing();
    }

    /// before KWin's blur (20), which must not blur under our glass once more
    int requestedEffectChainPosition() const override
    {
        return 19;
    }

    bool isActive() const override
    {
        return m_valid && !m_off && !m_windows.empty() && !effects->isScreenLocked();
    }

    /// KWin's default is true; nothing is painted over a full screen window here
    bool blocksDirectScanout() const override
    {
        return false;
    }

    /// for tests: `qdbus org.kde.KWin /Effects debug kvartsglass ""`; with KVARTS_GLASS_TIME set, `us` sums what the
    /// glass cost, the GPU waited for
    QString debug(const QString &what) const override
    {
        if (what == QLatin1String("plates")) {
            QString out;
            for (const auto &[w, g] : m_windows) {
                for (const Plate &p : g.plates) {
                    out += QStringLiteral("%1 %2 level=%9 %3,%4 %5x%6 radius=%7 cut=%8\n").arg(g.scope, g.surface.material)
                        .arg(p.box.x()).arg(p.box.y()).arg(p.box.width()).arg(p.box.height()).arg(p.radius, 0, 'f', 1).arg(p.cut, 0, 'f', 1).arg(level(g), 0, 'f', 2);
                }
            }
            for (const auto &[w, t] : m_tones) {
                out += QStringLiteral("%1 behind=%2 bright=%3\n").arg(t.place).arg(t.behind, 0, 'f', 3).arg(brightness(t), 0, 'f', 2);
            }
            return out;
        }
        size_t plates = 0, fading = 0;
        for (const auto &[w, g] : m_windows) {
            plates += g.plates.size();
            fading += g.moving;
        }
        return QStringLiteral("surfaces=%1 plates=%2 draws=%3 blurs=%4 covered=%5 us=%6 fading=%7 hidden=%8")
            .arg(m_windows.size()).arg(plates).arg(m_draws).arg(m_blurs).arg(m_covered).arg(m_spent / 1000).arg(fading).arg(m_hidden.size());
    }

    void prePaintScreen(ScreenPrePaintData &data) override
    {
        m_view = data.view;
        // a frame this effect asked for itself: what is behind has not changed just because no window has
        m_ownFrame = m_ownFrames.erase(data.view) > 0;
        findHidden(data.view);
        effects->prePaintScreen(data);
    }

    /// keeps the fades going; nothing is asked for once they are over
    void postPaintScreen() override
    {
        for (auto it = m_windows.begin(); it != m_windows.end();) {
            const EffectWindow *w = it->first;
            Glass &g = it->second;
            const auto tone = m_tones.find(w);
            const bool turning = tone != m_tones.end() && tone->second.turning;
            if (!g.moving && !turning) {
                ++it;
                continue;
            }
            const bool formed = level(g) == (g.leaving ? 0 : 1);
            const bool turned = !turning || brightness(tone->second) == (tone->second.light ? 1 : 0);
            const bool done = formed && turned;
            const RectF area = areaOf(w, g);
            // the last step is asked for wherever this screen is: another one may show the surface
            if (done || (m_view && !m_hidden.contains(w) && area.intersects(m_view->viewport()))) {
                effects->addRepaint(area);
                m_ownFrames.insert(m_view);
            }
            if (turned && turning) {
                tone->second.turning = false;
            }
            if (formed && g.leaving) {
                effects->makeOpenGLContextCurrent();
                it = m_windows.erase(it);
                continue;
            }
            g.moving = g.moving && !formed;
            ++it;
        }
        effects->postPaintScreen();
    }

    void prePaintWindow(RenderView *view, EffectWindow *w, WindowPrePaintData &data) override
    {
        effects->prePaintWindow(view, w, data);
        // what lies under the plates has to be painted
        if (m_windows.contains(w) && !m_hidden.contains(w)) {
            data.setTranslucent();
        }
    }

    bool paintScreen(const RenderTarget &target, const RenderViewport &viewport, int mask, const Region &region, LogicalOutput *screen) override
    {
        m_screenTarget = target.framebuffer();
        m_screenRegion = region;
        const bool ok = effects->paintScreen(target, viewport, mask, region, screen);
        m_screenTarget = nullptr;
        return ok;
    }

    bool drawWindow(const RenderTarget &target, const RenderViewport &viewport, EffectWindow *w, int mask, const Region &region, WindowPaintData &data) override
    {
        noteTransform(w, data);
        auto it = m_windows.find(w);
        if (it != m_windows.end()) {
            // an effect that paints a window into a picture of its own has nothing behind it there
            if (!m_hidden.contains(w) && m_view && target.framebuffer() == m_screenTarget && !effects->activeFullScreenEffect()) {
                if (m_timed) {
                    glFinish();
                    QElapsedTimer timer;
                    timer.start();
                    paint(target, viewport, w, it->second, m_screenRegion, data);
                    glFinish();
                    m_spent += timer.nsecsElapsed();
                } else {
                    paint(target, viewport, w, it->second, m_screenRegion, data);
                }
            }
            // KWin's blur leaves a transformed window alone: without this it would blur the same region again
            mask |= PAINT_WINDOW_TRANSFORMED;
        }
        return effects->drawWindow(target, viewport, w, mask, region, data);
    }

private:
    using Material = liquid::Material;
    struct Surface {
        QString material = QStringLiteral("panel");
        float radius = 0, cut = 0;
        bool shaped = false;       // radius and cut are given, not measured
        std::vector<RectF> plates; // surface coordinates; empty: from the region
    };
    struct Plate {
        RectF box;
        float radius = 0, cut = 0;
    };
    /// the pictures of one plate in one view; a screen and a recording never share them
    struct Cache : liquid::Backdrop {
        quint64 at = 0;     // m_clock when blurred
        RectF plate;        // global
        bool valid = false;
    };
    struct Glass {
        QString scope;
        Surface surface;
        Material material;
        std::vector<Plate> plates; // surface coordinates
        std::unique_ptr<BackgroundEffectItem> item;
        std::unordered_map<const RenderView *, std::vector<Cache>> caches;
        RectF painted;          // global, where it was drawn last
        // fading: from `from` at `since`, down when leaving
        bool moving = false, leaving = false;
        float from = 0;
        qint64 since = 0;
    };
    /// Whether the glass of a window is light. It outlives the glass: a bar that hides and comes back is what it was.
    struct Tone {
        bool light = false, turning = false;
        QString place;       // the name it is told under
        float white = 1;     // ordinary white in the picture
        float from = 0, behind = 0; // behind: how bright it was there when last looked at
        qint64 since = 0;
        const RenderView *changed = nullptr; // a new picture in this view, not looked at yet
        // the look on its way from the GPU
        std::unique_ptr<GLTexture> texture;
        std::unique_ptr<GLFramebuffer> framebuffer;
        std::vector<double> areas; // of the plates in it, each ROWS high
        bool bytes = false;        // numbers of one byte, 255 is 1; else floats
        GLuint buffer = 0;
        GLsync fence = nullptr;

        Tone() = default;
        Tone(const Tone &) = delete;
        Tone &operator=(const Tone &) = delete;
        ~Tone()
        {
            if (fence) {
                glDeleteSync(fence);
            }
            if (buffer) {
                glDeleteBuffers(1, &buffer);
            }
        }
    };
    struct Stamp {
        quint64 moved = 0, damaged = 0;                  // damaged: the whole window
        std::deque<std::pair<quint64, QRectF>> parts;    // damaged pieces, surface coordinates
        SurfaceInterface *surface = nullptr;             // the one that tells them
        QMetaObject::Connection tells, asks;             // a surface may outlive its window and get another one
        double transform[7] = {0, 0, 1, 1, 1, 1, 1};
        std::deque<std::pair<quint64, RectF>> was;      // where it has been shown, one for each move
    };

    static constexpr int LOOK = 120, ARRIVES = 40; // ms: between two looks, and until the first try to read one
    static constexpr int COLUMNS = 64, ROWS = 4;    // of a plate in a look
    static constexpr float BACK = 0.12f;
    static constexpr int REACH[5] = {0, 10, 20, 50, 150};

    static ExtBackgroundEffectManagerV1 *backgroundEffects()
    {
        return waylandServer() ? waylandServer()->backgroundEffectManager() : nullptr;
    }

    // ---- the file

    void watchFile()
    {
        if (!m_watcher.files().contains(m_file) && QFile::exists(m_file)) {
            m_watcher.addPath(m_file);
        }
    }

    void reload()
    {
        watchFile();
        if (!loadConfig()) {
            return;
        }
        effects->makeOpenGLContextCurrent();
        for (EffectWindow *w : effects->stackingOrder()) {
            update(w);
        }
        for (auto &[w, g] : m_windows) {
            g.caches.clear();
        }
        effects->addRepaintFull();
    }

    /// true: something changed; a file that cannot be read as JSON leaves the last good one
    bool loadConfig()
    {
        const QFileInfo info(m_file);
        const QDateTime mtime = info.exists() ? info.lastModified() : QDateTime();
        const qint64 size = info.exists() ? info.size() : -1;
        if (m_loadedOnce && mtime == m_fileMtime && size == m_fileSize) {
            return false;
        }
        m_loadedOnce = true;
        m_fileMtime = mtime;
        m_fileSize = size;
        QFile f(m_file);
        const QByteArray text = f.open(QIODevice::ReadOnly) ? f.read(1 << 20) : QByteArrayLiteral("{}");
        if (text == m_text) {
            return false;
        }
        QJsonParseError error;
        const QJsonDocument doc = QJsonDocument::fromJson(text, &error);
        if (error.error != QJsonParseError::NoError || !doc.isObject()) {
            return false;
        }
        m_text = text;
        const QJsonObject o = doc.object();
        m_off = o.value(QLatin1String("off")).toBool();
        m_fade = liquid::number(o, "fade", 160, 0, 1000);
        m_cut = o.value(QLatin1String("cut")).toBool();
        m_continuous = o.value(QLatin1String("continuous")).toBool();
        m_popups = o.value(QLatin1String("popups")).toObject().value(QLatin1String("material")).toString();
        m_toplevels = o.value(QLatin1String("windows")).toObject().value(QLatin1String("material")).toString();
        m_materials.clear();
        const QJsonObject materials = o.value(QLatin1String("materials")).toObject();
        for (auto it = materials.begin(); it != materials.end(); ++it) {
            m_materials.insert(it.key(), liquid::material(it.value().toObject()));
        }
        m_surfaces.clear();
        const QJsonObject surfaces = o.value(QLatin1String("surfaces")).toObject();
        for (auto it = surfaces.begin(); it != surfaces.end(); ++it) {
            const QJsonObject s = it.value().toObject();
            Surface out;
            if (const QString m = s.value(QLatin1String("material")).toString(); !m.isEmpty()) {
                out.material = m;
            }
            out.radius = liquid::number(s, "radius", 0, 0, 512);
            out.cut = liquid::number(s, "cut", 0, 0, 512);
            out.shaped = s.contains(QLatin1String("radius")) || s.contains(QLatin1String("cut"));
            const QJsonArray plates = s.value(QLatin1String("plates")).toArray();
            for (const QJsonValue &v : plates) {
                const QJsonArray r = v.toArray();
                const double x = r.at(0).toDouble(NAN), y = r.at(1).toDouble(NAN), w = r.at(2).toDouble(NAN), h = r.at(3).toDouble(NAN);
                if (r.size() == 4 && std::abs(x) <= 16384 && std::abs(y) <= 16384 && w > 0 && w <= 16384 && h > 0 && h <= 16384 && out.plates.size() < 32) {
                    out.plates.emplace_back(x, y, w, h);
                }
            }
            m_surfaces.insert(it.key(), out);
        }
        return true;
    }

    // ---- windows

    void watch(EffectWindow *w)
    {
        if (w->isDeleted()) {
            return;
        }
        Window *window = w->window();
        const auto moved = [this, w, window, alive = QPointer<EffectWindow>(w)] {
            if (alive) {
                Stamp &s = m_stamps[w];
                noteMove(s, shownArea(w, s.transform) | window->frameGeometry());
            }
        };
        // KWin still tells of damage while it takes the window apart, when what `w` points at may be gone: asking
        // it anything then would end KWin, so look first whether it is still there.
        connect(window, &Window::damaged, this, [this, w, alive = QPointer<EffectWindow>(w)] {
            if (!alive) {
                return;
            }
            Stamp &s = m_stamps[w];
            SurfaceInterface *surface = w->surface();
            if (!surface || surface != s.surface || !surface->above().isEmpty() || !surface->below().isEmpty()) {
                s.damaged = ++m_clock;
            }
        });
        connect(window, &Window::frameGeometryChanged, this, moved);
        connect(window, &Window::opacityChanged, this, moved);
        connect(window, &Window::hiddenChanged, this, moved);
        connect(window, &Window::minimizedChanged, this, moved);
        connect(window, &Window::excludeFromCaptureChanged, this, moved);
        connect(window, &Window::windowClassChanged, this, [this, w] { update(w); });
        moved();
        if (SurfaceInterface *surface = w->surface()) {
            m_stamps[w].surface = surface;
            m_stamps[w].tells = connect(surface, &SurfaceInterface::damaged, this, [this, w](const Region &region) {
                Stamp &s = m_stamps[w];
                if (region.isEmpty()) {
                    s.damaged = ++m_clock;
                    return;
                }
                const Rect r = region.boundingRect();
                s.parts.emplace_back(++m_clock, QRectF(r.x(), r.y(), r.width(), r.height()));
                if (s.parts.size() > 16) { // too long ago to tell apart
                    s.damaged = s.parts.front().first;
                    s.parts.pop_front();
                }
            });
            m_stamps[w].asks = connect(surface, &SurfaceInterface::blurChanged, this, [this, w] { update(w); });
            update(w);
        }
    }

    void forget(EffectWindow *w)
    {
        drop(w);
        calm(w);
        // nothing of a window that is going away is to be written down again
        if (Window *window = w->window()) {
            disconnect(window, nullptr, this, nullptr);
        }
        if (const auto it = m_stamps.find(w); it != m_stamps.end()) {
            disconnect(it->second.tells);
            disconnect(it->second.asks);
            m_stamps.erase(it);
        }
        m_stackingAt = ++m_clock;
    }

    void forgetView(const RenderView *view)
    {
        effects->makeOpenGLContextCurrent();
        for (auto &[w, g] : m_windows) {
            g.caches.erase(view);
        }
        m_views.erase(view);
        m_ownFrames.erase(view);
    }

    struct Piece {
        RectF box;
        double area; // of the rectangles, which do not overlap
    };

    /// the separate pieces of a region, each as its bounding box
    static std::vector<Piece> pieces(const auto &rects)
    {
        std::vector<Piece> out;
        std::vector<bool> used(rects.size(), false);
        const auto touch = [](const RectF &a, const RectF &b) {
            return a.left() <= b.right() + 0.01 && b.left() <= a.right() + 0.01 && a.top() <= b.bottom() + 0.01 && b.top() <= a.bottom() + 0.01;
        };
        for (qsizetype i = 0; i < std::min<qsizetype>(qsizetype(rects.size()), 4096) && out.size() < 32; ++i) {
            if (used[i]) {
                continue;
            }
            used[i] = true;
            std::vector<qsizetype> piece{i};
            double l = rects[i].left(), t = rects[i].top(), r = rects[i].right(), b = rects[i].bottom();
            double area = 0;
            for (size_t k = 0; k < piece.size(); ++k) {
                area += double(rects[piece[k]].width()) * rects[piece[k]].height();
                for (qsizetype j = i + 1; j < rects.size(); ++j) {
                    if (!used[j] && touch(rects[piece[k]], rects[j])) {
                        used[j] = true;
                        piece.push_back(j);
                        l = std::min<double>(l, rects[j].left());
                        t = std::min<double>(t, rects[j].top());
                        r = std::max<double>(r, rects[j].right());
                        b = std::max<double>(b, rects[j].bottom());
                    }
                }
            }
            out.push_back({RectF(l, t, r - l, b - t), area});
        }
        return out;
    }

    /// four rounded corners lack (4 - pi) r² of the bounding box
    static float radiusOf(const Piece &p)
    {
        const double missing = double(p.box.width()) * p.box.height() - p.area;
        if (missing < 4) {
            return 0;
        }
        return std::min(std::sqrt(missing / (4 - M_PI)), std::min(p.box.width(), p.box.height()) / 2.0);
    }

    /// a popup whose chain of parents ends in a window of Quickshell, by the same client
    static bool shellPopup(EffectWindow *w)
    {
        const Window *root = w->window();
        for (int i = 0; i < 16 && root && root->inherits("KWin::XdgPopupWindow"); ++i) {
            root = root->transientFor();
        }
        return root && !root->inherits("KWin::XdgPopupWindow") && ofShell(root) && root->surface()
            && root->surface()->client() == w->surface()->client();
    }

    /// the first of these names that is a material
    QString firstMaterial(std::initializer_list<QString> names) const
    {
        for (const QString &name : names) {
            if (m_materials.contains(name)) {
                return name;
            }
        }
        return {};
    }

    /// where the surface sits in its window: a decoration or a shadow of the client's lies around it
    static QPointF surfaceAt(const EffectWindow *w)
    {
        return w->window()->bufferGeometry().topLeft() - w->window()->frameGeometry().topLeft();
    }

    static RectF boundsOf(const Glass &g)
    {
        RectF bounds;
        for (const Plate &p : g.plates) {
            const RectF box = grown(p.box, marginOf(g, p));
            bounds = bounds.isEmpty() ? box : bounds | box;
        }
        return bounds;
    }

    static float thicknessOf(const Glass &g, const Plate &p)
    {
        return liquid::thickness(std::min(p.box.width(), p.box.height()), g.material.depth);
    }

    /// how far the shadow of a plate reaches, logical pixels
    static float reachOf(const Glass &g, const Plate &p)
    {
        return g.material.shadow > 0 ? 26 * thicknessOf(g, p) : 0;
    }

    /// how much wider than the plate the picture behind it is taken
    static int marginOf(const Glass &g, const Plate &p)
    {
        return std::ceil(std::max(reachOf(g, p) * 1.25f, g.material.spill > 0 ? 32.0f : 0.0f));
    }

    static RectF grown(const RectF &r, double by)
    {
        return RectF(r.x() - by, r.y() - by, r.width() + 2 * by, r.height() + 2 * by);
    }

    // ---- fading

    /// 0 = no glass, 1 = all of it
    float level(const Glass &g) const
    {
        if (!g.moving) {
            return g.leaving ? 0 : 1;
        }
        const float time = g.leaving ? m_fade * 0.6f : m_fade;
        const float done = time > 0 ? (m_time.nsecsElapsed() - g.since) / 1e6f / time : 1;
        return std::clamp(g.leaving ? g.from - done : g.from + done, 0.0f, 1.0f);
    }

    void fade(Glass &g, float from, bool leaving)
    {
        g.from = from;
        g.since = m_time.nsecsElapsed();
        g.leaving = leaving;
        g.moving = m_fade > 0;
    }

    /// everything a surface's glass covers or has just covered
    static RectF areaOf(const EffectWindow *w, const Glass &g)
    {
        const RectF now = boundsOf(g).translated(w->pos() + surfaceAt(w));
        return g.painted.isEmpty() ? now : now | g.painted;
    }

    void drop(EffectWindow *w)
    {
        if (const auto it = m_windows.find(w); it != m_windows.end()) {
            const RectF area = areaOf(w, it->second);
            effects->makeOpenGLContextCurrent();
            m_windows.erase(it);
            effects->addRepaint(area);
        }
    }

    /// who gets glass, and where
    void update(EffectWindow *w)
    {
        // closing: keeps what it had and fades with it
        if (w->isDeleted() || !w->surface() || !w->windowItem()) {
            return;
        }
        std::vector<Plate> plates;
        Surface surface;
        Material material;
        QString scope;
        const Window *window = w->window();
        const bool had = m_windows.contains(w);
        // only the Kvarts shell: the blur requests of other programs are not ours
        bool ours = false;
        if (window->inherits("KWin::LayerShellV1Window")) {
            if (ofShell(window)) {
                if (const LayerSurfaceV1Interface *layer = surfaceOf(static_cast<const LayerShellV1Window *>(window))) {
                    scope = layer->scope();
                }
            }
            ours = m_surfaces.contains(scope) || scope.startsWith(QLatin1String("kvarts-"));
            surface = m_surfaces.value(scope);
        } else if (window->inherits("KWin::XdgPopupWindow")) {
            // a popup that outlives its parent stays what it was
            ours = shellPopup(w) || had;
            scope = QStringLiteral("popup");
            surface.material = firstMaterial({m_popups, QStringLiteral("menu"), QStringLiteral("panel")});
        } else if (window->inherits("KWin::XdgToplevelWindow") && ofShell(window)) {
            ours = true;
            scope = QStringLiteral("window");
            surface.material = firstMaterial({m_toplevels, m_popups, QStringLiteral("menu"), QStringLiteral("panel")});
        }
        if (ours) {
            // one without blur would leave a plate that is painted thin over a sharp picture
            if (!m_materials.value(surface.material).glass) {
                for (const QString &name : {QStringLiteral("menu"), QStringLiteral("popup"), QStringLiteral("panel")}) {
                    if (m_materials.value(name).glass) {
                        surface.material = name;
                        break;
                    }
                }
            }
            material = m_materials.value(surface.material);
            const auto region = w->surface()->blurRegion();
            if (material.glass && !region.isEmpty()) {
                const auto add = [&](const RectF &box, float measured) {
                    plates.push_back({box, surface.shaped ? surface.radius : m_cut ? 0 : measured,
                                      surface.shaped ? surface.cut : m_cut ? measured : 0});
                };
                if (surface.plates.empty()) {
                    for (const Piece &p : pieces(region.rects())) {
                        add(p.box, radiusOf(p));
                    }
                } else {
                    for (const RectF &r : surface.plates) {
                        add(r, 0);
                    }
                }
            }
        }
        if (!material.glass || material.flip <= 0) {
            calm(w);
        }
        if (!material.glass) {
            drop(w);
            return;
        }
        if (plates.empty()) {
            // the last plates fade out
            if (had) {
                Glass &g = m_windows[w];
                g.surface = surface;
                g.material = material;
                if (m_fade <= 0) {
                    drop(w);
                } else if (!g.leaving) {
                    fade(g, level(g), true);
                    effects->addRepaint(areaOf(w, g));
                }
            }
            return;
        }
        Glass &g = m_windows[w];
        // only the step from no region to a region fades; one that changes its size or place goes on as it was
        if (!had) {
            fade(g, 0, false);
        } else if (g.leaving) {
            fade(g, level(g), false);
        }
        const RectF before = had ? areaOf(w, g) : RectF();
        g.painted = RectF();
        g.scope = scope;
        g.surface = surface;
        g.material = material;
        g.plates = std::move(plates);
        if (!g.item) {
            g.item = std::make_unique<BackgroundEffectItem>(w->windowItem());
        }
        g.item->setEffectBoundingRect(boundsOf(g).translated(surfaceAt(w)));
        double maxMinor = 0;
        for (const Plate &p : g.plates) {
            maxMinor = std::max(maxMinor, std::min<double>(p.box.width(), p.box.height()));
        }
        g.item->setPixelsToExpandRepaintsBelowOpaqueRegions(REACH[liquid::levelsFor(std::min(1.0f, material.blur * liquid::thickness(maxMinor > 0 ? maxMinor : 48.0, material.depth)))]);
        effects->addRepaint(had ? before | areaOf(w, g) : areaOf(w, g));
    }

    // ---- light or dark glass

    static QString placeOf(const EffectWindow *w)
    {
        const Window *window = w->window();
        const LayerSurfaceV1Interface *layer = window->inherits("KWin::LayerShellV1Window") ? surfaceOf(static_cast<const LayerShellV1Window *>(window)) : nullptr;
        return (layer ? layer->scope() : QString()) + QLatin1Char('@') + (window->output() ? window->output()->name() : QString());
    }

    float brightness(const Tone &t) const
    {
        if (!t.turning) {
            return t.light;
        }
        const float done = m_fade > 0 ? (m_time.nsecsElapsed() - t.since) / 1e6f / m_fade : 1;
        return std::clamp(t.light ? t.from + done : t.from - done, 0.0f, 1.0f);
    }

    /// this window has no tone any more
    void calm(const EffectWindow *w)
    {
        if (const auto it = m_tones.find(w); it != m_tones.end()) {
            effects->makeOpenGLContextCurrent();
            m_tones.erase(it);
            tell();
        }
    }

    /// the shell turns the colours of what lies on the glass
    void tell()
    {
        QJsonObject o;
        for (const auto &[w, t] : m_tones) {
            if (t.light) {
                o.insert(t.place, 1);
            }
        }
        const QByteArray text = QJsonDocument(o).toJson(QJsonDocument::Compact);
        if (text == m_told) {
            return;
        }
        QSaveFile file(m_lights);
        if (file.open(QIODevice::WriteOnly) && file.write(text) == text.size() && file.commit()) {
            m_told = text;
        }
    }

    /// `w` was painted over a new picture of what is behind
    void lookSoon(EffectWindow *w)
    {
        m_tones[w].changed = m_view;
        if (!m_look.isActive()) {
            m_look.start(LOOK);
        }
    }

    void look()
    {
        effects->makeOpenGLContextCurrent();
        bool waiting = false, more = false;
        for (auto &[w, t] : m_tones) {
            const auto it = m_windows.find(w);
            if (it == m_windows.end()) {
                t.changed = nullptr;
                continue;
            }
            if (t.fence) {
                const GLenum state = glClientWaitSync(t.fence, GL_SYNC_FLUSH_COMMANDS_BIT, 0);
                if (state != GL_ALREADY_SIGNALED && state != GL_CONDITION_SATISFIED) {
                    waiting = true;
                    continue;
                }
                read(t);
                decide(w, it->second, t);
                more = more || t.changed;
            } else if (t.changed) {
                ask(it->second, t);
                t.changed = nullptr;
                waiting = waiting || t.fence;
            }
        }
        if (waiting || more) {
            m_look.start(waiting ? ARRIVES : LOOK);
        }
    }

    /// copies what is behind each plate into one small picture and that into memory, without waiting for it
    void ask(const Glass &g, Tone &t)
    {
        const auto found = g.caches.find(t.changed);
        if (found == g.caches.end() || g.plates.empty()) {
            return;
        }
        const QSize size(COLUMNS, ROWS * int(g.plates.size()));
        if (!t.texture || t.texture->size() != size) {
            t.framebuffer.reset();
            t.texture = GLTexture::allocate(GL_RGBA16F, size);
            if (!t.texture) {
                return;
            }
            t.framebuffer = std::make_unique<GLFramebuffer>(t.texture.get());
            if (!t.framebuffer->valid()) {
                t.texture.reset();
                return;
            }
        }
        t.areas.clear();
        GLFramebuffer::pushFramebuffer(t.framebuffer.get());
        for (const Cache &c : found->second) {
            const RectF seen = c.plate & RectF(c.capture);
            if (!c.valid || seen.isEmpty()) {
                continue;
            }
            const GLTexture *from = c.textures[c.levels].get();
            const double x = double(from->width()) / c.capture.width(), y = double(from->height()) / c.capture.height();
            // the first row of a picture is its lowest
            const int left = std::floor((seen.x() - c.capture.x()) * x), right = std::ceil((seen.x() + seen.width() - c.capture.x()) * x);
            const int low = std::floor((c.capture.y() + c.capture.height() - seen.y() - seen.height()) * y), high = std::ceil((c.capture.y() + c.capture.height() - seen.y()) * y);
            const int row = ROWS * int(t.areas.size());
            glBindFramebuffer(GL_READ_FRAMEBUFFER, c.framebuffers[c.levels]->handle());
            glBlitFramebuffer(left, low, right, high, 0, row, COLUMNS, row + ROWS, GL_COLOR_BUFFER_BIT, GL_LINEAR);
            t.areas.push_back(seen.width() * seen.height());
        }
        if (!t.areas.empty()) {
            if (!t.buffer) {
                glGenBuffers(1, &t.buffer);
            }
            const int rows = ROWS * int(t.areas.size());
            glBindFramebuffer(GL_READ_FRAMEBUFFER, t.framebuffer->handle());
            // with OpenGL ES the picture may come out with bytes although floats were asked for, and is then read only as such
            GLint kind = GL_FLOAT;
            glGetFramebufferAttachmentParameteriv(GL_READ_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_FRAMEBUFFER_ATTACHMENT_COMPONENT_TYPE, &kind);
            t.bytes = kind != GL_FLOAT;
            glBindBuffer(GL_PIXEL_PACK_BUFFER, t.buffer);
            glBufferData(GL_PIXEL_PACK_BUFFER, COLUMNS * rows * 4 * (t.bytes ? 1 : sizeof(float)), nullptr, GL_STREAM_READ);
            glReadPixels(0, 0, COLUMNS, rows, GL_RGBA, t.bytes ? GL_UNSIGNED_BYTE : GL_FLOAT, nullptr);
            glBindBuffer(GL_PIXEL_PACK_BUFFER, 0);
            t.fence = glFenceSync(GL_SYNC_GPU_COMMANDS_COMPLETE, 0);
        }
        GLFramebuffer::popFramebuffer();
    }

    /// how bright it is behind, 0..1 of ordinary white, a large plate counting for more than a small one
    void read(Tone &t)
    {
        glDeleteSync(t.fence);
        t.fence = nullptr;
        glBindBuffer(GL_PIXEL_PACK_BUFFER, t.buffer);
        const int each = COLUMNS * ROWS;
        if (const void *data = glMapBufferRange(GL_PIXEL_PACK_BUFFER, 0, each * t.areas.size() * 4 * (t.bytes ? 1 : sizeof(float)), GL_MAP_READ_BIT)) {
            const auto at = [&](size_t i) {
                return t.bytes ? static_cast<const uchar *>(data)[i] / 255.0f : static_cast<const float *>(data)[i];
            };
            size_t p = 0;
            double sum = 0, all = 0;
            for (const double area : t.areas) {
                double plate = 0;
                for (int i = 0; i < each; ++i, p += 4) {
                    // the measure of `toned`: about what the eye sees
                    plate += std::min(1.0, std::sqrt(0.2126 * at(p) * at(p) + 0.7152 * at(p + 1) * at(p + 1) + 0.0722 * at(p + 2) * at(p + 2)) / t.white);
                }
                sum += plate / each * area;
                all += area;
            }
            glUnmapBuffer(GL_PIXEL_PACK_BUFFER);
            if (std::isfinite(sum) && all > 0) {
                t.behind = sum / all;
            }
        }
        glBindBuffer(GL_PIXEL_PACK_BUFFER, 0);
    }

    void decide(const EffectWindow *w, const Glass &g, Tone &t)
    {
        const bool light = t.behind > g.material.flip - (t.light ? BACK : 0);
        // KWin destroys the layer surface under a closing window and keeps pointing at it: such a one keeps its old name
        const QString place = w->isDeleted() ? t.place : placeOf(w);
        if (light != t.light) {
            t.from = brightness(t);
            t.since = m_time.nsecsElapsed();
            t.light = light;
            t.turning = m_fade > 0;
            effects->addRepaint(areaOf(w, g));
        } else if (place == t.place) {
            return;
        }
        t.place = place;
        tell();
    }

    // ---- painting

    /// does this window hide everything under it on this view?
    bool covers(const EffectWindow *w, const RenderView *view) const
    {
        const Window *window = w->window();
        // one that asks for glass is see-through
        if (w->isDeleted() || !window->isFullScreen() || !window->isShown() || !window->isOnCurrentDesktop() || window->opacity() < 1
            || (!view->backendOutput() && window->excludeFromCapture()) || window->inherits("KWin::LayerShellV1Window") || m_windows.contains(w)) {
            return false;
        }
        const RectF area = view->viewport(), frame = window->frameGeometry();
        return frame.left() <= area.left() && frame.top() <= area.top() && frame.right() >= area.right() && frame.bottom() >= area.bottom();
    }

    /// the surfaces stacked under the topmost full screen window of this view
    void findHidden(const RenderView *view)
    {
        m_covered = false;
        m_hidden.clear();
        if (!view || m_windows.empty()) {
            return;
        }
        const auto stack = effects->stackingOrder();
        for (auto it = stack.crbegin(); it != stack.crend(); ++it) {
            if (m_covered) {
                if (m_windows.contains(*it)) {
                    m_hidden.insert(*it);
                }
            } else {
                m_covered = covers(*it, view);
            }
        }
    }

    /// where a window is on screen, with what an animation adds
    static RectF shownArea(const EffectWindow *w, const double t[7])
    {
        const RectF r = w->expandedGeometry();
        const QPointF at = w->pos();
        return RectF(at.x() + (r.x() - at.x()) * t[2] + t[0], at.y() + (r.y() - at.y()) * t[3] + t[1], r.width() * t[2], r.height() * t[3]);
    }

    void noteMove(Stamp &s, const RectF &area)
    {
        s.moved = ++m_clock;
        s.was.emplace_back(s.moved, area);
        if (s.was.size() > 64) {
            s.was.pop_front();
        }
    }

    /// is it over the area now, was it at any move since then, or did it stand there at that time?
    static bool movedOver(const EffectWindow *w, const Stamp &s, const RectF &area, quint64 since)
    {
        if (shownArea(w, s.transform).intersects(area)) {
            return true;
        }
        for (auto it = s.was.rbegin(); it != s.was.rend(); ++it) {
            if (it->second.intersects(area)) {
                return true;
            }
            if (it->first <= since) {
                return false;
            }
        }
        return true; // too long ago to tell
    }

    /// an animation moves or fades a window without any damage
    void noteTransform(EffectWindow *w, const WindowPaintData &data)
    {
        const double now[7] = {data.xTranslation(), data.yTranslation(), data.xScale(), data.yScale(), data.opacity(), data.brightness(), data.saturation()};
        Stamp &s = m_stamps[w];
        if (!std::equal(now, now + 7, s.transform)) {
            std::copy(now, now + 7, s.transform);
            noteMove(s, shownArea(w, s.transform));
        }
    }

    static bool damagedSince(const EffectWindow *w, const Stamp &s, const RectF &area, quint64 since)
    {
        if (s.damaged > since && w->expandedGeometry().intersects(area)) {
            return true;
        }
        const QPointF at = w->pos() + surfaceAt(w);
        return std::any_of(s.parts.begin(), s.parts.end(), [&](const auto &part) {
            const QRectF r = part.second.translated(at);
            return part.first > since && area.intersects(RectF(r.x(), r.y(), r.width(), r.height()));
        });
    }

    /// May the blurred picture be used again? Not when something at or under the plate changed below its window, and not
    /// when no window anywhere changed: then this repaint comes from an effect painting by itself.
    bool unchanged(EffectWindow *self, const RectF &area, quint64 since) const
    {
        if (m_stackingAt > since) {
            return false;
        }
        bool below = true, explained = false;
        for (EffectWindow *w : effects->stackingOrder()) {
            below = below && w != self;
            const auto it = m_stamps.find(w);
            if (it == m_stamps.end()) {
                continue;
            }
            const Stamp &s = it->second;
            const bool changed = s.moved > since || s.damaged > since || (!s.parts.empty() && s.parts.back().first > since);
            explained = explained || changed;
            if (below && changed && ((s.moved > since && movedOver(w, s, area, since)) || damagedSince(w, s, area, since))) {
                return false;
            }
        }
        return explained || m_ownFrame;
    }

    void paint(const RenderTarget &target, const RenderViewport &viewport, EffectWindow *w, Glass &g, const Region &deviceRegion, const WindowPaintData &data)
    {
        // glass does not fade in: what is behind begins to bend. The first and the last of it is so flat that fading hides it
        const float now = level(g);
        const float formed = now * now * (3 - 2 * now);
        const float body = std::min(1.0f, now / 0.4f);
        const double opacity = w->window()->opacity() * data.opacity() * body;
        if (opacity <= 0.001) {
            return;
        }
        if (!m_views.contains(m_view)) {
            m_views.insert(m_view);
            connect(m_view, &QObject::destroyed, this, [this, view = m_view] { forgetView(view); });
        }
        auto &caches = g.caches[m_view];
        caches.resize(g.plates.size());

        // KWin scales a window about the corner of its frame
        const double sx = data.xScale(), sy = data.yScale();
        const double scale = viewport.scale();
        const GLenum format = target.texture() ? target.texture()->internalFormat() : GL_RGBA8;
        const Rect screen = viewport.renderRect().roundedOut();
        const ColorDescription &colours = *target.colorDescription();
        const auto encoded = [&](const QColor &c) {
            return ColorDescription::sRGB->mapTo(QVector3D(c.redF(), c.greenF(), c.blueF()), colours, RenderingIntent::Perceptual);
        };
        const Material &m = g.material;
        const QVector3D white = encoded(Qt::white), tint = encoded(m.tint);
        // right in brightness for what is as bright as ordinary white, on an HDR output as well
        const float dim = m.dim > 0 ? encoded(QColor::fromRgbF(1 - m.dim, 1 - m.dim, 1 - m.dim)).x() / std::max(white.x(), 0.001f) : 1;

        struct Work {
            size_t index;
            RectF plate;
            Rect capture, device;
            Region clip;
            bool again;
        };
        std::vector<Work> work;
        bool anew = false;
        // the pictures of all plates first: a plate must not see its neighbour of the same surface, nor its shadow
        for (size_t i = 0; i < g.plates.size(); ++i) {
            const RectF &local = g.plates[i].box;
            const RectF inFrame = local.translated(surfaceAt(w));
            const RectF plate(w->pos().x() + data.xTranslation() + inFrame.x() * sx, w->pos().y() + data.yTranslation() + inFrame.y() * sy,
                              local.width() * sx, local.height() * sy);
            const RectF around = grown(plate, marginOf(g, g.plates[i]));
            g.painted = i ? g.painted | around : around;
            const Rect capture = around.roundedOut().intersected(screen);
            // a plate at the edge of a screen casts nothing onto the next one
            if (capture.width() < 1 || capture.height() < 1 || !plate.intersects(RectF(screen))) {
                continue;
            }
            const Rect device = viewport.mapToDeviceCoordinates(RectF(capture.x(), capture.y(), capture.width(), capture.height())).rounded();
            const Region clip = deviceRegion == Region::infinite() ? Region(device) : deviceRegion & device;
            if (clip.isEmpty()) {
                continue;
            }
            Cache &c = caches[i];
            const bool moved = c.capture != capture;
            bool fresh = false;
            if (!c.prepare(capture, std::min(1.0f, m.blur * thicknessOf(g, g.plates[i])), format, fresh)) {
                continue;
            }
            c.valid = c.valid && !fresh;

            // what is behind, as far as it was painted just now
            const Region dirty = deviceRegion == Region::infinite() ? Region(capture) : viewport.mapFromDeviceCoordinatesContained(deviceRegion) & capture;
            c.plate = plate;
            const bool again = fresh || moved || !c.valid || !unchanged(w, RectF(capture.x(), capture.y(), capture.width(), capture.height()), c.at);
            if (again) {
                for (const Rect &r : dirty.rects()) {
                    c.framebuffers[0]->blitFromRenderTarget(target, viewport, r, r.translated(-capture.x(), -capture.y()));
                }
            }
            // a new or moved picture needs all of it: ask once
            if ((fresh || moved) && !(Region(capture) - dirty).isEmpty()) {
                m_view->addDeviceRepaint(device.adjusted(-1, -1, 1, 1));
            }
            work.push_back({i, plate, capture, device, clip, again});
            anew = anew || again;
        }
        // light or dark goes by the screen: a recording of it must not turn the glass
        const bool turns = m.flip > 0 && m_view->backendOutput();
        if (turns && anew) {
            lookSoon(w);
            m_tones[w].white = std::max(white.x(), 0.001f);
        }
        const auto tone = m_tones.find(w);
        const float turned = tone != m_tones.end() && m.flip > 0 ? brightness(tone->second) : 0;
        const float bright = turned * turned * (3 - 2 * turned);

        // then all shadows, then all plates: no shadow falls onto a neighbour
        for (const bool shadows : {true, false}) {
            if (shadows && m.shadow <= 0) {
                for (const Work &one : work) {
                    blurAgain(caches[one.index], one.capture, one.again);
                }
                continue;
            }
            for (const Work &one : work) {
                const Plate &p = g.plates[one.index];
                Cache &c = caches[one.index];
                if (shadows) {
                    blurAgain(c, one.capture, one.again);
                }
                const RectF scaled = RectF(one.capture.x(), one.capture.y(), one.capture.width(), one.capture.height()).scaled(scale);
                const Rect pixels = scaled.roundedOut();
                const RectF box = one.plate.scaled(scale).translated(-pixels.x(), -pixels.y());
                const RectF drawn = shadows ? RectF(0, 0, one.device.width(), one.device.height()) : box;
                std::vector<RectF> parts;
                for (const Rect &r : one.clip.rects()) {
                    const RectF part = RectF(r.x() - one.device.x(), r.y() - one.device.y(), r.width(), r.height()).intersected(drawn);
                    if (!part.isEmpty()) {
                        parts.push_back(part);
                    }
                }
                if (parts.empty()) {
                    continue;
                }
                GLVertexBuffer *vbo = GLVertexBuffer::streamingBuffer();
                vbo->reset();
                vbo->setAttribLayout(std::span(GLVertexBuffer::GLVertex2DLayout), sizeof(GLVertex2D));
                auto map = vbo->map<GLVertex2D>(parts.size() * 6);
                if (!map) {
                    continue;
                }
                GLVertex2D *v = map->data();
                for (const RectF &part : parts) {
                    v = liquid::quad(v, part, QSizeF(pixels.width(), pixels.height()));
                }
                vbo->unmap();
                vbo->bindArrays();

                const GLTexture *source = c.result();
                const double s = std::min(sx, sy) * scale;
                const float half[2] = {float(box.width() / 2), float(box.height() / 2)};
                const float most = std::min(half[0], half[1]);
                const float thick = thicknessOf(g, p);
                ShaderBinder binder(m_glass.get());
                QMatrix4x4 projection = viewport.projectionMatrix();
                projection.translate(pixels.x(), pixels.y());
                m_glass->setUniform("modelViewProjectionMatrix", projection);
                m_glass->setUniform("offset", 0.0f);
                m_glass->setUniform("halfpixel", QVector2D(0.5 / source->width(), 0.5 / source->height()));
                m_glass->setUniform("size", QVector2D(scaled.width(), scaled.height()));
                m_glass->setUniform("plate", QVector4D(box.x() + half[0], box.y() + half[1], half[0], half[1]));
                m_glass->setUniform("radius", std::min(float(p.radius * s), most));
                m_glass->setUniform("cut", std::min(float(p.cut * s), most));
                m_glass->setUniform("ramp", m_continuous ? 1.f : 0.f);
                m_glass->setUniform("edge", std::min(float(m.edge * thick * s), most));
                m_glass->setUniform("refraction", m.refraction * formed);
                m_glass->setUniform("rim", m.rim * formed);
                m_glass->setUniform("spill", m.spill * formed);
                m_glass->setUniform("shadow", shadows ? m.shadow * formed : 0.f);
                m_glass->setUniform("reach", std::max(1.0f, float(reachOf(g, p) * s)));
                m_glass->setUniform("px", float(std::max(0.5, s)));
                m_glass->setUniform("dim", dim);
                m_glass->setUniform("adapt", m.liquid ? 1.f : 0.f);
                m_glass->setUniform("bright", bright);
                m_glass->setUniform("saturation", m.saturation);
                m_glass->setUniform("tint", QVector4D(tint, m.opacity));
                m_glass->setUniform("white", white);
                m_glass->setUniform("opacity", float(opacity));
                // the first moment of a shadow is nothing, and nothing would draw the plate
                if (!shadows || m.shadow * formed > 0) {
                    glEnable(GL_BLEND);
                    glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
                    c.result()->bind();
                    vbo->draw(GL_TRIANGLES, 0, parts.size() * 6);
                    glDisable(GL_BLEND);
                    m_draws += !shadows;
                }
                vbo->unbindArrays();
            }
        }
    }

    void blurAgain(Cache &c, const Rect &capture, bool again)
    {
        if (!again) {
            return;
        }
        if (c.levels) {
            GLVertexBuffer *vbo = GLVertexBuffer::streamingBuffer();
            vbo->reset();
            vbo->setAttribLayout(std::span(GLVertexBuffer::GLVertex2DLayout), sizeof(GLVertex2D));
            auto map = vbo->map<GLVertex2D>(6);
            if (!map) {
                return;
            }
            liquid::quad(map->data(), RectF(0, 0, capture.width(), capture.height()), QSizeF(capture.width(), capture.height()));
            vbo->unmap();
            vbo->bindArrays();
            c.blur(m_down.get(), m_up.get(), vbo);
            vbo->unbindArrays();
            ++m_blurs;
        }
        c.valid = true;
        c.at = m_clock;
    }

    bool m_valid = false, m_capability = false, m_off = false, m_cut = false, m_continuous = false, m_loadedOnce = false;
    QDateTime m_fileMtime;
    qint64 m_fileSize = -1;
    QString m_popups, m_toplevels; // the materials of popups and ordinary windows
    QString m_file, m_active, m_lights;
    QByteArray m_text, m_told;
    QTimer m_look;
    QFileSystemWatcher m_watcher;
    QHash<QString, Material> m_materials;
    QHash<QString, Surface> m_surfaces;
    std::unique_ptr<GLShader> m_down, m_up, m_glass;

    std::unordered_map<const EffectWindow *, Glass> m_windows;
    std::unordered_map<const EffectWindow *, Stamp> m_stamps;
    std::unordered_map<const EffectWindow *, Tone> m_tones;
    std::set<const RenderView *> m_views;
    quint64 m_clock = 0, m_stackingAt = 0;
    quint64 m_draws = 0, m_blurs = 0, m_spent = 0;
    const bool m_timed = qEnvironmentVariableIsSet("KVARTS_GLASS_TIME");

    // the picture being painted
    RenderView *m_view = nullptr;
    GLFramebuffer *m_screenTarget = nullptr;
    Region m_screenRegion; // what is painted of the screen: a window is told only its own part, a shadow lies beside it
    bool m_covered = false;                        // a full screen window lies on this view...
    std::set<const EffectWindow *> m_hidden;       // ...and these surfaces are under it
    bool m_ownFrame = false;
    std::set<const RenderView *> m_ownFrames;
    QElapsedTimer m_time;
    float m_fade = 160; // ms
};

KWIN_EFFECT_FACTORY_SUPPORTED(KvartsGlass, "metadata.json", return KvartsGlass::supported();)
} // namespace KWin

#include "kvarts-glass.moc"
