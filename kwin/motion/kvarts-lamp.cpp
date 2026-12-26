// The magic lamp as on a Mac: a minimised window bends into a neck and is poured into its taskbar icon; a restored one
// comes back the same way. The shape is in genie.h, this file runs it.
//
// Instead of KWin's own "magiclamp", which only squeezes the window in a straight line. Where the icon is, the taskbar
// says (crates/kvarts-wmd/src/lamp.rs).
// Options: kwinrc [Effect-kvartslamp] Duration (settings/71-animations.toml).
#include <core/output.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <effect/offscreeneffect.h>
#include <effect/timeline.h>
#include <window.h>

#include <KConfigGroup>
#include <KPluginFactory>
#include <KSharedConfig>
#include <chrono>
#include <unordered_map>

#include "genie.h"
#include "share.h"

namespace KWin
{
class KvartsLamp : public OffscreenEffect
{
    Q_OBJECT
public:
    KvartsLamp()
    {
        reconfigure(ReconfigureAll);
        setVertexSnappingMode(RenderGeometry::VertexSnappingMode::None);
        connect(effects, &EffectsHandler::windowAdded, this, &KvartsLamp::watch);
        connect(effects, &EffectsHandler::windowDeleted, this, [this](EffectWindow *w) {
            m_runs.erase(w);
        });
        // the window behind may come to the front a moment after this one began to go
        connect(effects, &EffectsHandler::stackingOrderChanged, this, &KvartsLamp::liftAll);
        connect(effects, &EffectsHandler::windowActivated, this, &KvartsLamp::liftAll);
        connect(effects, &EffectsHandler::screenAboutToLock, this, &KvartsLamp::dropAll);
        connect(effects, &EffectsHandler::screenLockingChanged, this, &KvartsLamp::dropAll);
        const auto windows = effects->stackingOrder();
        for (EffectWindow *w : windows) {
            watch(w);
        }
    }

