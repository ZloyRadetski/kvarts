// Wobbly windows: a window that is dragged or resized is soft. The physics are in jelly.h, this file feeds them with
// what KWin does to the window and draws the result.
//
// Instead of KWin's own "wobblywindows": that one folds a small window over itself, depends on the frame rate and
// keeps wobbling in a move that starts right after a resize.
// Options: kwinrc [Effect-kvartsjelly] Move, Resize, Softness, Bounce (settings/71-animations.toml).
#include <core/output.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <effect/offscreeneffect.h>
#include <scene/scene.h>

#include <KConfigGroup>
#include <KPluginFactory>
#include <KSharedConfig>
#include <chrono>
#include <memory>
#include <unordered_map>

#include "jelly.h"
#include "share.h"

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
        m_move = group.readEntry("Move", true);
        m_resize = group.readEntry("Resize", true);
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
        data.mask |= PAINT_SCREEN_WITH_TRANSFORMED_WINDOWS;
        effects->prePaintScreen(data);
    }

    void prePaintWindow(RenderView *view, EffectWindow *w, WindowPrePaintData &data) override
    {
        if (const auto it = m_soft.find(w); it != m_soft.end()) {
            Soft &soft = *it->second;
            // two screens draw at their own pace: only the time that has not been counted yet
            const auto now = view->nextPresentationTimestamp();
            double seconds = 0;
            if (soft.last && now > *soft.last) {
                const double factor = std::max(effects->animationTimeFactor(), 0.05); // the user's speed of all animations
                seconds = std::min(std::chrono::duration<double>(now - *soft.last).count(), 0.1) / factor;
            }
            if (!soft.last || now > *soft.last) {
                soft.last = now;
            }
            soft.sheet.step(seconds);
            data.setTransformed();
        }
        effects->prePaintWindow(view, w, data);
    }

    void postPaintScreen() override
    {
        for (auto it = m_soft.begin(); it != m_soft.end();) {
            if (!it->second->held && it->second->sheet.still()) {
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
        std::optional<std::chrono::nanoseconds> last;
        bool held = true; // the button is still down
        bool resize = false;
    };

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
        if (effects->isEffectLoaded(QStringLiteral("kvartslamp"))) {
            constexpr int N = jelly::Sheet::N;
            QByteArray bend(N * N * 2 * sizeof(double), Qt::Uninitialized);
            double *out = reinterpret_cast<double *>(bend.data());
            for (int j = 0; j < N; ++j) {
                for (int i = 0; i < N; ++i) {
                    const jelly::Vec d = it->second->sheet.shift(i, j);
                    *out++ = d.x;
                    *out++ = d.y;
                }
            }
            w->setData(motion::BendRole, bend);
        }
        unredirect(w);
        m_soft.erase(it);
        effects->addRepaintFull();
    }

    void begin(EffectWindow *w)
    {
        if (w->isSpecialWindow() || w->data(motion::LampRole).toBool() || effects->animationTimeFactor() <= 0) {
            return;
        }
        const bool resize = w->isUserResize(), wanted = resize ? m_resize : m_move;
        auto it = m_soft.find(w);
        if (it == m_soft.end()) {
            if (!wanted) {
                return;
            }
            it = m_soft.emplace(w, std::make_unique<Soft>()).first;
            it->second->sheet.setFeel(m_feel);
            redirect(w);
        }
        Soft &soft = *it->second;
        soft.held = wanted;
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
        // a dragged window that gets another size (pulled off a tile, or put on one) jumps: the glide shows that
        const bool jump = !soft.resize && now.size() != old.size();
        soft.sheet.place(box(now), soft.held && !jump);
        if (jump && soft.held) {
            const QPointF at = effects->cursorPos();
            soft.sheet.grab(box(now), {at.x(), at.y()});
        }
        effects->addRepaintFull();
    }

    bool m_move = true;
    bool m_resize = true;
    jelly::Feel m_feel;
    std::unordered_map<EffectWindow *, std::unique_ptr<Soft>> m_soft;
};

KWIN_EFFECT_FACTORY_SUPPORTED_ENABLED(KvartsJelly, "jelly.json", return KvartsJelly::supported();, return KvartsJelly::enabledByDefault();)
}
#include "kvarts-jelly.moc"
