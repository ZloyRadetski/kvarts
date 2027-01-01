// Kvarts window frames for KWin (plugin org.kvarts.decoration).
//
// Paints a frame package that kvarts-deco rendered to pictures: the frame as one picture per state,
// drawn as nine slices (corners fixed, edges stretched), and every button in every state. Painting is
// synchronous, so a frame never stretches while a window is resized.
//
// Why our own plugin and not Aurorae: Aurorae adds the invisible resize area around a window only when
// the side borders are switched off, and a window without any frame (KWin rule) has none at all. Here
// every window gets `grab` px to grab around its visible border, and the "no frame" style is a frame of
// zero size with the same resize area.
//
// Theme folder: <data>/aurorae/themes/<theme>/kvarts.json (+ PNGs), <theme> from kwinrc
// [org.kde.kdecoration2] theme. kvarts-wmdeco writes it.
#include <KDecoration3/DecoratedWindow>
#include <KDecoration3/Decoration>
#include <KDecoration3/DecorationButton>
#include <KDecoration3/DecorationButtonGroup>
#include <KDecoration3/DecorationSettings>
#include <KPluginFactory>

#include <QDateTime>
#include <QFile>
#include <QFileInfo>
#include <QHash>
#include <QImage>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPainter>
#include <QPainterPath>
#include <QSettings>
#include <QStandardPaths>
#include <QTimer>

#include <memory>

namespace Kvarts
{

// one theme folder, shared by every window that uses it
struct Theme {
    bool valid = false;
    bool bare = false; // "no frame": nothing painted, only the resize area
    qreal scale = 2;
    qreal titleH = 30, border = 1, radius = 0, corner = 1, bottom = 1;
    bool cut = false; // the corners: 45 degrees or round
    qreal btnSize = 18, btnGap = 4, edge = 6, grab = 8;
    Qt::Alignment align = Qt::AlignLeft;
    bool showTitle = true;
    QColor ink, faint;
    QStringList left, center, right;
    QImage frame[2], frameMax[2]; // [inactive, active]
    QHash<QString, QImage> buttons; // "<file>-<state>"
    QString dir;

    static std::shared_ptr<Theme> open(const QString &name)
    {
        // weak_ptr cache + single active pin: alternating kvarts-deco-a / kvarts-deco-b themes
        // no longer leak decoded QImages forever when the user switches themes
        static QHash<QString, std::pair<QDateTime, std::weak_ptr<Theme>>> cache;
        static std::shared_ptr<Theme> current;
        const QString json = QStandardPaths::locate(QStandardPaths::GenericDataLocation, QStringLiteral("aurorae/themes/%1/kvarts.json").arg(name));
        const QDateTime stamp = QFileInfo(json).lastModified();
        auto it = cache.find(json);
        if (it != cache.end() && it->first == stamp) {
            if (auto locked = it->second.lock()) {
                current = locked;
                return locked;
            }
        }
        auto t = std::make_shared<Theme>();
        t->load(json);
        cache.insert(json, {stamp, t});
        current = t;
        return t;
    }

