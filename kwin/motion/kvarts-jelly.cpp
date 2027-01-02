// Wobbly windows: a window that is dragged or resized is soft. The physics are in jelly.h, this file feeds them with
// what KWin does to the window and draws the result. And, wobbling or not, a window whose background turns to glass
// while it is dragged or resized (drag-glass.h): only one effect may have a window's picture at a time, see share.h.
//
// Instead of KWin's own "wobblywindows": that one folds a small window over itself, depends on the frame rate and
// keeps wobbling in a move that starts right after a resize.
// Options: kwinrc [Effect-kvartsjelly] Wobble, Move, Resize, Softness, Bounce, Glass, GlassResize, GlassColour
// (settings/71-animations.toml). What the glass is made of comes from the look, `dragged` in glass.json.
#include <core/output.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <effect/offscreeneffect.h>
#include <scene/scene.h>
#include <wayland/surface.h>
#include <window.h>

#include <KConfigGroup>
#include <KPluginFactory>
#include <KSharedConfig>
#include <QDateTime>
#include <QFile>
#include <QFileInfo>
#include <chrono>
#include <memory>
#include <unordered_map>

#include "drag-glass.h"
#include "jelly.h"
#include "share.h"
#include "shell-window.h"

namespace KWin
{
class KvartsJelly : public OffscreenEffect
{
    Q_OBJECT
public:
    KvartsJelly()
    {
        reconfigure(ReconfigureAll);
        setVertexSnappingMode(RenderGeometry::VertexSnappingMode::None); // whole pixels would make a slow wobble jerk
        connect(effects, &EffectsHandler::windowAdded, this, &KvartsJelly::watch);
        connect(effects, &EffectsHandler::windowDeleted, this, [this](EffectWindow *w) {
            m_soft.erase(w);
        });
        const auto windows = effects->stackingOrder();
        for (EffectWindow *w : windows) {
            watch(w);
        }
    }

    ~KvartsJelly() override
    {
        for (auto &[w, soft] : m_soft) {
            if (soft->published) {
                w->setData(motion::JellyRole, QVariant());
            }
        }
        effects->makeOpenGLContextCurrent();
        m_soft.clear();
        m_shaders.reset();
    }

    static bool supported()
    {
        return OffscreenEffect::supported() && effects->animationsSupported();
    }

    static bool enabledByDefault()
    {
        return false;
    }

    void reconfigure(ReconfigureFlags) override
    {
        auto config = KSharedConfig::openConfig(QStringLiteral("kwinrc"));
        config->reparseConfiguration();
        const KConfigGroup group = config->group(QStringLiteral("Effect-kvartsjelly"));
        const bool wobble = group.readEntry("Wobble", true);
        m_move = wobble && group.readEntry("Move", true);
        m_resize = wobble && group.readEntry("Resize", true);
        m_glassMove = group.readEntry("Glass", false);
        m_glassResize = group.readEntry("GlassResize", false);
        m_look.keep = std::clamp(group.readEntry("GlassColour", 5), 0, 100) / 100.f;
        if ((m_glassMove || m_glassResize) && !m_shaders) {
            effects->makeOpenGLContextCurrent();
            m_shaders = drag::Shaders::make();
        }
        m_feel = {group.readEntry("Softness", 50) / 100.0, group.readEntry("Bounce", 40) / 100.0};
        for (auto &[w, soft] : m_soft) {
            soft->sheet.setFeel(m_feel);
        }
    }

    bool isActive() const override
    {
        return !m_soft.empty();
    }

    int requestedEffectChainPosition() const override
    {
        return 45; // where KWin's own is
    }

