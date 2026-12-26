// One corner shape for every normal window (SSD, CSD, GTK, Electron, Chromium, Firefox, XWayland): cut at 45 degrees
// or rounded, and the border around windows the user pinned.
// Uses KWin's own corner clip (Item::setBorderRadius) and OutlinedBorderItem: no picture per window, no pass of
// our own, no direct-scanout penalty. KWin only knows round corners; cut-shader.h teaches its corner shader the
// second shape. If that does not work, windows are rounded.
//
// Reads ~/.local/share/kvarts/corners.json (written by kvarts-wmdeco):
//   { "radius": 12, "cut": 1, "pin_width": 2, "pin_color": "#f5f1ea" }
#include "cut-shader.h"

#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <opengl/eglcontext.h>
#include <scene/borderoutline.h>
#include <scene/borderradius.h>
#include <scene/outlinedborderitem.h>
#include <scene/surfaceitem.h>
#include <scene/windowitem.h>
#include <window.h>
#include <workspace.h>

#include <KPluginFactory>
#include <QColor>
#include <QDateTime>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>
#include <QStandardPaths>

#include <algorithm>
#include <cmath>
#include <memory>
#include <unordered_map>
#include <unordered_set>

namespace KWin
{

class KvartsCorners : public Effect
{
    Q_OBJECT
public:
    KvartsCorners()
    {
        loadConfig();
        teachCurrentContext();
        // a screen on another graphics card has a context of its own, and a new one may reuse an old address
        connect(workspace(), &Workspace::outputsChanged, this, [this] { m_taught.clear(); });
        connect(workspace(), &Workspace::windowAdded, this, [this](Window *w) { watch(w, false); });
        connect(workspace(), &Workspace::windowRemoved, this, &KvartsCorners::unwatch);
        connect(effects, &EffectsHandler::windowAdded, this, [this](EffectWindow *ew) {
            if (!ew || !ew->window()) {
                return;
            }
            Window *w = ew->window();
            if (m_states.find(w) == m_states.end()) {
                watch(w, false);
            } else {
                apply(w);
            }
        });
        for (Window *w : workspace()->windows()) {
            watch(w, true);
        }
        effects->addRepaintFull();
    }

    ~KvartsCorners() override
    {
        m_borders.clear();
        m_states.clear();
        // the shader may stay as it is (it draws round corners like KWin's own), the marked radii may not
        for (Window *w : workspace()->windows()) {
            if (w && !w->isDeleted() && w->windowItem()) {
                if (Item *wc = w->windowItem()->windowContainer(); wc && cut::isMarked(wc->borderRadius())) {
                    wc->setBorderRadius(BorderRadius(effectiveRadius(w)));
                }
            }
        }
    }

    /// KWin's default is true, and one such effect keeps every full-screen game and video from going straight to the
    /// screen; nothing is painted over a screen here
    bool blocksDirectScanout() const override
    {
        return false;
    }

    void reconfigure(ReconfigureFlags) override
    {
        loadConfig();
        teachCurrentContext();
        for (Window *w : workspace()->windows()) {
            if (m_states.find(w) == m_states.end()) {
                watch(w, true);
            } else {
                apply(w);
            }
        }
        effects->addRepaintFull();
    }

    bool paintScreen(const RenderTarget &renderTarget, const RenderViewport &viewport, int mask, const Region &deviceRegion, LogicalOutput *screen) override
    {
        // normally one lookup; a second graphics card gets its shaders before its first picture
        teachCurrentContext();
        return effects->paintScreen(renderTarget, viewport, mask, deviceRegion, screen);
    }

