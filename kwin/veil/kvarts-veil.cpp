// A window hidden from screen sharing can leave a black or a blurred shape instead of nothing,
// and shows a local-only indicator (border, dashed border, corner brackets, and/or top badge)
// while the screen is actively being shared or recorded.
//
// KWin itself keeps the window out of every share, recording and screenshot (Window::excludeFromCapture), and that is
// never switched off here: this effect only paints a shape where the window would have been. Without the effect, without
// its file or when anything fails, the window is simply absent.
//
// Local indicators are attached as child Scene Items of `WindowItem`: KWin automatically omits the whole WindowItem
// subtree from every capture view, and `blurred()` filters them out when sampling average colours, so viewers never
// see the indicator or its colour.
//
// The blurred shape is not a filter over the window: it is made of a few average colours, one per CELL × CELL points,
// taken at most once a second. What the picture does not contain cannot be sharpened back.
//
// Reads $KVARTS_RUNTIME_DIR/veil.json (written by kvarts-wmd): the first match wins, "absent" is the default
//   {
//     "look": "absent|black|blur",
//     "apps": { "<class or desktop id, lower case>": look },
//     "windows": { "<id>": look },
//     "sharing": true|false,
//     "shared_windows": ["<id>"],
//     "mark": "off|outline|dashed|corners|badge|outline_badge|dashed_badge|corners_badge",
//     "mark_width": 2,
//     "mark_color": "#af52de"
//   }
#include <core/rendertarget.h>
#include <core/renderviewport.h>
#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <effect/effectwindow.h>
#include <opengl/eglcontext.h>
#include <opengl/glframebuffer.h>
#include <opengl/glshader.h>
#include <opengl/glshadermanager.h>
#include <opengl/gltexture.h>
#include <opengl/glvertexbuffer.h>
#include <scene/borderoutline.h>
#include <scene/borderradius.h>
#include <scene/imageitem.h>
#include <scene/itemrenderer.h>
#include <scene/outlinedborderitem.h>
#include <scene/scene.h>
#include <scene/windowitem.h>
#include <scene/workspacescene.h>
#include <window.h>
#include <workspace.h>

#include <KPluginFactory>
#include <QColor>
#include <QFile>
#include <QHash>
#include <QImage>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPainter>
#include <QPainterPath>
#include <QPointer>
#include <QSet>
#include <QStandardPaths>
#include <QTimer>
#include <QUuid>

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <memory>
#include <unordered_map>
#include <unordered_set>
#include <vector>

#include "share.h"

namespace KWin
{

class KvartsVeil : public Effect
{
    Q_OBJECT
public:
    KvartsVeil()
    {
        loadConfig();
        m_refresh.setSingleShot(true);
        connect(&m_refresh, &QTimer::timeout, this, &KvartsVeil::repaintBlurred);
        connect(workspace(), &Workspace::windowAdded, this, &KvartsVeil::watch);
        connect(workspace(), &Workspace::windowRemoved, this, &KvartsVeil::forget);
        connect(effects, &EffectsHandler::windowAdded, this, [this](EffectWindow *ew) {
            if (!ew || !ew->window()) {
                return;
            }
            Window *w = ew->window();
            if (!m_watched.contains(w)) {
                watch(w);
            } else {
                updateMark(w);
            }
        });
        for (Window *w : workspace()->windows()) {
            watch(w);
        }
    }

    ~KvartsVeil() override
    {
        clearAllMarks();
        effects->makeOpenGLContextCurrent();
        m_blurred.clear();
        m_black.reset();
        m_bentShader.reset();
    }

    /// KWin's default is true, and one such effect keeps every full-screen game and video from going straight to the
    /// screen; nothing is painted over a screen here
    bool blocksDirectScanout() const override
    {
        return false;
    }

    bool isActive() const override
    {
        return (!m_hidden.empty() || !m_veils.empty()) && !(m_look == Absent && m_apps.isEmpty() && m_windows.isEmpty());
    }

    void reconfigure(ReconfigureFlags) override
    {
        loadConfig();
        effects->makeOpenGLContextCurrent();
        m_blurred.clear();
        refreshAllMarks();
        effects->addRepaintFull();
    }

    void prePaintScreen(ScreenPrePaintData &data) override
    {
        m_veils.clear();
        m_order.clear();
        m_next = 0;
        // Let downstream effects run first so data.mask is final and kvarts-jelly has stepped & published live bends.
        effects->prePaintScreen(data);
        // a picture for somebody else: no monitor behind the view
        auto *view = data.view && !data.view->backendOutput() ? qobject_cast<SceneView *>(data.view) : nullptr;
        if (!view) {
            return;
        }
        const bool canPaint = !(data.mask & PAINT_SCREEN_TRANSFORMED) && !effects->activeFullScreenEffect()
            && !(m_look == Absent && m_apps.isEmpty() && m_windows.isEmpty());
        if (canPaint) {
            collect(view, data.paint);
        } else if (auto seen = m_last.find(view); seen != m_last.end() && !seen->second.empty()) {
            for (const Veil &v : seen->second) {
                data.paint |= v.bounds.roundedOut();
            }
            seen->second.clear();
        }
    }

    bool paintScreen(const RenderTarget &target, const RenderViewport &viewport, int mask, const Region &region, LogicalOutput *screen) override
    {
        if (m_veils.empty()) {
            return effects->paintScreen(target, viewport, mask, region, screen);
        }
        m_region = region & viewport.deviceRect();
        const bool ok = effects->paintScreen(target, viewport, mask, region, screen);
        // those with no window above them, and then again what lies above all windows: the pointer
        if (ok && m_next < m_veils.size()) {
            paintBelow(target, viewport, SIZE_MAX);
            auto *scene = effects->scene();
            auto *view = m_view;
            return scene->renderer(view->renderDevice())->renderItem(target, viewport, scene->overlayItem(), PAINT_SCREEN_TRANSFORMED, m_region, WindowPaintData{},
                [view](Item *i) { return !view->shouldRenderItem(i); }, [view](Item *i) { return view->shouldRenderHole(i); });
        }
        return ok;
    }