    void load(const QString &json)
    {
        QFile f(json);
        if (json.isEmpty() || !f.open(QIODevice::ReadOnly)) {
            return;
        }
        const QJsonObject o = QJsonDocument::fromJson(f.readAll()).object();
        dir = QFileInfo(json).absolutePath();
        auto num = [&](const char *k, qreal d) {
            return o.value(QLatin1String(k)).toDouble(d);
        };
        auto list = [&](const char *k) {
            QStringList l;
            for (const auto &v : o.value(QLatin1String(k)).toArray()) {
                l << v.toString();
            }
            return l;
        };
        grab = num("grab", 8);
        radius = num("radius", 0);
        cut = radius > 0 && o.value(QLatin1String("cut")).toBool();
        bare = o.value(QLatin1String("bare")).toBool();
        if (bare) {
            valid = true;
            return;
        }
        scale = num("scale", 2);
        titleH = num("title_h", 30);
        border = num("border", 1);
        corner = num("corner", 1);
        bottom = num("bottom", 1);
        btnSize = num("btn_size", 18);
        btnGap = num("btn_gap", 4);
        edge = num("edge", 6);
        const QString a = o.value(QLatin1String("align")).toString();
        align = a == QLatin1String("center") ? Qt::AlignHCenter : a == QLatin1String("right") ? Qt::AlignRight : Qt::AlignLeft;
        showTitle = o.value(QLatin1String("show_title")).toBool(true);
        ink = QColor(o.value(QLatin1String("ink")).toString());
        faint = QColor(o.value(QLatin1String("faint")).toString());
        left = list("left");
        center = list("center");
        right = list("right");
        auto img = [&](const QString &n) {
            QImage i(dir + QLatin1Char('/') + n + QLatin1String(".png"));
            return i.convertToFormat(QImage::Format_ARGB32_Premultiplied);
        };
        frame[1] = img(QStringLiteral("frame-active"));
        frame[0] = img(QStringLiteral("frame-inactive"));
        frameMax[1] = img(QStringLiteral("frame-max-active"));
        frameMax[0] = img(QStringLiteral("frame-max-inactive"));
        for (const auto &n : QStringList{left + center + right}) {
            for (const QString file : {n == QLatin1String("pin") ? QStringLiteral("alldesktops")
                                       : n == QLatin1String("above") ? QStringLiteral("keepabove")
                                       : n == QLatin1String("below") ? QStringLiteral("keepbelow")
                                                                     : n,
                                       QStringLiteral("restore")}) {
                for (const char *s : {"active", "hover", "pressed", "deactivated", "inactive", "hover-inactive", "pressed-inactive", "deactivated-inactive"}) {
                    const QString key = file + QLatin1Char('-') + QLatin1String(s);
                    if (!buttons.contains(key)) {
                        QImage i = img(QStringLiteral("buttons/") + key);
                        if (!i.isNull()) {
                            buttons.insert(key, i);
                        }
                    }
                }
            }
        }
        valid = !frame[1].isNull();
    }
};

// draws `img` into `target` as nine slices: `src` margins (logical px of the picture) stay unscaled
static void paintNine(QPainter *p, const QImage &img, qreal s, const QMarginsF &src, const QRectF &target, const QMarginsF &dst)
{
    if (img.isNull()) {
        return;
    }
    const qreal W = img.width(), H = img.height();
    const qreal sx[4] = {0, src.left() * s, W - src.right() * s, W};
    const qreal sy[4] = {0, src.top() * s, H - src.bottom() * s, H};
    const qreal dx[4] = {target.left(), target.left() + dst.left(), target.right() - dst.right(), target.right()};
    const qreal dy[4] = {target.top(), target.top() + dst.top(), target.bottom() - dst.bottom(), target.bottom()};
    for (int r = 0; r < 3; ++r) {
        for (int c = 0; c < 3; ++c) {
            const QRectF d(QPointF(dx[c], dy[r]), QPointF(dx[c + 1], dy[r + 1]));
            const QRectF so(QPointF(sx[c], sy[r]), QPointF(sx[c + 1], sy[r + 1]));
            if (d.width() > 0 && d.height() > 0 && so.width() > 0 && so.height() > 0) {
                p->drawImage(d, img, so);
            }
        }
    }
}

class Decoration;

class Button : public KDecoration3::DecorationButton
{
    Q_OBJECT
public:
    Button(KDecoration3::DecorationButtonType type, const QString &file, Decoration *deco, const std::shared_ptr<Theme> &theme);
    void paint(QPainter *painter, const QRectF &repaintArea) override;

private:
    QString m_file;
    std::shared_ptr<Theme> m_theme;
};

class Decoration : public KDecoration3::Decoration
{
    Q_OBJECT
public:
    explicit Decoration(QObject *parent = nullptr, const QVariantList &args = QVariantList())
        : KDecoration3::Decoration(parent, args)
    {
        if (!args.isEmpty()) {
            m_themeName = args.first().toMap().value(QStringLiteral("theme")).toString();
        }
        if (m_themeName.isEmpty()) {
            QSettings rc(QStandardPaths::locate(QStandardPaths::GenericConfigLocation, QStringLiteral("kwinrc")), QSettings::IniFormat);
            m_themeName = rc.value(QStringLiteral("org.kde.kdecoration2/theme")).toString();
        }
    }