    void prePaintScreen(ScreenPrePaintData &data) override
    {
        m_view = data.view;
        // One clock for all screens: each picture has a time of its own, and one that lay ahead would stop the springs.
        // Every second is counted, also after a slow picture: a busy GPU must not leave the window bent for long.
        // Stepped here rather than in prePaintWindow so a hidden window's live bend is ready for kvarts-veil on
        // capture views (where KWin skips prePaintWindow for excluded windows).
        const auto now = std::chrono::steady_clock::now();
        const double factor = std::max(effects->animationTimeFactor(), 0.05); // the user's speed of all animations
        for (auto &[w, soft] : m_soft) {
            double seconds = 0;
            if (soft->last) {
                seconds = std::min(std::chrono::duration<double>(now - *soft->last).count(), 1.0) / factor;
            }
            soft->last = now;
            soft->sheet.step(seconds);
            soft->glass.step(seconds);
            publishBend(w, *soft);
        }
        data.mask |= PAINT_SCREEN_WITH_TRANSFORMED_WINDOWS;
        effects->prePaintScreen(data);
    }

    void prePaintWindow(RenderView *view, EffectWindow *w, WindowPrePaintData &data) override
    {
        if (const auto it = m_soft.find(w); it != m_soft.end()) {
            data.setTransformed();
            if (!it->second->glass.gone()) {
                data.setTranslucent(); // what lies under it has to be painted
            }
        }
        effects->prePaintWindow(view, w, data);
    }

    bool paintScreen(const RenderTarget &target, const RenderViewport &viewport, int mask, const Region &region, LogicalOutput *screen) override
    {
        m_painting = true;
        m_screenTarget = target.framebuffer();
        const bool ok = effects->paintScreen(target, viewport, mask, region, screen);
        m_screenTarget = nullptr;
        m_painting = false;
        return ok;
    }

    bool drawWindow(const RenderTarget &target, const RenderViewport &viewport, EffectWindow *w, int mask, const Region &region, WindowPaintData &data) override
    {
        // Outside of a picture of a screen another effect takes a copy of the window, to melt it into the next size
        // (kwin/stretch). It has to be flat: a bend would be cut at the edges of that copy and stay in it.
        if (!m_painting) {
            return effects->drawWindow(target, viewport, w, mask, region, data);
        }
        if (const auto it = m_soft.find(w); it != m_soft.end() && m_shaders) {
            // an effect that paints the window into a picture of its own has nothing behind it there
            const bool glass = target.framebuffer() == m_screenTarget && !effects->activeFullScreenEffect()
                && it->second->glass.ready(*m_shaders, m_look, target, viewport, m_view, w, data, slack(it->second->sheet));
            setShader(w, glass ? m_shaders->window.get() : nullptr);
        }
        return OffscreenEffect::drawWindow(target, viewport, w, mask, region, data);
    }

    void postPaintScreen() override
    {
        for (auto it = m_soft.begin(); it != m_soft.end();) {
            if (!it->second->held && it->second->sheet.still() && it->second->glass.gone()) {
                if (it->second->published) {
                    it->first->setData(motion::JellyRole, QVariant());
                }
                unredirect(it->first);
                it = m_soft.erase(it);
            } else {
                ++it;
            }
        }
        // the last picture without the effect too, or the traces of the soft one stay
        effects->addRepaintFull();
        effects->postPaintScreen();
    }

protected:
    void apply(EffectWindow *w, int mask, WindowPaintData &data, WindowQuadList &quads) override
    {
        Q_UNUSED(mask)
        Q_UNUSED(data)
        const auto it = m_soft.find(w);
        if (it == m_soft.end() || quads.isEmpty()) {
            return;
        }
        const jelly::Sheet &sheet = it->second->sheet;
        const WindowQuad whole = quads.first(); // the frame and its shadow, counted from the frame's corner
        const double left = whole.left(), top = whole.top(), wide = whole.right() - left, high = whole.bottom() - top;
        if (wide <= 0 || high <= 0) {
            return;
        }
        // the lines of the grid, with one more on each side for the shadow; it goes with the edge it lies at
        constexpr int N = jelly::Sheet::N;
        const RectF frame = w->frameGeometry();
        const auto line = [](int i, double size, double from, double to) {
            return i < 0 ? from : i >= N ? to : size * i / (N - 1);
        };
        const auto corner = [&](int i, int j) {
            const double x = line(i, frame.width(), std::min(left, 0.0), std::max(whole.right(), frame.width()));
            const double y = line(j, frame.height(), std::min(top, 0.0), std::max(whole.bottom(), frame.height()));
            const jelly::Vec d = sheet.shift(std::clamp(i, 0, N - 1), std::clamp(j, 0, N - 1));
            return WindowVertex(x + d.x, y + d.y, (x - left) / wide, (y - top) / high);
        };
        quads.clear();
        quads.reserve((N + 1) * (N + 1));
        for (int j = -1; j < N; ++j) {
            for (int i = -1; i < N; ++i) {
                WindowQuad q;
                q[0] = corner(i, j);
                q[1] = corner(i + 1, j);
                q[2] = corner(i + 1, j + 1);
                q[3] = corner(i, j + 1);
                quads.append(q);
            }
        }
    }

private:
    struct Soft {
        jelly::Sheet sheet;
        drag::Glass glass;
        std::optional<std::chrono::steady_clock::time_point> last;
        bool held = true; // the button is still down
        bool resize = false;
        bool published = false; // motion::JellyRole is set on the window
    };