    bool paintWindow(const RenderTarget &target, const RenderViewport &viewport, EffectWindow *w, int mask, const Region &region, WindowPaintData &data) override
    {
        if (m_next < m_veils.size()) {
            if (auto it = m_order.find(w->window()); it != m_order.end()) {
                paintBelow(target, viewport, it->second);
            }
        }
        return effects->paintWindow(target, viewport, w, mask, region, data);
    }

private:
    enum Look { Absent, Black, Blur };
    enum class MarkFrame { None, Outline, Dashed, Corners };
    using Clock = std::chrono::steady_clock;
    static constexpr auto EVERY = std::chrono::milliseconds(1000);
    static constexpr double CELL = 48; // logical points; a line of text is 15 to 20 high
    static constexpr int Z_FRAME = 1001; // above kvarts-corners' pin border (1000)
    static constexpr int Z_BADGE = 1002;

    struct Blurred {
        std::unique_ptr<GLTexture> texture;
        Clock::time_point at;
        QSizeF size;
        bool changed = true;
        quint64 serial = 0;
    };
    struct Veil {
        Window *window;
        Look look;
        size_t order;
        RectF rect;
        RectF bounds;
        quint64 serial;
        motion::Bend bend;
        bool operator==(const Veil &o) const
        {
            return window == o.window && look == o.look && rect == o.rect && bounds == o.bounds && serial == o.serial && bend == o.bend;
        }
    };

    struct CornerShape {
        bool cut = false;
        qreal radius = 0;
        BorderRadius raw;
    };

    struct CornerKey {
        MarkFrame frame = MarkFrame::None;
        bool cut = false;
        bool inset = false;
        int radiusEighths = 0;
        int boxEighths = 0;
        int widthEighths = 0;
        int scaleHundredths = 100;
        QRgb color = 0;
        bool operator==(const CornerKey &) const = default;
    };

    struct BadgeKey {
        bool cut = false;
        int scaleHundredths = 100;
        QRgb color = 0;
        bool operator==(const BadgeKey &) const = default;
    };

    struct EdgeKey {
        int lenPx = 0;
        int widthEighths = 0;
        int scaleHundredths = 100;
        QRgb color = 0;
        bool operator==(const EdgeKey &) const = default;
    };

    struct WindowMark {
        std::unique_ptr<OutlinedBorderItem> outline;
        std::array<std::unique_ptr<ImageItem>, 4> corners; // TL, TR, BL, BR
        std::array<std::unique_ptr<ImageItem>, 4> edges;   // T, B, L, R
        std::unique_ptr<ImageItem> badge;
        CornerKey cornerKey;
        EdgeKey hEdgeKey;
        EdgeKey vEdgeKey;
        BadgeKey badgeKey;
    };

    static Look look(const QJsonValue &v)
    {
        const QString s = v.toString();
        return s == QLatin1String("black") ? Black : s == QLatin1String("blur") ? Blur : Absent;
    }

    static std::pair<MarkFrame, bool> parseMark(const QString &s)
    {
        if (s == QLatin1String("off")) {
            return {MarkFrame::None, false};
        }
        if (s == QLatin1String("outline")) {
            return {MarkFrame::Outline, false};
        }
        if (s == QLatin1String("dashed")) {
            return {MarkFrame::Dashed, false};
        }
        if (s == QLatin1String("corners")) {
            return {MarkFrame::Corners, false};
        }
        if (s == QLatin1String("badge")) {
            return {MarkFrame::None, true};
        }
        if (s == QLatin1String("outline_badge")) {
            return {MarkFrame::Outline, true};
        }
        if (s == QLatin1String("dashed_badge")) {
            return {MarkFrame::Dashed, true};
        }
        if (s == QLatin1String("corners_badge")) {
            return {MarkFrame::Corners, true};
        }
        return {MarkFrame::Corners, false};
    }

    void loadConfig()
    {
        m_look = Absent;
        m_apps.clear();
        m_windows.clear();
        m_sharing = false;
        m_sharedWindows.clear();
        m_markFrame = MarkFrame::Corners;
        m_markBadge = false;
        m_markWidth = 2;
        m_markColor = QColor(QStringLiteral("#af52de"));

        QString dir = qEnvironmentVariable("KVARTS_RUNTIME_DIR");
        if (dir.isEmpty()) {
            dir = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QStringLiteral("/kvarts");
        }
        QFile f(dir + QStringLiteral("/veil.json"));
        if (!f.open(QIODevice::ReadOnly)) {
            return;
        }
        const QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
        m_look = look(o.value(QLatin1String("look")));
        const QJsonObject apps = o.value(QLatin1String("apps")).toObject(), windows = o.value(QLatin1String("windows")).toObject();
        for (auto it = apps.begin(); it != apps.end(); ++it) {
            m_apps.insert(it.key(), look(it.value()));
        }
        for (auto it = windows.begin(); it != windows.end(); ++it) {
            m_windows.insert(QUuid::fromString(it.key()), look(it.value()));
        }
        m_sharing = o.value(QLatin1String("sharing")).toBool(false);
        for (const QJsonValue &v : o.value(QLatin1String("shared_windows")).toArray()) {
            const QUuid id = QUuid::fromString(v.toString());
            if (!id.isNull()) {
                m_sharedWindows.insert(id);
            }
        }
        if (o.contains(QLatin1String("mark"))) {
            const auto [frame, badge] = parseMark(o.value(QLatin1String("mark")).toString());
            m_markFrame = frame;
            m_markBadge = badge;
        }
        m_markWidth = std::clamp<qreal>(o.value(QLatin1String("mark_width")).toDouble(2), 1, 8);
        const QColor c(o.value(QLatin1String("mark_color")).toString());
        if (c.isValid()) {
            m_markColor = c;
        }
    }

    /// dialogs and menus look like the window they belong to
    Look lookOf(const Window *w) const
    {
        for (int i = 0; w->transientFor() && i < 32; ++i) {
            w = w->transientFor();
        }
        const QString cls = w->resourceClass().toLower();
        // notifications of our shell have no place of their own on the screen, and the surface of a menu we draw for a
        // program (scope "tooltip") is as large as the screen
        if (w->isNotification() || w->isCriticalNotification() || ((w->isUtility() || w->isTooltip()) && cls.endsWith(QLatin1String("quickshell")) && w->captionNormal().isEmpty())) {
            return Absent;
        }
        if (auto it = m_windows.find(w->internalId()); it != m_windows.end()) {
            return *it;
        }
        for (const QString &name : {w->desktopFileName().toLower(), cls}) {
            if (auto it = m_apps.find(name); it != m_apps.end()) {
                return *it;
            }
        }
        return m_look;
    }