    void prePaintWindow(RenderView *view, EffectWindow *ew, WindowPrePaintData &data) override
    {
        if (ew && ew->window()) {
            Window *w = ew->window();
            if (eligibleForCorners(w)) {
                const BorderRadius outer = windowRadius(w);
                const BorderRadius target = clipRadius(w);
                if (w->borderRadius() != outer) {
                    m_applying = true;
                    w->setBorderRadius(outer);
                    m_applying = false;
                }
                if (WindowItem *wi = w->windowItem()) {
                    if (Item *wc = wi->windowContainer(); wc && wc->borderRadius() != target) {
                        wc->setBorderRadius(target);
                    }
                    // Ensure SurfaceItem inherits m_windowContainer's clip (frameGeometry)
                    // rather than overriding it with the outer CSD shadow surface rect.
                    if (SurfaceItem *si = wi->surfaceItem(); si && !si->borderRadius().isNull()) {
                        si->setBorderRadius(BorderRadius());
                    }
                }
            }
        }
        effects->prePaintWindow(view, ew, data);
    }

private:
    struct WinState {
        qint64 addedAtMs = 0;
        bool lastKeepAbove = false;
        bool userPinned = false;
    };

    static bool eligibleForCorners(const Window *w)
    {
        return w && !w->isDeleted()
            && (w->isNormalWindow() || w->isDialog())
            && !w->skipTaskbar() && !w->skipSwitcher();
    }

    static bool eligibleForPin(const Window *w)
    {
        return w && !w->isDeleted()
            && w->isNormalWindow()
            && !w->skipTaskbar() && !w->skipSwitcher();
    }

    void loadConfig()
    {
        m_radius = 0;
        m_cut = false;
        m_pinWidth = 0;
        m_pinColor = QColor();
        const QString dataPath = QStandardPaths::writableLocation(QStandardPaths::GenericDataLocation) + QStringLiteral("/kvarts/corners.json");
        const QString runPath = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QStringLiteral("/kvarts/corners.json");
        const QString chosen = QFile::exists(dataPath) ? dataPath : runPath;
        QFile f(chosen);
        if (!f.open(QIODevice::ReadOnly)) {
            qWarning() << "kvartscorners: cannot open" << chosen;
            return;
        }
        const QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
        m_radius = std::clamp<qreal>(o.value(QLatin1String("radius")).toDouble(0), 0, 48);
        m_cut = o.value(QLatin1String("cut")).toDouble(0) != 0;
        m_pinWidth = std::clamp<qreal>(o.value(QLatin1String("pin_width")).toDouble(0), 0, 12);
        m_pinColor = QColor(o.value(QLatin1String("pin_color")).toString());
    }

    void watch(Window *w, bool preexisting)
    {
        if (!eligibleForCorners(w)) {
            return;
        }
        m_states[w] = WinState{
            .addedAtMs = preexisting ? 0 : QDateTime::currentMSecsSinceEpoch(),
            .lastKeepAbove = w->keepAbove(),
            .userPinned = preexisting && w->keepAbove() && eligibleForPin(w),
        };
        connect(w, &Window::maximizedChanged, this, [this, w] { apply(w); });
        connect(w, &Window::fullScreenChanged, this, [this, w] { apply(w); });
        connect(w, &Window::borderRadiusChanged, this, [this, w] {
            if (!m_applying) {
                apply(w);
            }
        });
        connect(w, &Window::keepAboveChanged, this, [this, w](bool above) {
            auto it = m_states.find(w);
            if (it == m_states.end()) {
                return;
            }
            if (!above) {
                it->second.userPinned = false;
            } else if (!it->second.lastKeepAbove && eligibleForPin(w)) {
                const qint64 now = QDateTime::currentMSecsSinceEpoch();
                if (it->second.addedAtMs == 0 || (now - it->second.addedAtMs) >= 400) {
                    it->second.userPinned = true;
                }
            }
            it->second.lastKeepAbove = above;
            apply(w);
        });
        connect(w, &Window::targetScaleChanged, this, [this, w] { apply(w); });
        connect(w, &Window::frameGeometryChanged, this, [this, w] { updateOutline(w); });
        apply(w);
    }

    void unwatch(Window *w)
    {
        m_borders.erase(w);
        m_states.erase(w);
    }

    qreal effectiveRadius(const Window *w) const
    {
        if (m_radius <= 0 || w->isFullScreen() || w->maximizeMode() == MaximizeFull) {
            return 0;
        }
        return m_radius;
    }

    bool cutting() const
    {
        return m_cut && !m_failed;
    }

    /// what the window says about itself. Only the blur behind it reads this, with a shader of its own that knows
    /// round corners only: the circle that touches the slope from inside keeps the blur within the window
    BorderRadius windowRadius(const Window *w) const
    {
        const qreal r = effectiveRadius(w);
        return BorderRadius(cutting() ? r * (1 + M_SQRT1_2) : r);
    }