    bool init() override
    {
        m_theme = Theme::open(m_themeName);
        if (!m_theme->valid) {
            // a missing theme still gives a usable window: no frame, resize area only
            m_theme = std::make_shared<Theme>();
            m_theme->bare = true;
            m_theme->valid = true;
        }
        if (!m_theme->bare) {
            for (auto [group, names] : {std::pair{&m_left, m_theme->left}, std::pair{&m_center, m_theme->center}, std::pair{&m_right, m_theme->right}}) {
                *group = std::make_unique<KDecoration3::DecorationButtonGroup>(this);
                (*group)->setSpacing(m_theme->btnGap);
                if (group == &m_right) {
                    // no package lists it: it is there only while the window is hidden from screen shares, and shows it again
                    (*group)->addButton(new Button(KDecoration3::DecorationButtonType::ExcludeFromCapture, QStringLiteral("hidden"), this, m_theme));
                }
                for (const QString &n : names) {
                    if (auto b = makeButton(n)) {
                        (*group)->addButton(b);
                    }
                }
                connect(group->get(), &KDecoration3::DecorationButtonGroup::geometryChanged, &m_layoutTimer, qOverload<>(&QTimer::start));
            }
            m_layoutTimer.setSingleShot(true);
            connect(&m_layoutTimer, &QTimer::timeout, this, &Decoration::layout);
        }
        auto all = [this] {
            updateBorders();
            layout();
            update();
        };
        connect(window(), &KDecoration3::DecoratedWindow::activeChanged, this, [this] { update(); });
        connect(window(), &KDecoration3::DecoratedWindow::captionChanged, this, [this] { update(m_caption); });
        connect(window(), &KDecoration3::DecoratedWindow::sizeChanged, this, [this] { layout(); });
        connect(window(), &KDecoration3::DecoratedWindow::maximizedChanged, this, all);
        connect(window(), &KDecoration3::DecoratedWindow::maximizedHorizontallyChanged, this, all);
        connect(window(), &KDecoration3::DecoratedWindow::maximizedVerticallyChanged, this, all);
        connect(settings().get(), &KDecoration3::DecorationSettings::reconfigured, this, all);
        connect(this, &KDecoration3::Decoration::bordersChanged, this, [this] { layout(); });
        all();
        return true;
    }

    void paint(QPainter *p, const QRectF &repaintArea) override
    {
        if (m_theme->bare) {
            return;
        }
        const Theme &t = *m_theme;
        const int act = window()->isActive() ? 1 : 0;
        p->save();
        p->setRenderHint(QPainter::SmoothPixmapTransform);
        if (window()->isMaximized()) {
            // title row only, no corners
            paintNine(p, t.frameMax[act], t.scale, QMarginsF(t.corner, 0, t.corner, 0), QRectF(0, 0, size().width(), t.titleH), QMarginsF(0, 0, 0, 0));
        } else {
            const QMarginsF m(t.corner, t.titleH, t.corner, t.bottom);
            paintNine(p, t.frame[act], t.scale, m, rect(), m);
            if (t.cut) {
                const qreal c = t.radius + 2.0, w = size().width(), h = size().height();
                if (repaintArea.left() < c || repaintArea.right() > w - c || repaintArea.top() < c || repaintArea.bottom() > h - c) {
                    cutCorners(p, t.frame[act], t.border);
                }
            }
        }
        p->restore();

        if (t.showTitle && m_caption.isValid() && m_caption.intersects(repaintArea)) {
            p->save();
            p->setFont(settings()->font());
            p->setPen(act ? t.ink : t.faint);
            const QString text = p->fontMetrics().elidedText(window()->caption(), Qt::ElideMiddle, int(m_caption.width()));
            p->drawText(m_caption, t.align | Qt::AlignVCenter | Qt::TextSingleLine, text);
            p->restore();
        }
        for (auto *g : {m_left.get(), m_center.get(), m_right.get()}) {
            if (g && g->geometry().intersects(repaintArea)) {
                g->paint(p, repaintArea);
            }
        }
    }

private:
    /// takes the corners off the square frame at 45 degrees and draws its line along the slope, as thick as on the sides
    void cutCorners(QPainter *p, const QImage &frame, qreal border)
    {
        const qreal c = m_theme->radius, w = size().width(), h = size().height(), in = c + M_SQRT2 * std::min<qreal>(border, 1);
        // every style in the box draws a line of one pixel at the outermost edge, or none
        const QColor line = frame.pixelColor(0, frame.height() / 2);
        p->setRenderHint(QPainter::Antialiasing);
        p->setPen(Qt::NoPen);
        for (const auto &[x, y, sx, sy] : {std::tuple{0.0, 0.0, 1, 1}, {w, 0.0, -1, 1}, {0.0, h, 1, -1}, {w, h, -1, -1}}) {
            const auto at = [&](qreal dx, qreal dy) { return QPointF(x + sx * dx, y + sy * dy); };
            if (border > 0) {
                p->setCompositionMode(QPainter::CompositionMode_SourceOver);
                p->setBrush(line);
                p->drawPolygon(QPolygonF{at(0, 0), at(in, 0), at(0, in)});
            }
            p->setCompositionMode(QPainter::CompositionMode_DestinationOut);
            p->setBrush(Qt::black);
            p->drawPolygon(QPolygonF{at(0, 0), at(c, 0), at(0, c)});
        }
    }