    static QByteArray packBend(const jelly::Sheet &sheet)
    {
        constexpr int N = jelly::Sheet::N;
        QByteArray bend(N * N * 2 * sizeof(double), Qt::Uninitialized);
        double *out = reinterpret_cast<double *>(bend.data());
        for (int j = 0; j < N; ++j) {
            for (int i = 0; i < N; ++i) {
                const jelly::Vec d = sheet.shift(i, j);
                *out++ = d.x;
                *out++ = d.y;
            }
        }
        return bend;
    }

    static void publishBend(EffectWindow *w, Soft &soft)
    {
        const bool hidden = w->window() && w->window()->excludeFromCapture();
        if (hidden && !soft.sheet.still()) {
            w->setData(motion::JellyRole, packBend(soft.sheet));
            soft.published = true;
        } else if (soft.published) {
            w->setData(motion::JellyRole, QVariant());
            soft.published = false;
        }
    }

    void readMaterial()
    {
        const QString path = liquid::runtimeDir() + QStringLiteral("/glass.json");
        const QFileInfo info(path);
        const QDateTime mtime = info.exists() ? info.lastModified() : QDateTime();
        const qint64 size = info.exists() ? info.size() : -1;
        if (m_materialLoaded && mtime == m_materialMtime && size == m_materialSize) {
            return;
        }
        m_materialLoaded = true;
        m_materialMtime = mtime;
        m_materialSize = size;
        QFile f(path);
        if (f.open(QIODevice::ReadOnly)) {
            m_look.material = liquid::material(QJsonDocument::fromJson(f.read(1 << 20)).object().value(QLatin1String("dragged")).toObject());
        }
    }

    /// how far the window reaches out of its place
    static double slack(const jelly::Sheet &sheet)
    {
        double most = 0;
        for (int j = 0; j < jelly::Sheet::N; ++j) {
            for (int i = 0; i < jelly::Sheet::N; ++i) {
                const jelly::Vec d = sheet.shift(i, j);
                most = std::max({most, std::abs(d.x), std::abs(d.y)});
            }
        }
        return most;
    }

    static jelly::Box box(const RectF &r)
    {
        return {r.x(), r.y(), r.width(), r.height()};
    }

    void watch(EffectWindow *w)
    {
        connect(w, &EffectWindow::windowStartUserMovedResized, this, &KvartsJelly::begin);
        connect(w, &EffectWindow::windowFrameGeometryChanged, this, &KvartsJelly::changed);
        connect(w, &EffectWindow::windowFinishUserMovedResized, this, [this](EffectWindow *window) {
            if (const auto it = m_soft.find(window); it != m_soft.end()) {
                it->second->held = false;
                it->second->glass.on = false;
                effects->addRepaintFull();
            }
        });
        connect(w, &EffectWindow::minimizedChanged, this, &KvartsJelly::release);
    }