    void watch(Window *w)
    {
        if (!w || m_watched.contains(w)) {
            return;
        }
        m_watched.insert(w);
        if (w->excludeFromCapture()) {
            m_hidden.insert(w);
        }
        connect(w, &Window::damaged, this, [this, w] {
            if (auto it = m_blurred.find(w); it != m_blurred.end()) {
                it->second.changed = true;
            }
        });
        connect(w, &Window::excludeFromCaptureChanged, this, [this, w] {
            if (w->excludeFromCapture()) {
                m_hidden.insert(w);
            } else {
                m_hidden.erase(w);
            }
            if (m_blurred.contains(w)) {
                effects->makeOpenGLContextCurrent();
                m_blurred.erase(w);
            }
            updateMark(w);
        });
        auto refresh = [this, w] {
            if (m_sharing && w->excludeFromCapture()) {
                updateMark(w);
            }
        };
        connect(w, &Window::frameGeometryChanged, this, [refresh](const RectF &) { refresh(); });
        connect(w, &Window::maximizedChanged, this, refresh);
        connect(w, &Window::fullScreenChanged, this, refresh);
        connect(w, &Window::tileChanged, this, [refresh](Tile *) { refresh(); });
        connect(w, &Window::targetScaleChanged, this, refresh);
        // kvarts-corners sets w->setBorderRadius() right before wc->setBorderRadius(), so read on the next tick
        QPointer<Window> guard(w);
        connect(w, &Window::borderRadiusChanged, this, [this, guard] {
            if (!guard || !m_sharing || !guard->excludeFromCapture()) {
                return;
            }
            QMetaObject::invokeMethod(this, [this, guard] {
                if (guard && m_watched.contains(guard)) {
                    updateMark(guard);
                }
            }, Qt::QueuedConnection);
        });
        updateMark(w);
    }

    void forget(Window *w)
    {
        m_watched.erase(w);
        if (!w->excludeFromCapture() || w->isDeleted()) {
            m_hidden.erase(w);
        }
        clearMark(w);
        if (m_blurred.contains(w)) {
            effects->makeOpenGLContextCurrent();
            m_blurred.erase(w);
        }
    }

    // ---- local-only indicator on hidden windows while sharing -------------------------------------------------------

    static bool isInset(const Window *w)
    {
        return w->isFullScreen() || w->maximizeMode() != MaximizeRestore || w->tile() != nullptr;
    }

    static CornerShape cornerShapeOf(const Window *w, bool inset)
    {
        if (inset) {
            return {false, 0, BorderRadius(0)};
        }
        const qreal scale = std::max<qreal>(1.0, w->targetScale());
        BorderRadius r;
        if (WindowItem *wi = w->windowItem()) {
            if (Item *wc = wi->windowContainer()) {
                r = wc->borderRadius();
            }
        }
        if (r.isNull()) {
            r = w->borderRadius();
        }
        const qreal tl = r.topLeft(), tr = r.topRight(), bl = r.bottomLeft(), br = r.bottomRight();
        const bool isCut = std::abs(tl - br) < 1e-3 && std::abs(tr - bl) < 1e-3 && (tr - tl) * scale > 1.5;
        if (isCut) {
            const qreal a = tl * scale;
            const qreal b = tr * scale;
            const qreal cutPx = std::max<qreal>(0.0, (a - 1.0 + std::clamp(b - a - 4.0, 0.0, 7.0) / 8.0) / scale);
            return {true, cutPx, r};
        }
        const qreal rad = std::max<qreal>(0.0, tl);
        return {false, rad, BorderRadius(rad)};
    }

    bool wantsMark(const Window *w) const
    {
        if (!m_sharing || (m_markFrame == MarkFrame::None && !m_markBadge) || !m_markColor.isValid()) {
            return false;
        }
        if (!w || w->isDeleted() || !w->excludeFromCapture() || !w->windowItem()) {
            return false;
        }
        if (!(w->isNormalWindow() || w->isDialog()) || w->skipTaskbar() || w->skipSwitcher()) {
            return false;
        }
        if (m_sharedWindows.contains(w->internalId())) {
            return false;
        }
        const QSizeF sz = w->frameGeometry().size();
        return sz.width() >= 24 && sz.height() >= 24;
    }

    template<typename T>
    void dropItem(std::unique_ptr<T> &slot)
    {
        if (slot) {
            m_markItems.erase(slot.get());
            slot.reset();
        }
    }

    void dropMarkItems(WindowMark &m)
    {
        dropItem(m.outline);
        for (auto &c : m.corners) {
            dropItem(c);
        }
        for (auto &e : m.edges) {
            dropItem(e);
        }
        dropItem(m.badge);
    }

    void clearMark(Window *w)
    {
        if (auto it = m_marks.find(w); it != m_marks.end()) {
            dropMarkItems(it->second);
            m_marks.erase(it);
        }
    }

    void clearAllMarks()
    {
        for (auto &[w, m] : m_marks) {
            dropMarkItems(m);
        }
        m_marks.clear();
        m_markItems.clear();
    }

    void refreshAllMarks()
    {
        if (!m_sharing || (m_markFrame == MarkFrame::None && !m_markBadge)) {
            clearAllMarks();
            return;
        }
        for (Window *w : workspace()->windows()) {
            if (!m_watched.contains(w)) {
                watch(w);
            } else {
                updateMark(w);
            }
        }
    }