    /// what clips the window's picture
    BorderRadius clipRadius(const Window *w) const
    {
        const qreal r = effectiveRadius(w);
        if (r <= 0 || !cutting()) {
            return BorderRadius(r);
        }
        return cut::marked(r, w->targetScale());
    }

    /// makes the shaders of the context in use able to cut; does nothing the second time
    void teachCurrentContext()
    {
        if (!cutting() || !effects->isOpenGLCompositing()) {
            return;
        }
        EglContext *context = EglContext::currentContext();
        if (!context || m_taught.contains(context) || ShaderManager::instance()->isShaderBound()) {
            return;
        }
        const QString why = cut::teach();
        const QString marker = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QStringLiteral("/kvarts/corners-rounded");
        if (why.isEmpty()) {
            m_taught.insert(context);
            QFile::remove(marker);
            return;
        }
        m_failed = true;
        qWarning().noquote() << "kvartscorners: this KWin cannot cut corners, windows are rounded:" << why;
        // kvarts-wmdeco then draws the frames rounded too
        QDir().mkpath(QFileInfo(marker).absolutePath());
        QFile f(marker);
        if (f.open(QIODevice::WriteOnly)) {
            f.close();
        }
        // not from here: a picture may be under way
        QMetaObject::invokeMethod(this, [this] { reconfigure(ReconfigureAll); }, Qt::QueuedConnection);
    }

    bool wantsPinOutline(const Window *w) const
    {
        if (!eligibleForPin(w) || !w->keepAbove()) {
            return false;
        }
        if (m_pinWidth <= 0 || !m_pinColor.isValid() || w->isFullScreen() || w->maximizeMode() == MaximizeFull) {
            return false;
        }
        auto it = m_states.find(const_cast<Window *>(w));
        return it != m_states.end() && it->second.userPinned;
    }

    void apply(Window *w)
    {
        if (!eligibleForCorners(w)) {
            m_borders.erase(w);
            return;
        }
        const BorderRadius outer = windowRadius(w);
        const BorderRadius target = clipRadius(w);
        if (w->borderRadius() != outer) {
            m_applying = true;
            w->setBorderRadius(outer);
            m_applying = false;
        }
        if (WindowItem *wi = w->windowItem()) {
            if (Item *wc = wi->windowContainer(); wc && wc->borderRadius() != target) {
                wc->setBorderRadius(target);
                wc->scheduleRepaint(wc->rect());
            }
            if (SurfaceItem *si = wi->surfaceItem(); si && !si->borderRadius().isNull()) {
                si->setBorderRadius(BorderRadius());
            }
        }
        updateOutline(w);
    }

    void updateOutline(Window *w)
    {
        if (!wantsPinOutline(w) || !w->windowItem()) {
            m_borders.erase(w);
            return;
        }
        const qreal r = effectiveRadius(w);
        const RectF inner(QPointF(0, 0), w->frameGeometry().size());
        const BorderOutline outline(m_pinWidth, m_pinColor, cutting() && r > 0 ? cut::marked(r, w->targetScale()) : BorderRadius(r));
        auto it = m_borders.find(w);
        if (it == m_borders.end() || !it->second) {
            auto item = std::make_unique<OutlinedBorderItem>(inner, outline, w->windowItem());
            item->setZ(1000);
            m_borders[w] = std::move(item);
        } else {
            it->second->setInnerRect(inner);
            it->second->setOutline(outline);
        }
    }

    qreal m_radius = 0;
    bool m_cut = false;
    bool m_failed = false; // the shaders could not be changed: rounded until the effect is loaded again
    std::unordered_set<EglContext *> m_taught;
    qreal m_pinWidth = 0;
    QColor m_pinColor;
    bool m_applying = false;
    std::unordered_map<Window *, WinState> m_states;
    std::unordered_map<Window *, std::unique_ptr<OutlinedBorderItem>> m_borders;
};

KWIN_EFFECT_FACTORY(KvartsCorners, "metadata.json")
} // namespace KWin

#include "kvarts-corners.moc"