    /// A window that is minimised while it wobbles goes to the effect that takes it away, see share.h
    void release(EffectWindow *w)
    {
        const auto it = m_soft.find(w);
        if (it == m_soft.end() || !w->isMinimized()) {
            return;
        }
        if (it->second->published) {
            w->setData(motion::JellyRole, QVariant());
        }
        if (effects->isEffectLoaded(QStringLiteral("kvartslamp"))) {
            w->setData(motion::BendRole, packBend(it->second->sheet));
        }
        unredirect(w);
        m_soft.erase(it);
        effects->addRepaintFull();
    }

    void begin(EffectWindow *w)
    {
        if (w->isSpecialWindow() || w->data(motion::LampRole).toBool()) {
            return;
        }
        // A window of the shell is a card with clear corners, which the glass of a moved window would fill. And the glass
        // under its plates is drawn flat (kwin/glass), so while there is such a plate the window has to stay flat too.
        const bool shell = ofShell(w->window()), plated = shell && w->surface() && !w->surface()->blurRegion().isEmpty();
        // without animations nothing wobbles; glass is not a movement, it only comes and goes at once
        const bool resize = w->isUserResize(), wanted = !plated && effects->animationTimeFactor() > 0 && (resize ? m_resize : m_move);
        const bool glass = !shell && (resize ? m_glassResize : m_glassMove) && m_shaders;
        if (glass) {
            readMaterial(); // as the look is now, a preview of it too
        }
        auto it = m_soft.find(w);
        if (it == m_soft.end()) {
            if (!wanted && !glass) {
                return;
            }
            it = m_soft.emplace(w, std::make_unique<Soft>()).first;
            it->second->sheet.setFeel(m_feel);
            redirect(w);
        }
        Soft &soft = *it->second;
        soft.held = wanted;
        soft.glass.on = glass;
        soft.resize = resize;
        const QPointF at = effects->cursorPos();
        soft.sheet.grab(box(w->frameGeometry()), {at.x(), at.y()});
        soft.sheet.calm(!wanted); // still swinging from the last time, and this must not wobble
        effects->addRepaintFull();
    }

    void changed(EffectWindow *w, const RectF &old)
    {
        const auto it = m_soft.find(w);
        if (it == m_soft.end()) {
            return;
        }
        Soft &soft = *it->second;
        const RectF now = w->frameGeometry();
        // A dragged window that gets another size (pulled off a tile, or put on one, or maximised) jumps: the glide shows
        // that, and the window arrives flat, however slow its program is to draw itself at the new size.
        const bool jump = !soft.resize && now.size() != old.size();
        soft.sheet.place(box(now), soft.held && !jump);
        if (jump) {
            soft.sheet.rest();
        }
        if (jump && soft.held) {
            const QPointF at = effects->cursorPos();
            soft.sheet.grab(box(now), {at.x(), at.y()});
        }
        effects->addRepaintFull();
    }

    bool m_move = true;
    bool m_resize = true;
    bool m_glassMove = false;
    bool m_glassResize = false;
    bool m_materialLoaded = false;
    QDateTime m_materialMtime;
    qint64 m_materialSize = -1;
    jelly::Feel m_feel;
    drag::Look m_look;
    std::unique_ptr<drag::Shaders> m_shaders;
    RenderView *m_view = nullptr; // the picture being painted
    GLFramebuffer *m_screenTarget = nullptr;
    bool m_painting = false; // between the start and the end of a picture of a screen
    std::unordered_map<EffectWindow *, std::unique_ptr<Soft>> m_soft;
};

KWIN_EFFECT_FACTORY_SUPPORTED_ENABLED(KvartsJelly, "jelly.json", return KvartsJelly::supported();, return KvartsJelly::enabledByDefault();)
}
#include "kvarts-jelly.moc"