    /// draws one corner bracket / dashed-border corner (quadrant 0=TL, 1=TR, 2=BL, 3=BR)
    static QImage renderCorner(int quadrant, qreal box, qreal t, bool cut, qreal r, qreal scale, const QColor &color)
    {
        const int pw = std::max(1, int(std::ceil(box * scale)));
        QImage img(pw, pw, QImage::Format_RGBA8888_Premultiplied);
        img.fill(Qt::transparent);

        QPainter p(&img);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.scale(scale, scale);
        if (quadrant == 1 || quadrant == 3) {
            p.translate(box, 0);
            p.scale(-1, 1);
        }
        if (quadrant == 2 || quadrant == 3) {
            p.translate(0, box);
            p.scale(1, -1);
        }

        const qreal half = t / 2.0;
        const qreal rad = std::clamp<qreal>(r, 0.0, std::max<qreal>(0.0, box - t - 1.0));
        QPainterPath path;
        if (cut && rad > 0.5) {
            // 45° chamfer moved outward by t/2 so its inner edge sits flush with the window's cut corner
            const qreal c = std::clamp<qreal>(t * (1.5 - M_SQRT1_2) + rad, half, box);
            path.moveTo(half, box);
            path.lineTo(half, c);
            path.lineTo(c, half);
            path.lineTo(box, half);
        } else if (!cut && rad > 0.5) {
            const qreal arcR = rad + half;
            path.moveTo(half, box);
            path.lineTo(half, t + rad);
            path.arcTo(QRectF(half, half, 2.0 * arcR, 2.0 * arcR), 180.0, -90.0);
            path.lineTo(box, half);
        } else {
            path.moveTo(half, box);
            path.lineTo(half, half);
            path.lineTo(box, half);
        }

        QPen pen(color, t, Qt::SolidLine, Qt::FlatCap, cut || rad <= 0.5 ? Qt::MiterJoin : Qt::RoundJoin);
        pen.setMiterLimit(4.0);
        p.setPen(pen);
        p.setBrush(Qt::NoBrush);
        p.drawPath(path);
        return img;
    }

    /// draws one straight dashed edge strip (horizontal when `horiz` is true, vertical otherwise)
    static QImage renderDashedEdge(bool horiz, qreal len, qreal t, qreal scale, const QColor &color)
    {
        const qreal w = horiz ? len : t;
        const qreal h = horiz ? t : len;
        const int pw = std::max(1, int(std::ceil(w * scale)));
        const int ph = std::max(1, int(std::ceil(h * scale)));
        QImage img(pw, ph, QImage::Format_RGBA8888_Premultiplied);
        img.fill(Qt::transparent);

        const qreal dash = std::max<qreal>(8.0, t * 4.0);
        const qreal gap = std::max<qreal>(5.0, t * 2.5);
        const qreal avail = len - 2.0 * gap;
        if (avail < 2.0) {
            return img;
        }
        const int count = std::max(1, int(std::floor((avail + gap) / (dash + gap))));
        const qreal step = (count > 1) ? (avail - count * dash) / (count - 1) : 0.0;
        const qreal actualDash = (count == 1) ? std::min(dash, avail) : dash;
        const qreal total = count * actualDash + (count - 1) * step;
        const qreal start = (len - total) / 2.0;

        QPainter p(&img);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.scale(scale, scale);
        p.setPen(Qt::NoPen);
        p.setBrush(color);
        for (int i = 0; i < count; ++i) {
            const qreal pos = start + i * (actualDash + step);
            if (horiz) {
                p.drawRect(QRectF(pos, 0, actualDash, t));
            } else {
                p.drawRect(QRectF(0, pos, t, actualDash));
            }
        }
        return img;
    }

    static double relativeLuminance(const QColor &c)
    {
        auto lin = [](double v) {
            return v <= 0.04045 ? v / 12.92 : std::pow((v + 0.055) / 1.055, 2.4);
        };
        return 0.2126 * lin(c.redF()) + 0.7152 * lin(c.greenF()) + 0.0722 * lin(c.blueF());
    }