    ~KvartsLamp() override
    {
        dropAll();
        for (auto &[w, run] : m_runs) {
            w->setData(motion::LampRole, QVariant()); // or the jelly would never have this window again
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
        const int ms = std::clamp(config->group(QStringLiteral("Effect-kvartslamp")).readEntry("Duration", 520), 50, 5000);
        m_duration = std::chrono::milliseconds(int(ms * effects->animationTimeFactor()));
    }

    bool isActive() const override
    {
        return !m_runs.empty();
    }

    int requestedEffectChainPosition() const override
    {
        return 50; // where KWin's own is
    }

    void prePaintScreen(ScreenPrePaintData &data) override
    {
        data.mask |= PAINT_SCREEN_WITH_TRANSFORMED_WINDOWS;
        effects->prePaintScreen(data);
    }

    void prePaintWindow(RenderView *view, EffectWindow *w, WindowPrePaintData &data) override
    {
        if (const auto it = m_runs.find(w); it != m_runs.end()) {
            it->second.time.advance(view);
            data.setTransformed();
            data.setTranslucent();
        }
        effects->prePaintWindow(view, w, data);
    }

    void postPaintScreen() override
    {
        for (auto it = m_runs.begin(); it != m_runs.end();) {
            if (it->second.time.done()) {
                drop(it->first, it->second);
                unredirect(it->first);
                it->first->setData(motion::LampRole, QVariant());
                it = m_runs.erase(it);
            } else {
                ++it;
            }
        }
        effects->addRepaintFull();
        effects->postPaintScreen();
    }

protected:
    void apply(EffectWindow *w, int mask, WindowPaintData &data, WindowQuadList &quads) override
    {
        Q_UNUSED(mask)
        const auto it = m_runs.find(w);
        if (it == m_runs.end() || quads.isEmpty()) {
            return;
        }
        const RectF frame = w->frameGeometry();
        if (frame.width() <= 0 || frame.height() <= 0) {
            return;
        }
        Run &run = it->second;
        const double t = run.time.value();
        // it was minimised while it wobbled: the jelly's shape is evened out while the neck forms
        if (const QByteArray left = w->data(motion::BendRole).toByteArray(); !left.isEmpty()) {
            run.bend = motion::Bend::unpack(left.constData(), left.size());
            run.soft = 1;
            w->setData(motion::BendRole, QVariant());
        }
        const bool soft = run.bend && run.soft > 0;
        if (soft) {
            run.soft = run.time.direction() == TimeLine::Forward ? std::min(run.soft, 1 - genie::smooth(t / 0.5))
                                                                 : run.turnedSoft * t / std::max(run.turnedAt, 1e-3);
        }
        const genie::Lamp lamp({frame.x(), frame.y(), frame.width(), frame.height()}, run.icon, run.side, t);
        // fine along the way the window goes, where the neck bends; across it everything is straight
        const bool sideways = run.side == genie::Side::Left || run.side == genie::Side::Right;
        const int across = soft ? 24 : 8;
        quads = quads.makeRegularGrid(sideways ? 72 : across, sideways ? across : 72);
        for (WindowQuad &q : quads) {
            for (int i = 0; i < 4; ++i) {
                double u = q[i].x() / frame.width(), v = q[i].y() / frame.height();
                if (soft) {
                    double x, y;
                    run.bend.at(u, v, x, y);
                    u += x * run.soft / frame.width();
                    v += y * run.soft / frame.height();
                }
                const genie::Spot s = lamp.at(u, v);
                q[i].move(s.x - frame.x(), s.y - frame.y());
            }
        }
        data.multiplyOpacity(genie::Lamp::opacity(t));
    }

private:
    struct Run {
        TimeLine time;
        genie::Rect icon;
        genie::Side side = genie::Side::Bottom;
        motion::Bend bend; // what was left of the jelly, how much of it still shows, and that at the last turn back
        double soft = 0, turnedSoft = 0, turnedAt = 1;
        bool lifted = false; // drawn above a full-screen window
        EffectWindowVisibleRef visible; // a minimised window is drawn until it has arrived
    };

    /// KWin puts an active full-screen window above everything, and it becomes active the moment the window over it is
    /// minimised: the lamp would run unseen behind it. Only then the window is drawn on top while it moves, so that it
    /// still goes behind the taskbar elsewhere. Once lifted it stays so to the end; never over the lock screen.
    void lift(EffectWindow *w, Run &run)
    {
        // one that comes back is activated and is on top by itself; one that is not belongs behind
        if (run.lifted || !w->isMinimized() || effects->isScreenLocked()) {
            return;
        }
        const auto windows = effects->stackingOrder();
        const RectF from = w->frameGeometry();
        for (const EffectWindow *other : windows) {
            if (other != w && other->isFullScreen() && !other->isMinimized() && !other->isDeleted() && other->isOnCurrentDesktop()
                && other->window()->isActive() && other->frameGeometry().intersects(from)) {
                w->elevate(true);
                run.lifted = true;
                return;
            }
        }
    }

    void liftAll()
    {
        for (auto &[w, run] : m_runs) {
            lift(w, run);
        }
    }

    void drop(EffectWindow *w, Run &run)
    {
        if (run.lifted) {
            w->elevate(false);
            run.lifted = false;
        }
    }

    void dropAll()
    {
        for (auto &[w, run] : m_runs) {
            drop(w, run);
        }
    }

    void watch(EffectWindow *w)
    {
        connect(w, &EffectWindow::minimizedChanged, this, &KvartsLamp::start);
    }

    void start(EffectWindow *w)
    {
        if (effects->activeFullScreenEffect() || m_duration.count() <= 0) {
            return;
        }
        const bool away = w->isMinimized();
        const auto direction = away ? TimeLine::Forward : TimeLine::Backward;
        auto [it, fresh] = m_runs.try_emplace(w);
        Run &run = it->second;
        if (fresh) {
            const RectF screen = w->screen()->geometry();
            RectF icon = w->iconGeometry();
            if (icon.isEmpty()) {
                // nobody said where its icon is: the middle of the lower edge, above a bar that is there
                const RectF area = effects->clientArea(MaximizeArea, w);
                icon = RectF(screen.center().x() - 24, area.bottom(), 48, 48);
            }
            run.icon = {icon.x(), icon.y(), icon.width(), icon.height()};
            // the icon may be on another screen than the window
            const LogicalOutput *output = effects->screenAt(icon.center().toPoint());
            const RectF home = output ? RectF(output->geometry()) : screen;
            run.side = genie::sideOf(run.icon, {home.x(), home.y(), home.width(), home.height()});
            run.time = TimeLine(m_duration, direction);
            run.time.setEasingCurve(QEasingCurve::Linear); // genie.h has a curve for each part
            redirect(w);
            w->setData(motion::LampRole, true);
        } else if (run.time.direction() != direction) {
            run.turnedAt = run.time.value();
            run.turnedSoft = run.soft;
            run.time.toggleDirection(); // changed its mind: from where it is now
        }
        run.visible = EffectWindowVisibleRef(w, EffectWindow::PAINT_DISABLED_BY_MINIMIZE);
        lift(w, run);
        effects->addRepaintFull();
    }

    std::chrono::milliseconds m_duration{520};
    std::unordered_map<EffectWindow *, Run> m_runs;
};

KWIN_EFFECT_FACTORY_SUPPORTED_ENABLED(KvartsLamp, "lamp.json", return KvartsLamp::supported();, return KvartsLamp::enabledByDefault();)
}
#include "kvarts-lamp.moc"