    KDecoration3::DecorationButton *makeButton(const QString &n)
    {
        using T = KDecoration3::DecorationButtonType;
        static const QHash<QString, std::pair<T, QString>> types = {
            {QStringLiteral("menu"), {T::Menu, QStringLiteral("menu")}},
            {QStringLiteral("appmenu"), {T::ApplicationMenu, QStringLiteral("appmenu")}},
            {QStringLiteral("pin"), {T::OnAllDesktops, QStringLiteral("alldesktops")}},
            {QStringLiteral("minimize"), {T::Minimize, QStringLiteral("minimize")}},
            {QStringLiteral("maximize"), {T::Maximize, QStringLiteral("maximize")}},
            {QStringLiteral("close"), {T::Close, QStringLiteral("close")}},
            {QStringLiteral("help"), {T::ContextHelp, QStringLiteral("help")}},
            {QStringLiteral("shade"), {T::Shade, QStringLiteral("shade")}},
            {QStringLiteral("above"), {T::KeepAbove, QStringLiteral("keepabove")}},
            {QStringLiteral("below"), {T::KeepBelow, QStringLiteral("keepbelow")}},
            {QStringLiteral("spacer"), {T::Spacer, QString()}},
        };
        auto it = types.find(n);
        if (it == types.end()) {
            return nullptr;
        }
        return new Button(it->first, it->second, this, m_theme);
    }

    void updateBorders()
    {
        const Theme &t = *m_theme;
        const bool mh = window()->isMaximizedHorizontally(), mv = window()->isMaximizedVertically();
        const qreal side = t.bare ? 0 : t.border;
        const qreal top = t.bare ? 0 : t.titleH;
        setBorders(QMarginsF(mh ? 0 : side, top, mh ? 0 : side, mv ? 0 : side));
        // the invisible area around the visible border that still resizes the window
        const qreal g = std::max<qreal>(0, t.grab - side);
        setResizeOnlyBorders(QMarginsF(mh ? 0 : g, mv ? 0 : std::max<qreal>(0, t.grab - (t.bare ? 0 : 2)), mh ? 0 : g, mv ? 0 : g));
        // round the window itself: with a frame, so it does not cover the frame's corners; with "no frame", on its own
        if (t.radius > 0 && !window()->isMaximized()) {
            // the corners effect clips the window to the cut; without it, the circle that touches the slope from inside
            const qreal r = t.cut ? (t.radius + M_SQRT2 * t.border) * (1 + M_SQRT1_2) : t.radius;
            setBorderRadius(KDecoration3::BorderRadius(r, r, r, r));
        } else {
            setBorderRadius(KDecoration3::BorderRadius());
        }
    }

    void layout()
    {
        if (m_theme->bare) {
            setTitleBar(QRectF());
            return;
        }
        setTitleBar(QRectF(0, 0, size().width(), m_theme->titleH));
        const Theme &t = *m_theme;
        const bool max = window()->isMaximized();
        const qreal w = size().width();
        const qreal edge = max ? 4 : t.edge;
        const qreal y = std::max<qreal>(0, (t.titleH - t.btnSize) / 2);
        m_left->setPos(QPointF(edge, y));
        m_right->setPos(QPointF(w - edge - m_right->geometry().width(), y));
        m_center->setPos(QPointF((w - m_center->geometry().width()) / 2, y));
        qreal l = m_left->geometry().width() > 0 ? m_left->geometry().right() + 10 : edge + 10;
        qreal r = m_right->geometry().width() > 0 ? m_right->geometry().left() - 10 : w - edge - 10;
        if (m_center->geometry().width() > 0) {
            r = std::min(r, m_center->geometry().left() - 10);
        }
        const QRectF caption(l, 0, std::max<qreal>(0, r - l), t.titleH);
        if (caption != m_caption) {
            m_caption = caption;
            update(QRectF(0, 0, w, t.titleH));
        }
    }