    static QImage renderBadge(bool cut, qreal scale, const QColor &color)
    {
        constexpr qreal bw = 30.0, bh = 18.0;
        const int pw = std::max(1, int(std::ceil(bw * scale)));
        const int ph = std::max(1, int(std::ceil(bh * scale)));
        QImage img(pw, ph, QImage::Format_RGBA8888_Premultiplied);
        img.fill(Qt::transparent);

        QPainter p(&img);
        p.setRenderHint(QPainter::Antialiasing, true);
        p.scale(scale, scale);

        const qreal r = 4.5;
        const QRectF box(0.5, 0.5, bw - 1.0, bh - 1.0);
        QPainterPath pill;
        if (cut) {
            pill.moveTo(box.left() + r, box.top());
            pill.lineTo(box.right() - r, box.top());
            pill.lineTo(box.right(), box.top() + r);
            pill.lineTo(box.right(), box.bottom() - r);
            pill.lineTo(box.right() - r, box.bottom());
            pill.lineTo(box.left() + r, box.bottom());
            pill.lineTo(box.left(), box.bottom() - r);
            pill.lineTo(box.left(), box.top() + r);
            pill.closeSubpath();
        } else {
            pill.addRoundedRect(box, r, r);
        }

        const bool bright = relativeLuminance(color) > 0.35;
        QColor fill = color;
        fill.setAlphaF(0.95);
        const QColor ink = bright ? QColor(17, 17, 17) : QColor(242, 242, 242);
        const QColor rim = bright ? QColor(0, 0, 0, 90) : QColor(255, 255, 255, 65);

        p.setPen(QPen(rim, 1.0));
        p.setBrush(fill);
        p.drawPath(pill);

        // crossed eye glyph (16-unit grid, matching kwin/frame/kvarts-frame.cpp and glyphs.js)
        constexpr qreal icon = 13.0;
        p.save();
        p.translate((bw - icon) / 2.0, (bh - icon) / 2.0);
        p.scale(icon / 16.0, icon / 16.0);
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(ink, 1.6, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        QPainterPath eye(QPointF(2.0, 8.0));
        eye.quadTo(QPointF(8.0, 1.4), QPointF(14.0, 8.0));
        eye.quadTo(QPointF(8.0, 14.6), QPointF(2.0, 8.0));
        p.drawPath(eye);
        p.drawEllipse(QPointF(8.0, 8.0), 1.7, 1.7);
        p.drawLine(QPointF(3.2, 12.8), QPointF(12.8, 3.2));
        p.restore();
        return img;
    }

    void updateMark(Window *w)
    {
        if (!wantsMark(w)) {
            clearMark(w);
            return;
        }
        WindowItem *wi = w->windowItem();
        WindowMark &m = m_marks[w];
        const QSizeF sz = w->frameGeometry().size();
        const qreal W = sz.width(), H = sz.height();
        const qreal t = m_markWidth;
        const qreal scale = std::max<qreal>(1.0, w->targetScale());
        const bool inset = isInset(w);
        const CornerShape shape = cornerShapeOf(w, inset);
        if (!inset) {
            m_lastCut = shape.cut;
        }

        // ---- frame ----
        if (m_markFrame != MarkFrame::Outline) {
            dropItem(m.outline);
        }
        if (m_markFrame != MarkFrame::Corners && m_markFrame != MarkFrame::Dashed) {
            for (auto &c : m.corners) {
                dropItem(c);
            }
            m.cornerKey = {};
        }
        if (m_markFrame != MarkFrame::Dashed) {
            for (auto &e : m.edges) {
                dropItem(e);
            }
            m.hEdgeKey = {};
            m.vEdgeKey = {};
        }

        if (m_markFrame == MarkFrame::Outline) {
            const RectF inner = inset
                ? RectF(QPointF(t, t), QSizeF(std::max<qreal>(0.0, W - 2.0 * t), std::max<qreal>(0.0, H - 2.0 * t)))
                : RectF(QPointF(0, 0), sz);
            const BorderOutline outline(t, m_markColor, shape.raw);
            if (!m.outline) {
                m.outline = std::make_unique<OutlinedBorderItem>(inner, outline, wi);
                m.outline->setZ(Z_FRAME);
                m_markItems.insert(m.outline.get());
            } else {
                m.outline->setInnerRect(inner);
                m.outline->setOutline(outline);
            }
        } else if (m_markFrame == MarkFrame::Corners || m_markFrame == MarkFrame::Dashed) {
            const qreal rClamped = std::min<qreal>(shape.radius, std::min(W, H) / 3.0);
            const qreal wantArm = (m_markFrame == MarkFrame::Corners)
                ? std::clamp<qreal>(t * 4.0, 18.0, 28.0)
                : std::max<qreal>(4.0, t * 2.0);
            const qreal extent = std::min<qreal>(rClamped + wantArm, std::min(W, H) * (m_markFrame == MarkFrame::Corners ? 0.35 : 0.45));
            const qreal box = std::max<qreal>(t + 2.0, inset ? extent : extent + t);

            const CornerKey key{
                .frame = m_markFrame,
                .cut = shape.cut,
                .inset = inset,
                .radiusEighths = int(std::lround(rClamped * 8.0)),
                .boxEighths = int(std::lround(box * 8.0)),
                .widthEighths = int(std::lround(t * 8.0)),
                .scaleHundredths = int(std::lround(scale * 100.0)),
                .color = m_markColor.rgba(),
            };
            const bool redrawCorners = !(m.cornerKey == key) || !m.corners[0];
            if (redrawCorners) {
                m.cornerKey = key;
            }
            const qreal x0 = inset ? 0.0 : -t;
            const qreal y0 = inset ? 0.0 : -t;
            const qreal x1 = (inset ? W : W + t) - box;
            const qreal y1 = (inset ? H : H + t) - box;
            const std::array<QPointF, 4> pos = {QPointF(x0, y0), QPointF(x1, y0), QPointF(x0, y1), QPointF(x1, y1)};
            for (int i = 0; i < 4; ++i) {
                if (!m.corners[i]) {
                    m.corners[i] = std::make_unique<ImageItem>(wi);
                    m.corners[i]->setZ(Z_FRAME);
                    m_markItems.insert(m.corners[i].get());
                }
                if (redrawCorners) {
                    m.corners[i]->setImage(renderCorner(i, box, t, shape.cut, rClamped, scale, m_markColor));
                }
                m.corners[i]->setGeometry(RectF(pos[i], QSizeF(box, box)));
            }

            if (m_markFrame == MarkFrame::Dashed) {
                const qreal hLen = (inset ? W : W + 2.0 * t) - 2.0 * box;
                const qreal vLen = (inset ? H : H + 2.0 * t) - 2.0 * box;
                if (hLen >= 4.0) {
                    const EdgeKey hk{int(std::lround(hLen)), int(std::lround(t * 8.0)), int(std::lround(scale * 100.0)), m_markColor.rgba()};
                    const bool redrawH = !(m.hEdgeKey == hk) || !m.edges[0] || !m.edges[1];
                    QImage imgH;
                    if (redrawH) {
                        m.hEdgeKey = hk;
                        imgH = renderDashedEdge(true, hLen, t, scale, m_markColor);
                    }
                    const std::array<QPointF, 2> hPos = {QPointF(x0 + box, y0), QPointF(x0 + box, inset ? H - t : H)};
                    for (int i = 0; i < 2; ++i) {
                        if (!m.edges[i]) {
                            m.edges[i] = std::make_unique<ImageItem>(wi);
                            m.edges[i]->setZ(Z_FRAME);
                            m_markItems.insert(m.edges[i].get());
                        }
                        if (redrawH) {
                            m.edges[i]->setImage(imgH);
                        }
                        m.edges[i]->setGeometry(RectF(hPos[i], QSizeF(hLen, t)));
                    }
                } else {
                    dropItem(m.edges[0]);
                    dropItem(m.edges[1]);
                    m.hEdgeKey = {};
                }

                if (vLen >= 4.0) {
                    const EdgeKey vk{int(std::lround(vLen)), int(std::lround(t * 8.0)), int(std::lround(scale * 100.0)), m_markColor.rgba()};
                    const bool redrawV = !(m.vEdgeKey == vk) || !m.edges[2] || !m.edges[3];
                    QImage imgV;
                    if (redrawV) {
                        m.vEdgeKey = vk;
                        imgV = renderDashedEdge(false, vLen, t, scale, m_markColor);
                    }
                    const std::array<QPointF, 2> vPos = {QPointF(x0, y0 + box), QPointF(inset ? W - t : W, y0 + box)};
                    for (int i = 0; i < 2; ++i) {
                        if (!m.edges[2 + i]) {
                            m.edges[2 + i] = std::make_unique<ImageItem>(wi);
                            m.edges[2 + i]->setZ(Z_FRAME);
                            m_markItems.insert(m.edges[2 + i].get());
                        }
                        if (redrawV) {
                            m.edges[2 + i]->setImage(imgV);
                        }
                        m.edges[2 + i]->setGeometry(RectF(vPos[i], QSizeF(t, vLen)));
                    }
                } else {
                    dropItem(m.edges[2]);
                    dropItem(m.edges[3]);
                    m.vEdgeKey = {};
                }
            }
        }

        // ---- top badge ----
        if (!m_markBadge) {
            dropItem(m.badge);
            m.badgeKey = {};
        } else {
            constexpr qreal bw = 30.0, bh = 18.0;
            const bool badgeCut = inset ? m_lastCut : (shape.cut || shape.radius <= 0.5);
            const BadgeKey bk{badgeCut, int(std::lround(scale * 100.0)), m_markColor.rgba()};
            const bool redrawBadge = !(m.badgeKey == bk) || !m.badge;
            if (!m.badge) {
                m.badge = std::make_unique<ImageItem>(wi);
                m.badge->setZ(Z_BADGE);
                m_markItems.insert(m.badge.get());
            }
            if (redrawBadge) {
                m.badgeKey = bk;
                m.badge->setImage(renderBadge(badgeCut, scale, m_markColor));
            }
            const qreal bx = std::round((W - bw) / 2.0);
            const qreal by = inset
                ? ((m_markFrame != MarkFrame::None ? t : 0.0) + 2.0)
                : -std::round((bh + (m_markFrame != MarkFrame::None ? t : 0.0)) / 2.0);
            m.badge->setGeometry(RectF(QPointF(bx, by), QSizeF(bw, bh)));
        }
    }

    // ---- black / blurred veil for capture views ---------------------------------------------------------------------

    /// finds the hidden windows of this picture and asks for a repaint where they were and where they are now
    void collect(SceneView *view, Region &paint)
    {
        m_view = view;
        const RectF area = view->viewport();
        size_t n = 0;
        for (Item *item : effects->scene()->containerItem()->sortedChildItems()) {
            auto *wi = static_cast<WindowItem *>(item);
            Window *w = wi->window();
            m_order[w] = ++n;
            if (!w->excludeFromCapture() || !wi->isVisible() || w->isDeleted() || w->isMinimized()) {
                continue;
            }
            EffectWindow *ew = wi->effectWindow();
            if (ew && ew->data(motion::LampRole).toBool()) {
                continue; // magic lamp is pouring the window into/out of its taskbar icon
            }
            motion::Bend bend;
            if (ew) {
                if (const QByteArray raw = ew->data(motion::JellyRole).toByteArray(); !raw.isEmpty()) {
                    bend = motion::Bend::unpack(raw.constData(), size_t(raw.size()));
                }
            }
            const RectF rect = w->frameGeometry();
            RectF bounds = rect;
            if (bend) {
                const motion::Bend::Extent e = bend.extent(rect.x(), rect.y(), rect.width(), rect.height());
                bounds = RectF(QPointF(e.minX - 2, e.minY - 2), QPointF(e.maxX + 2, e.maxY + 2));
            }
            if (!bounds.intersects(area)) {
                continue;
            }
            Look l = lookOf(w);
            quint64 serial = 0;
            if (l == Blur) {
                if (const Blurred *b = blurred(w, view)) {
                    serial = b->serial;
                } else {
                    l = Black;
                }
            }
            if (l != Absent) {
                m_veils.push_back({w, l, n, rect, bounds, serial, std::move(bend)});
            }
        }
        auto seen = m_last.find(view);
        if (seen == m_last.end()) {
            seen = m_last.emplace(view, std::vector<Veil>()).first;
            connect(view, &QObject::destroyed, this, [this, view] { m_last.erase(view); });
        }
        if (seen->second != m_veils) {
            for (const auto *list : {&seen->second, &m_veils}) {
                for (const Veil &v : *list) {
                    paint |= v.bounds.roundedOut();
                }
            }
            seen->second = m_veils;
        }
    }

    /// the few average colours of a window; nullptr = could not be made
    const Blurred *blurred(Window *w, SceneView *view)
    {
        // closing: its entry was dropped with it and would never be dropped again
        if (w->isDeleted()) {
            return nullptr;
        }
        ItemRenderer *renderer = effects->scene()->renderer(view->renderDevice());
        if (!renderer || !renderer->context() || renderer->context() != effects->openglContext()) {
            return nullptr;
        }
        const RectF from = w->frameGeometry();
        Blurred &b = m_blurred[w];
        const auto now = Clock::now();
        const bool resized = b.size != from.size();
        if (b.texture && !b.changed && !resized) {
            return &b;
        }
        if (b.texture && now - b.at < EVERY) {
            if (!m_refresh.isActive()) {
                m_refresh.start(std::chrono::ceil<std::chrono::milliseconds>(EVERY - (now - b.at)));
            }
            return &b;
        }
        // half size is enough for averages
        const QSize half(std::max(1, int(from.width() / 2)), std::max(1, int(from.height() / 2)));
        const QSize few(std::max(1, int(std::round(from.width() / CELL))), std::max(1, int(std::round(from.height() / CELL))));
        const int levels = int(std::floor(std::log2(std::max(half.width(), half.height())))) + 1;
        auto big = GLTexture::allocate(GL_RGBA8, half, levels);
        auto small = GLTexture::allocate(GL_RGBA8, few);
        if (!big || !small) {
            return nullptr;
        }
        {
            GLFramebuffer fbo(big.get());
            if (!fbo.valid()) {
                return nullptr;
            }
            RenderTarget target(&fbo);
            RenderViewport viewport(from, 0.5, target, QPoint());
            if (!renderer->beginFrame(target, viewport)) {
                return nullptr;
            }
            glClearColor(0, 0, 0, 1);
            glClear(GL_COLOR_BUFFER_BIT);
            const bool ok = renderer->renderItem(target, viewport, w->windowItem(), Scene::PAINT_WINDOW_TRANSFORMED, Region::infinite(), WindowPaintData{},
                [this](Item *i) { return m_markItems.contains(i); }, {});
            renderer->endFrame();
            if (!ok) {
                return nullptr;
            }
        }
        big->bind();
        big->generateMipmaps();
        big->unbind();
        big->setFilter(GL_LINEAR_MIPMAP_LINEAR);
        big->setWrapMode(GL_CLAMP_TO_EDGE);
        {
            GLFramebuffer fbo(small.get());
            if (!fbo.valid()) {
                return nullptr;
            }
            GLFramebuffer::pushFramebuffer(&fbo);
            QMatrix4x4 m;
            m.scale(1, -1);
            m.ortho(QRect(QPoint(), few));
            ShaderBinder binder(ShaderTrait::MapTexture);
            binder.shader()->setUniform(GLShader::Mat4Uniform::ModelViewProjectionMatrix, m);
            glDisable(GL_BLEND);
            big->render(few);
            GLFramebuffer::popFramebuffer();
        }
        small->setFilter(GL_LINEAR);
        small->setWrapMode(GL_CLAMP_TO_EDGE);
        b.texture = std::move(small);
        b.at = now;
        b.size = from.size();
        b.changed = false;
        b.serial = ++m_serial;
        return &b;
    }

    void repaintBlurred()
    {
        const auto views = effects->scene()->views();
        for (RenderView *view : views) {
            if (auto it = m_last.find(view); it != m_last.end()) {
                for (const Veil &v : it->second) {
                    if (v.look == Blur) {
                        view->addDeviceRepaint(view->mapToDeviceCoordinatesAligned(v.bounds));
                    }
                }
            }
        }
    }

    void paintBelow(const RenderTarget &target, const RenderViewport &viewport, size_t order)
    {
        for (; m_next < m_veils.size() && m_veils[m_next].order < order; ++m_next) {
            paintVeil(target, viewport, m_veils[m_next]);
        }
    }

    static BorderRadius cornerRadiusOf(const Window *w)
    {
        if (isInset(w)) {
            return BorderRadius(0);
        }
        if (WindowItem *wi = w->windowItem()) {
            if (Item *wc = wi->windowContainer()) {
                if (const BorderRadius r = wc->borderRadius(); !r.isNull()) {
                    return r;
                }
            }
        }
        return w->borderRadius();
    }

    GLShader *bentShader()
    {
        if (m_bentShader || m_bentShaderFailed) {
            return m_bentShader.get();
        }
        if (EglContext::currentContext() != effects->openglContext()) {
            return nullptr;
        }
        static const QByteArray vertex = QByteArrayLiteral(R"(#version 140
uniform mat4 modelViewProjectionMatrix;
uniform mat4 texMatrix;
in vec2 position;
in vec2 texcoord;
out vec2 uv;
out vec2 texUv;
void main()
{
    gl_Position = modelViewProjectionMatrix * vec4(position, 0.0, 1.0);
    uv = texcoord;
    texUv = (texMatrix * vec4(texcoord, 0.0, 1.0)).xy;
}
)");
        static const QByteArray fragment = QByteArrayLiteral(R"(#version 140
#include "colormanagement.glsl"
uniform sampler2D sampler;
uniform vec2 boxSize;
uniform vec4 cornerRadius;
in vec2 uv;
in vec2 texUv;
out vec4 fragColor;

bool kvartsIsCut(vec4 r)
{
    return abs(r.x - r.w) < 0.01 && abs(r.y - r.z) < 0.01 && r.y - r.x > 1.5;
}

float kvartsCutBox(vec2 p, vec2 halfSize, vec4 r)
{
    float size = r.x - 1.0 + clamp(r.y - r.x - 4.0, 0.0, 7.0) / 8.0;
    vec2 q = abs(p) - halfSize;
    return max(max(q.x, q.y), (q.x + q.y + size) * 0.70710678);
}

float kvartsRoundedBox(vec2 p, vec2 halfSize, vec4 r)
{
    vec2 side = p.x >= 0.0 ? vec2(r.y, r.w) : vec2(r.x, r.z);
    float rad = p.y >= 0.0 ? side.y : side.x;
    rad = min(rad, min(halfSize.x, halfSize.y));
    vec2 q = abs(p) - halfSize + vec2(rad);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2(0.0))) - rad;
}

void main()
{
    vec4 c = texture(sampler, texUv);
    c = nitsToDestinationEncoding(sourceEncodingToNitsInDestinationColorspace(c));
    vec2 halfSize = boxSize * 0.5;
    vec2 p = uv * boxSize - halfSize;
    float d = kvartsIsCut(cornerRadius) ? kvartsCutBox(p, halfSize, cornerRadius)
                                        : kvartsRoundedBox(p, halfSize, cornerRadius);
    float aa = max(length(vec2(dFdx(d), dFdy(d))), 0.001);
    float alpha = clamp(0.5 - d / aa, 0.0, 1.0);
    fragColor = c * alpha;
}
)");
        m_bentShader = ShaderManager::instance()->generateCustomShader(
            ShaderTrait::MapTexture | ShaderTrait::TransformColorspace, vertex, fragment);
        if (!m_bentShader
            || m_bentShader->uniformLocation("texMatrix") < 0
            || m_bentShader->uniformLocation("boxSize") < 0
            || m_bentShader->uniformLocation("cornerRadius") < 0) {
            qWarning("kvarts veil: the bent veil shader did not compile, falling back to flat veil");
            m_bentShader.reset();
            m_bentShaderFailed = true;
        }
        return m_bentShader.get();
    }