    QString m_themeName;
    std::shared_ptr<Theme> m_theme;
    std::unique_ptr<KDecoration3::DecorationButtonGroup> m_left, m_center, m_right;
    QTimer m_layoutTimer;
    QRectF m_caption;
};

Button::Button(KDecoration3::DecorationButtonType type, const QString &file, Decoration *deco, const std::shared_ptr<Theme> &theme)
    : KDecoration3::DecorationButton(type, deco, deco)
    , m_file(file)
    , m_theme(theme)
{
    setGeometry(QRectF(0, 0, theme->btnSize, theme->btnSize));
}

void Button::paint(QPainter *p, const QRectF &)
{
    if (!isVisible() || m_file.isEmpty()) {
        return;
    }
    const auto *w = decoration()->window();
    if (type() == KDecoration3::DecorationButtonType::Menu) {
        // the window menu button is the application's icon
        const qreal s = geometry().width() * 0.85;
        const QRectF r(geometry().center() - QPointF(s / 2, s / 2), QSizeF(s, s));
        w->icon().paint(p, r.toRect());
        return;
    }
    if (type() == KDecoration3::DecorationButtonType::ExcludeFromCapture) {
        // a crossed eye in the title's colour, 16 units wide
        p->save();
        p->setRenderHint(QPainter::Antialiasing);
        const qreal s = std::min<qreal>(geometry().width(), 18);
        p->translate(geometry().center() - QPointF(s / 2, s / 2));
        p->scale(s / 16, s / 16);
        QColor c = w->isActive() ? m_theme->ink : m_theme->faint;
        if (isHovered()) {
            QColor back = c;
            back.setAlphaF(0.15);
            p->setPen(Qt::NoPen);
            p->setBrush(back);
            p->drawEllipse(QPointF(8, 8), 8, 8);
        }
        p->setBrush(Qt::NoBrush);
        p->setPen(QPen(c, 1.4, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
        QPainterPath eye(QPointF(2.2, 8));
        eye.quadTo(QPointF(8, 1.4), QPointF(13.8, 8));
        eye.quadTo(QPointF(8, 14.6), QPointF(2.2, 8));
        p->drawPath(eye);
        p->drawEllipse(QPointF(8, 8), 1.7, 1.7);
        p->drawLine(QPointF(3.4, 12.6), QPointF(12.6, 3.4));
        p->restore();
        return;
    }
    const QString file = type() == KDecoration3::DecorationButtonType::Maximize && w->isMaximized() ? QStringLiteral("restore") : m_file;
    const bool toggled = isChecked() && type() != KDecoration3::DecorationButtonType::Maximize;
    QString state = !isEnabled() ? QStringLiteral("deactivated")
        : (isPressed() || toggled) ? QStringLiteral("pressed")
        : isHovered()              ? QStringLiteral("hover")
                                   : QString();
    QString key = w->isActive() ? file + QLatin1Char('-') + (state.isEmpty() ? QStringLiteral("active") : state)
                                : file + QLatin1Char('-') + (state.isEmpty() ? QStringLiteral("inactive") : state + QStringLiteral("-inactive"));
    QImage img = m_theme->buttons.value(key);
    if (img.isNull()) {
        img = m_theme->buttons.value(file + QStringLiteral("-active"));
    }
    if (!img.isNull()) {
        p->save();
        p->setRenderHint(QPainter::SmoothPixmapTransform);
        p->drawImage(geometry(), img);
        p->restore();
    }
}

} // namespace Kvarts

K_PLUGIN_FACTORY_WITH_JSON(KvartsDecorationFactory, "org.kvarts.decoration.json", registerPlugin<Kvarts::Decoration>();)

#include "kvarts-frame.moc"