    bool paintBentVeil(const RenderTarget &target, const RenderViewport &viewport, const Veil &v, GLTexture *texture, const Rect &rect, const BorderRadius &radius)
    {
        GLShader *shader = bentShader();
        if (!shader) {
            return false;
        }
        const Region clip = viewport.transform().map(
            m_region & viewport.mapToDeviceCoordinatesAligned(v.bounds) & target.transformedRect(),
            target.transformedSize());
        if (clip.isEmpty()) {
            return true;
        }
        const int n = v.bend.n;
        const size_t vertexCount = size_t(n - 1) * (n - 1) * 6;
        GLVertexBuffer *vbo = GLVertexBuffer::streamingBuffer();
        vbo->reset();
        vbo->setAttribLayout(std::span(GLVertexBuffer::GLVertex2DLayout), sizeof(GLVertex2D));
        auto map = vbo->map<GLVertex2D>(vertexCount);
        if (!map) {
            return false;
        }
        const double scale = viewport.scale();
        const double rw = rect.width(), rh = rect.height();
        const auto vertex = [&](int i, int j) -> GLVertex2D {
            const double u = double(i) / (n - 1);
            const double vv = double(j) / (n - 1);
            const size_t k = (size_t(j) * n + i) * 2;
            return {
                QVector2D(float(u * rw + v.bend.d[k] * scale), float(vv * rh + v.bend.d[k + 1] * scale)),
                QVector2D(float(u), float(vv)),
            };
        };
        GLVertex2D *out = map->data();
        for (int j = 0; j < n - 1; ++j) {
            for (int i = 0; i < n - 1; ++i) {
                const GLVertex2D p00 = vertex(i, j);
                const GLVertex2D p10 = vertex(i + 1, j);
                const GLVertex2D p11 = vertex(i + 1, j + 1);
                const GLVertex2D p01 = vertex(i, j + 1);
                *out++ = p00;
                *out++ = p10;
                *out++ = p11;
                *out++ = p00;
                *out++ = p11;
                *out++ = p01;
            }
        }
        vbo->unmap();

        QMatrix4x4 mvp = viewport.projectionMatrix();
        mvp.translate(rect.x(), rect.y());
        const BorderRadius scaledRadius = radius.scaled(scale);
        const QVector4D cornerVec(
            float(scaledRadius.topLeft()), float(scaledRadius.topRight()),
            float(scaledRadius.bottomLeft()), float(scaledRadius.bottomRight()));

        ShaderBinder binder(shader);
        shader->setUniform(GLShader::Mat4Uniform::ModelViewProjectionMatrix, mvp);
        shader->setUniform("texMatrix", texture->matrix(NormalizedCoordinates));
        shader->setUniform("sampler", 0);
        shader->setUniform("boxSize", QVector2D(float(rw), float(rh)));
        shader->setUniform("cornerRadius", cornerVec);
        shader->setColorspaceUniforms(ColorDescription::sRGB, target.colorDescription(), RenderingIntent::Perceptual);

        glEnable(GL_BLEND);
        glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        glEnable(GL_SCISSOR_TEST);
        glActiveTexture(GL_TEXTURE0);
        vbo->bindArrays();
        texture->bind();
        vbo->draw(clip, GL_TRIANGLES, 0, int(vertexCount), true);
        texture->unbind();
        vbo->unbindArrays();
        glDisable(GL_SCISSOR_TEST);
        glDisable(GL_BLEND);
        return true;
    }

    void paintVeil(const RenderTarget &target, const RenderViewport &viewport, const Veil &v)
    {
        if (!target.framebuffer()) {
            return;
        }
        GLTexture *texture = nullptr;
        if (v.look == Blur) {
            if (auto it = m_blurred.find(v.window); it != m_blurred.end()) {
                texture = it->second.texture.get();
            }
        }
        if (!texture) {
            if (!m_black) {
                QImage dot(1, 1, QImage::Format_RGBA8888_Premultiplied);
                dot.fill(Qt::black);
                m_black = GLTexture::upload(dot);
            }
            texture = m_black.get();
        }
        const Rect rect = v.rect.scaled(viewport.scale()).rounded();
        if (!texture || rect.isEmpty()) {
            return;
        }
        const BorderRadius radius = cornerRadiusOf(v.window);
        if (v.bend && paintBentVeil(target, viewport, v, texture, rect, radius)) {
            return;
        }
        const Region clip = viewport.transform().map(m_region & viewport.mapToDeviceCoordinatesAligned(v.rect) & target.transformedRect(), target.transformedSize());
        if (clip.isEmpty()) {
            return;
        }
        QMatrix4x4 mvp = viewport.projectionMatrix();
        mvp.translate(rect.x(), rect.y());
        ShaderBinder binder(ShaderTrait::MapTexture | ShaderTrait::RoundedCorners | ShaderTrait::TransformColorspace);
        GLShader *shader = binder.shader();
        const float w = rect.width() / 2.f, h = rect.height() / 2.f;
        shader->setUniform(GLShader::Mat4Uniform::ModelViewProjectionMatrix, mvp);
        shader->setUniform(GLShader::Vec4Uniform::Box, QVector4D(w, h, w, h));
        shader->setUniform(GLShader::Vec4Uniform::CornerRadius, radius.scaled(viewport.scale()).toVector());
        shader->setColorspaceUniforms(ColorDescription::sRGB, target.colorDescription(), RenderingIntent::Perceptual);
        glEnable(GL_BLEND);
        glBlendFunc(GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
        glEnable(GL_SCISSOR_TEST);
        texture->bind();
        texture->render(clip, rect.size(), true);
        texture->unbind();
        glDisable(GL_SCISSOR_TEST);
        glDisable(GL_BLEND);
    }

    Look m_look = Absent;
    QHash<QString, Look> m_apps;
    QHash<QUuid, Look> m_windows;

    // local-only indicator config and state
    bool m_sharing = false;
    QSet<QUuid> m_sharedWindows;
    MarkFrame m_markFrame = MarkFrame::Corners;
    bool m_markBadge = false;
    qreal m_markWidth = 2;
    QColor m_markColor{QStringLiteral("#af52de")};
    bool m_lastCut = true;
    std::unordered_set<const Window *> m_watched;
    std::unordered_map<Window *, WindowMark> m_marks;
    std::unordered_set<const Item *> m_markItems;

    // the picture being painted
    SceneView *m_view = nullptr;
    std::vector<Veil> m_veils; // bottom to top
    std::unordered_map<const Window *, size_t> m_order;
    std::unordered_set<const Window *> m_hidden;
    size_t m_next = 0;
    Region m_region;

    std::unordered_map<const RenderView *, std::vector<Veil>> m_last;
    std::unordered_map<const Window *, Blurred> m_blurred;
    std::unique_ptr<GLTexture> m_black;
    std::unique_ptr<GLShader> m_bentShader;
    bool m_bentShaderFailed = false;
    quint64 m_serial = 0;
    QTimer m_refresh;
};

KWIN_EFFECT_FACTORY(KvartsVeil, "metadata.json")
} // namespace KWin

#include "kvarts-veil.moc"
