// Snow: flakes fall over the wallpaper, pile up on windows and on the taskbar, and give way to the pointer.
//
// Everything is drawn with items of KWin's own scene, not with paint hooks, so the effect costs nothing in the paint
// chain and only what moves is painted again:
//   flakes  one item per monitor, a child of the wallpaper window: above the wallpaper, below every window
//   piles   one item per window, a child of that window: it moves, hides and is stacked with it. A window hidden from
//           screen sharing takes its pile along (scene filters skip the window with all its children)
//   crumbs  one item over everything, there only while something falls off
//   balls   one item per snowball or snowman: a child of the window it stands on, over everything while held or falling
// Everything that is a child of the overlay gets into recordings. So while a window is hidden from screen sharing, crumbs
// and moving balls near it are children of that window instead ("veiled"): the scene filters skip them along with it.
// The physics is in snow-sim.h and snow-balls.h. The pointer is only watched (an input spy cannot take an event). With
// the snowballs on, a filter takes the presses of the left button on snow and balls that can be seen, and nothing else.
//
// Reads $KVARTS_RUNTIME_DIR/snow.json (settings and the weather package) and $KVARTS_RUNTIME_DIR/bars/<monitor>.json
// (the visible shape of the taskbar inside its window, written by BarShape.qml):
//   { "shown": true, "x": 0, "y": 8, "w": 900, "h": 48, "radius": 14, "ms": 220 }
// With "ms" the bar is on its way there for so long, slowing down (OutCubic), and the snow goes with it.
#include <core/output.h>
#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <input.h>
#include <input_event.h>
#include <input_event_spy.h>
#include <layershellv1window.h>
#include <pointer_input.h>
#include <scene/borderradius.h>
#include <scene/imageitem.h>
#include <scene/itemgeometry.h>
#include <scene/windowitem.h>
#include <scene/workspacescene.h>
#include <wayland/layershell_v1.h>
#include <wayland/surface.h>
#include <window.h>
#include <workspace.h>

#include <KPluginFactory>
#include <QColor>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDBusVariant>
#include <QDir>
#include <QElapsedTimer>
#include <QFile>
#include <QFileInfo>
#include <QFileSystemWatcher>
#include <QImageReader>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPainter>
#include <QPainterPath>
#include <QStandardPaths>
#include <QTimer>

#include <map>
#include <memory>
#include <optional>
#include <unordered_map>

#include "snow-balls.h"
#include "snowmen.h"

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

static const LayerShellV1Window *asLayer(const Window *w)
{
    return w->inherits("KWin::LayerShellV1Window") ? static_cast<const LayerShellV1Window *>(w) : nullptr;
}

static snow::Box toBox(const RectF &r)
{
    return {float(r.x()), float(r.y()), float(r.width()), float(r.height())};
}

/// Many small pictures out of one texture, drawn with one call.
class SpriteItem : public ImageItem
{
public:
    using ImageItem::ImageItem;

    struct Sprite {
        RectF at; // of the item
        RectF from; // of the picture
    };

    void show(std::vector<Sprite> sprites)
    {
        const int columns = int(std::ceil(size().width() / CELL)), rows = int(std::ceil(size().height() / CELL));
        m_dirty.assign(size_t(std::max(0, columns)) * std::max(0, rows), 0);
        touch(m_sprites, columns, rows);
        touch(sprites, columns, rows);
        m_sprites = std::move(sprites);
        discardQuads();
        if (const RegionF dirty = area(columns, rows); !dirty.isEmpty()) {
            scheduleRepaint(dirty);
        }
    }

    bool empty() const
    {
        return m_sprites.empty();
    }

protected:
    WindowQuadList buildQuads(ItemRenderer *) const override
    {
        WindowQuadList out;
        out.reserve(m_sprites.size());
        for (const Sprite &s : m_sprites) {
            WindowQuad q;
            q[0] = WindowVertex(s.at.topLeft(), s.from.topLeft());
            q[1] = WindowVertex(s.at.topRight(), s.from.topRight());
            q[2] = WindowVertex(s.at.bottomRight(), s.from.bottomRight());
            q[3] = WindowVertex(s.at.bottomLeft(), s.from.bottomLeft());
            out.append(q);
        }
        return out;
    }

private:
    // The place to draw again, in coarse cells. One rectangle for each flake costs far more than the drawing: KWin joins
    // them one by one, and does everything below them once for each (a whole core at 800 flakes).
    static constexpr int CELL = 128;

    void touch(const std::vector<Sprite> &sprites, int columns, int rows)
    {
        for (const Sprite &s : sprites) {
            const int x1 = std::max(0, int(std::floor((s.at.left() - 1) / CELL))), x2 = std::min(columns - 1, int(std::floor((s.at.right() + 1) / CELL)));
            const int y1 = std::max(0, int(std::floor((s.at.top() - 1) / CELL))), y2 = std::min(rows - 1, int(std::floor((s.at.bottom() + 1) / CELL)));
            for (int y = y1; y <= y2; ++y) {
                for (int x = x1; x <= x2; ++x) {
                    m_dirty[size_t(y) * columns + x] = 1;
                }
            }
        }
    }

    RegionF area(int columns, int rows) const
    {
        RegionF out;
        for (int y = 0; y < rows; ++y) {
            const char *row = m_dirty.data() + size_t(y) * columns;
            for (int x = 0; x < columns; ++x) {
                if (!row[x]) {
                    continue;
                }
                int end = x + 1;
                // a gap of one cell is not worth a rectangle
                while (end < columns && (row[end] || (end + 1 < columns && row[end + 1]))) {
                    ++end;
                }
                out += RectF(x * CELL, y * CELL, (end - x) * CELL, CELL);
                x = end;
            }
        }
        return out;
    }

    std::vector<char> m_dirty;
    std::vector<Sprite> m_sprites;
};

struct Look {
    QStringList files;
    QColor top{0xff, 0xff, 0xff}, bottom{0xcf, 0xe0, 0xf2}, edge{0x8f, 0xa9, 0xc4};
    float opacity = 0.95f;
};

/// The flakes in a few sizes each: a texture has no smaller copies of itself, and a 64 px star squeezed to 6 px glitters.
class Atlas
{
public:
    static constexpr int SIZES[] = {8, 16, 32, 64};
    static constexpr int GAP = 2;

    QImage image;
    int count = 0;

    void build(const Look &look)
    {
        std::vector<QImage> pictures;
        for (const QString &file : look.files) {
            // it comes from a package: a small PNG and nothing else
            if (pictures.size() >= 16 || QFileInfo(file).size() > 256 * 1024) {
                continue;
            }
            QImageReader reader(file, "png");
            const QSize size = reader.size();
            if (!size.isValid() || size.width() > 128 || size.height() > 128) {
                qWarning() << "kvartssnow: not a small png:" << file;
                continue;
            }
            if (const QImage picture = reader.read(); !picture.isNull()) {
                pictures.push_back(picture.convertToFormat(QImage::Format_ARGB32_Premultiplied));
            }
        }
        if (pictures.empty()) {
            QImage dot(64, 64, QImage::Format_ARGB32_Premultiplied);
            dot.fill(Qt::transparent);
            QPainter painter(&dot);
            QRadialGradient g(32, 32, 31);
            g.setColorAt(0, QColor(255, 255, 255, 250));
            g.setColorAt(0.45, QColor(255, 255, 255, 215));
            g.setColorAt(1, QColor(255, 255, 255, 0));
            painter.fillRect(dot.rect(), g);
            painter.end();
            pictures.push_back(dot);
        }
        count = int(pictures.size());
        int width = 0;
        for (int s : SIZES) {
            width += s + GAP;
        }
        // the last row: a lump of the pile
        image = QImage(width, (count + 1) * (64 + GAP), QImage::Format_ARGB32_Premultiplied);
        image.fill(Qt::transparent);
        QPainter painter(&image);
        for (int i = 0; i < count; ++i) {
            for (int s : SIZES) {
                painter.drawImage(from(i, s).toRect().topLeft(), pictures[i].scaled(s, s, Qt::IgnoreAspectRatio, Qt::SmoothTransformation));
            }
        }
        painter.setRenderHint(QPainter::Antialiasing);
        painter.setPen(Qt::NoPen);
        for (int s : SIZES) {
            const RectF r = from(count, s);
            const double pen = std::max(0.6, s / 14.0);
            QLinearGradient g(0, r.top(), 0, r.bottom());
            g.setColorAt(0.3, look.top);
            g.setColorAt(1, look.bottom);
            painter.setBrush(g);
            QColor edge = look.edge;
            edge.setAlphaF(0.5);
            painter.setPen(QPen(edge, pen));
            painter.drawEllipse(QRectF(r.x(), r.y(), r.width(), r.height()).adjusted(pen, pen, -pen, -pen));
        }
    }

    /// the smallest copy that is not blown up
    RectF from(int sprite, float devicePixels) const
    {
        int x = 0;
        for (int s : SIZES) {
            if (s >= devicePixels || s == SIZES[std::size(SIZES) - 1]) {
                return RectF(x, sprite * (64 + GAP), s, s);
            }
            x += s + GAP;
        }
        return RectF();
    }
};

/// The snow of one window. In tiles: a flake that lands on a taskbar must not cost a picture as wide as the screen, and
/// KWin sends a changed picture to the graphics card as a whole.
class PileItem : public Item
{
public:
    using Item::Item;

    /// `at`: the left end of the edge in the coordinates of the window. `all`: the look is another one.
    void draw(const snow::Pile &pile, const QPointF &at, double scale, const Look &look, bool all)
    {
        const int below = int(std::ceil(pile.radius));
        const int above = (int(std::ceil(pile.highest())) + 2 + 15) / 16 * 16;
        all |= above != m_above || below != m_below || scale != m_scale;
        m_above = above;
        m_below = below;
        m_scale = scale;
        setGeometry(RectF(at.x(), at.y() - above, pile.width, above + below));
        const int width = std::max(1, int(std::ceil(pile.width * scale)));
        const int height = std::max(1, int(std::ceil((above + below) * scale)));
        const size_t count = (width + TILE - 1) / TILE;
        if (m_tiles.size() > count) {
            m_tiles.resize(count);
        }
        while (m_tiles.size() < count) {
            m_tiles.push_back(std::make_unique<Tile>(this));
        }
        for (size_t t = 0; t < count; ++t) {
            Tile &tile = *m_tiles[t];
            const int from = int(t) * TILE, used = std::min(TILE, width - from);
            // the columns that show in it; the soft line looks a few further
            const int n = int(pile.h.size());
            const int a = std::clamp(int(from / scale / snow::CELL) - 6, 0, n), b = std::clamp(int((from + used) / scale / snow::CELL) + 7, a, n);
            // the right corner of the window is in it, or was
            const float end = pile.width < (from + used) / scale + pile.radius + 2 ? pile.width : -1;
            bool dirty = all || tile.end != end || int(tile.h.size()) != b - a;
            for (int i = a; i < b && !dirty; ++i) {
                dirty = std::abs(tile.h[i - a] - pile.h[i]) > 0.2f;
            }
            if (!dirty) {
                continue;
            }
            tile.end = end;
            tile.h.assign(pile.h.begin() + a, pile.h.begin() + b);
            QImage out(TILE, height, QImage::Format_ARGB32_Premultiplied);
            out.fill(Qt::transparent);
            paint(out, from, used, a, tile.h, pile, above, scale, look);
            tile.from = RectF(0, 0, used, (above + below) * scale);
            tile.setGeometry(RectF(from / scale, 0, used / scale, above + below));
            tile.setImage(out);
        }
    }

    /// how far it reaches over the edge
    int above() const
    {
        return m_above;
    }

private:
    static constexpr int TILE = 256; // pixels of the screen

    class Tile : public ImageItem
    {
    public:
        using ImageItem::ImageItem;
        std::vector<float> h; // as it was drawn
        float end = -2;
        RectF from;

    protected:
        WindowQuadList buildQuads(ItemRenderer *) const override
        {
            WindowQuadList out;
            const RectF r = rect();
            if (!r.isEmpty()) {
                WindowQuad q;
                q[0] = WindowVertex(r.topLeft(), from.topLeft());
                q[1] = WindowVertex(r.topRight(), from.topRight());
                q[2] = WindowVertex(r.bottomRight(), from.bottomRight());
                q[3] = WindowVertex(r.bottomLeft(), from.bottomLeft());
                out.append(q);
            }
            return out;
        }
    };

    /// `h`: the columns from `first` on; `left`: the pixel of the pile the picture begins with
    static void paint(QImage &out, int left, int columns, int first, std::vector<float> h, const snow::Pile &pile, int above, double scale, const Look &look)
    {
        // the columns of the physics are rough; the eye gets a soft line
        std::vector<float> t(h.size());
        const int n = int(h.size());
        if (!n) {
            return;
        }
        for (int pass = 0; pass < 2; ++pass) {
            for (int i = 0; i < n; ++i) {
                float sum = 0;
                for (int d = -2; d <= 2; ++d) {
                    sum += h[std::clamp(i + d, 0, n - 1)];
                }
                t[i] = sum / 5;
            }
            h.swap(t);
        }
        const float r = pile.radius;
        const float base = above * scale;
        std::vector<QRgb *> line(out.height());
        for (int y = 0; y < out.height(); ++y) {
            line[y] = reinterpret_cast<QRgb *>(out.scanLine(y));
        }
        const float top[3] = {float(look.top.redF()), float(look.top.greenF()), float(look.top.blueF())};
        const float bottom[3] = {float(look.bottom.redF()), float(look.bottom.greenF()), float(look.bottom.blueF())};
        const float edge[3] = {float(look.edge.redF()), float(look.edge.greenF()), float(look.edge.blueF())};
        for (int x = 0; x < columns; ++x) {
            const float lx = (left + x + 0.5f) / scale;
            const float c = std::clamp(lx / snow::CELL - 0.5f - first, 0.f, float(n - 1));
            const int i = int(c);
            const float height = h[i] + (h[std::min(i + 1, n - 1)] - h[i]) * (c - i);
            if (height < 0.15f) {
                continue;
            }
            // over a round corner the snow reaches down to the arc
            const float in = std::max(0.f, r - std::min(lx, pile.width - lx));
            const float arc = in > 0 ? r - std::sqrt(std::max(0.f, r * r - in * in)) : 0;
            // a thin layer gets its shade too: it has to be seen on a white title bar
            const float deep = std::min(22.f, height + 2) * scale;
            const float from = base - height * scale, to = base + arc * scale;
            const float thin = std::min(1.f, height / 1.5f) * look.opacity;
            for (int y = std::max(0, int(from)); y < out.height() && y < to; ++y) {
                const float cover = std::min(y + 1.f, to) - std::max(float(y), from);
                if (cover <= 0) {
                    continue;
                }
                const float depth = y + 0.5f - from;
                const float k = std::clamp(depth / deep, 0.f, 1.f);
                const float rim = std::max(0.f, 1 - depth / (1.3f * float(scale))) * 0.55f;
                // grains, always the same ones at the same place
                const uint32_t noise = (uint32_t(left + x) * 73856093u) ^ (uint32_t(out.height() - y) * 19349663u);
                const float grain = ((noise >> 7) % 100) / 100.f * 0.05f;
                const float a = cover * thin;
                int rgb[3];
                for (int j = 0; j < 3; ++j) {
                    float v = top[j] + (bottom[j] - top[j]) * k * k;
                    v += (edge[j] - v) * rim;
                    rgb[j] = int(std::clamp(v - grain, 0.f, 1.f) * a * 255 + 0.5f);
                }
                line[y][x] = qRgba(rgb[0], rgb[1], rgb[2], int(a * 255 + 0.5f));
            }
        }
    }

    std::vector<std::unique_ptr<Tile>> m_tiles;
    int m_above = 0, m_below = -1;
    double m_scale = 0;
};

/// A snowball, or the two or three of a snowman, as one small picture that is painted again only when it changes.
class FigureItem : public ImageItem
{
public:
    using ImageItem::ImageItem;

    Window *on = nullptr; // the window it is a child of; nullptr: over everything
    bool loose = true; // it does not stand on that window
    const void *front = nullptr; // the pile it stands behind

    /// `origin`: the corner of the parent on the desktop
    void show(const std::vector<const snow::Ball *> &balls, const QPointF &origin, double scale, const Look &look, bool fresh)
    {
        const snow::Ball &low = *balls.front();
        const bool man = balls.size() > 1;
        // the middle of the lowest ball is the middle of the picture
        double side = 0, up = 0;
        std::vector<float> now{float(scale)};
        for (const snow::Ball *b : balls) {
            side = std::max<double>(side, std::abs(b->x - low.x) + b->r * (man ? 2.1 : 1.12) + 4);
            up = std::max<double>(up, low.y - b->y + b->r * (man && b == balls.back() ? snowmen::HEADROOM : 1.12) + 4);
            // in steps of about a quarter of a pixel
            now.insert(now.end(), {std::round(b->r * 4), std::round((b->x - low.x) * 4), std::round((b->y - low.y) * 4), std::round(b->angle * b->r * 3)});
        }
        const snow::Ball &head = *balls.back();
        if (man) {
            now.insert(now.end(), {std::round(head.lookX * head.r * 1.5f), std::round(head.lookY * head.r * 1.5f), std::round(head.wave * 30), float(head.blink < 0)});
        }
        const double down = low.r * 1.12 + 3;
        const QSizeF size(std::ceil(side / 8) * 16, std::ceil((up + down) / 8) * 8);
        const QPointF middle(size.width() / 2, size.height() - down);
        setGeometry(RectF(QPointF(low.x, low.y) - middle - origin, size));
        if (!fresh && now == m_drawn && size == m_size) {
            return;
        }
        m_drawn = std::move(now);
        m_size = size;
        QImage out((size * scale).toSize(), QImage::Format_ARGB32_Premultiplied);
        out.fill(Qt::transparent);
        QPainter painter(&out);
        painter.setRenderHint(QPainter::Antialiasing);
        painter.scale(scale, scale);
        painter.translate(middle);
        const auto at = [&](const snow::Ball &b) { return QPointF(b.x - low.x, b.y - low.y); };
        const snowmen::Dress &dress = snowmen::dressOf(head);
        if (man) {
            snowmen::arms(painter, at(*balls[balls.size() - 2]), balls[balls.size() - 2]->r, head.wave, dress);
        }
        for (const snow::Ball *b : balls) {
            ball(painter, at(*b), *b, look);
            if (b != &head && dress.buttons) {
                snowmen::buttons(painter, at(*b), *b, head);
            }
        }
        if (man) {
            snowmen::neck(painter, at(head), head, dress);
            snowmen::face(painter, at(head), head, dress);
            snowmen::hat(painter, at(head), head, dress);
        }
        painter.end();
        setImage(out);
    }

private:
    static void ball(QPainter &p, const QPointF &c, const snow::Ball &b, const Look &look)
    {
        QRadialGradient g(c - QPointF(b.r * 0.3, b.r * 0.45), b.r * 1.55);
        g.setColorAt(0, look.top);
        g.setColorAt(0.55, look.top);
        g.setColorAt(1, look.bottom);
        QColor edge = look.edge;
        edge.setAlphaF(0.55);
        p.setBrush(g);
        p.setPen(QPen(edge, 1));
        // through the middles between the points, so that it has no corners
        constexpr int N = 32;
        const auto point = [&](int i) {
            const double a = i * 2 * M_PI / N;
            return c + QPointF(std::cos(a), std::sin(a)) * (b.r * b.outline(a) - 0.5);
        };
        QPainterPath path((point(0) + point(N - 1)) / 2);
        for (int i = 0; i < N; ++i) {
            path.quadTo(point(i), (point(i) + point(i + 1)) / 2);
        }
        path.closeSubpath();
        p.drawPath(path);
    }

    std::vector<float> m_drawn;
    QSizeF m_size;
};

class KvartsSnow;

/// Takes the presses that are for the snow. Below the shortcuts and the lock screen, above windows and their popups.
class Grab : public InputEventFilter
{
public:
    explicit Grab(KvartsSnow *snow)
        : InputEventFilter(InputFilterOrder::Effects)
        , m_snow(snow)
    {
    }
    bool pointerMotion(PointerMotionEvent *event) override;
    bool pointerButton(PointerButtonEvent *event) override;

private:
    KvartsSnow *m_snow;
};

class KvartsSnow : public Effect, public InputEventSpy
{
    Q_OBJECT
public:
    KvartsSnow()
    {
        m_world.random.s = uint32_t(QDateTime::currentMSecsSinceEpoch()) | 1;
        m_balls.begin(int(m_world.random.next() * 1000)); // not the same snowman first every day
        m_tick.setTimerType(Qt::PreciseTimer);
        connect(&m_tick, &QTimer::timeout, this, &KvartsSnow::tick);
        m_glide.setTimerType(Qt::PreciseTimer);
        connect(&m_glide, &QTimer::timeout, this, &KvartsSnow::glide);
        connect(workspace(), &Workspace::windowAdded, this, &KvartsSnow::watch);
        connect(workspace(), &Workspace::windowRemoved, this, &KvartsSnow::forget);
        connect(effects, &EffectsHandler::screenLockingChanged, this, &KvartsSnow::wake);
        connect(workspace(), &Workspace::dpmsStateChanged, this, &KvartsSnow::wake);
        for (Window *w : workspace()->windows()) {
            watch(w);
        }
        connect(&m_bars, &QFileSystemWatcher::directoryChanged, this, &KvartsSnow::loadBars);
        connect(&m_bars, &QFileSystemWatcher::fileChanged, this, &KvartsSnow::loadBars);
        watchPower();
        reconfigure(ReconfigureAll);
    }

    ~KvartsSnow() override
    {
        effects->makeOpenGLContextCurrent();
        m_tick.stop();
        m_glide.stop();
        listen(false);
        m_figures.clear();
        m_held.clear();
        m_flakes.clear();
        m_crumbs.reset();
        m_veiled.reset();
    }

    /// It has no paint hooks; its items are painted by the scene.
    bool isActive() const override
    {
        return false;
    }

    bool blocksDirectScanout() const override
    {
        return false;
    }

    void reconfigure(ReconfigureFlags) override
    {
        loadConfig();
        loadBars();
        apply();
    }

    void pointerMotion(PointerMotionEvent *event) override
    {
        const QPointF at = m_pointer = event->position;
        const auto now = event->timestamp;
        const float dt = std::chrono::duration<float>(now - std::exchange(m_pointerTime, now)).count();
        if (m_balls.holding()) {
            m_balls.drag(m_world, at.x(), at.y(), std::clamp(dt, 0.001f, 0.2f));
            m_dragged = nowMs();
            // at once: a ball that trails behind the pointer feels heavy. But a mouse may tell 1000 times a second
            if (m_dragged - m_shown >= 4) {
                m_shown = m_dragged;
                effects->makeOpenGLContextCurrent();
                showFigures();
            }
            hurry();
            return;
        }
        if (m_balls.watching()) {
            hurry(); // snowmen look at the pointer
        }
    }

    /// Whether the button belongs to the snow.
    bool takeButton(PointerButtonEvent *event)
    {
        if (m_balls.holding()) {
            if (event->button == Qt::LeftButton && event->state == PointerButtonState::Released) {
                letGo();
            }
            return true;
        }
        if (!m_ballsOn || m_world.ending || event->button != Qt::LeftButton || event->state != PointerButtonState::Pressed) {
            return false;
        }
        const QPointF at = event->position;
        if (event->modifiers == Qt::NoModifier && event->buttons == Qt::LeftButton && within(at) && m_balls.press(m_world, at.x(), at.y(), edgeGap)) {
            m_dragged = nowMs();
            if (!m_quiet) {
                cursor(Qt::ClosedHandCursor);
            }
            hurry();
            return true;
        }
        return false;
    }

    /// Whether the move belongs to the snow. Also shows that something can be taken.
    bool takeMotion(const QPointF &at, Qt::MouseButtons buttons)
    {
        if (m_balls.holding()) {
            return true;
        }
        const bool hand = m_ballsOn && !m_world.ending && buttons == Qt::NoButton && within(at);
        cursor(hand && !m_quiet ? std::optional(Qt::OpenHandCursor) : std::nullopt);
        return false;
    }

private Q_SLOTS:
    void powerChanged(const QString &, const QVariantMap &changed, const QStringList &)
    {
        if (const auto it = changed.constFind(QStringLiteral("OnBattery")); it != changed.constEnd()) {
            m_onBattery = it->toBool();
            apply();
        }
    }

private:
    /// one edge that can hold snow
    struct Held {
        snow::Pile pile;
        std::unique_ptr<PileItem> item;
        RectF edge; // on the desktop: the window, or the visible bar of a taskbar
        bool secret = false;
        bool live = false; // seen in this pass
        bool fresh = true; // the look is another one
        qint64 drawn = 0;
        // how it is being dragged
        float vx = 0, vy = 0, slack = 0;
        qint64 moved = 0;
    };

    /// The visible bar of a taskbar, in its window. While it is on its way to another shape its snow lies on an edge as
    /// long as both together: so it stays where it is on the screen, and only what lost its hold falls.
    struct Bar {
        bool shown = true;
        RectF box, from;
        float radius = 0;
        int ms = 0;
        qint64 start = 0;

        float way() const
        {
            const float k = ms > 0 ? std::clamp(float(nowMs() - start) / ms, 0.f, 1.f) : 1;
            return 1 - (1 - k) * (1 - k) * (1 - k);
        }
        bool gliding() const { return way() < 1; }
        RectF now() const
        {
            const double k = way();
            const auto mix = [k](double a, double b) { return a + (b - a) * k; };
            return RectF(mix(from.x(), box.x()), mix(from.y(), box.y()), mix(from.width(), box.width()), mix(from.height(), box.height()));
        }
        RectF edge() const
        {
            if (!gliding()) {
                return box;
            }
            const RectF at = now();
            const double left = std::min(from.x(), box.x()), right = std::max(from.right(), box.right());
            return RectF(left, at.y(), right - left, at.height());
        }
    };

    /// the shape of our own taskbar
    const Bar *barOf(const Window *w) const
    {
        const LogicalOutput *output = w->output();
        const auto it = m_barShapes.find(output ? output->name() : QString());
        return it == m_barShapes.end() ? nullptr : &it->second;
    }

    /// Takes the snow along with a taskbar that changes its shape, at the rate of the screen.
    void glide()
    {
        effects->makeOpenGLContextCurrent();
        std::vector<Window *> bars;
        for (const auto &[w, held] : m_held) {
            if (isBar(w) && barOf(w)) {
                bars.push_back(w);
            }
        }
        for (Window *w : bars) {
            follow(w);
            Held &held = m_held.at(w);
            const Bar &bar = *barOf(w);
            if (!bar.shown || !bar.gliding()) {
                continue;
            }
            const RectF now = bar.now().translated(w->frameGeometry().topLeft());
            if (const auto cut = held.pile.trim(now.x() - held.edge.x(), now.right() - held.edge.x()); !cut.empty()) {
                spill(held, cut, 0, 0);
                draw(w, held);
            }
        }
        showFigures();
        if (std::ranges::none_of(m_barShapes, [](const auto &b) { return b.second.gliding(); })) {
            m_glide.stop();
        }
    }

    // ---- snowballs

    /// next to the edge of a window it is resized
    static float edgeGap(const snow::Body &b)
    {
        return isBar(reinterpret_cast<const Window *>(quintptr(b.id))) ? 0 : 5;
    }

    /// Whether a press there would reach snow or a ball the user sees: nothing of the system may lie over it.
    bool within(const QPointF &at)
    {
        if (resting() || workspace()->moveResizeWindow() || effects->hasActiveFullScreenEffect()) {
            return false;
        }
        // the bodies are from the last tick; a window may be gone since
        const snow::Body *owner = m_balls.reach(m_world, at.x(), at.y(), edgeGap);
        const bool air = !owner && m_balls.overAir(at.x(), at.y());
        if (!owner && !air) {
            return false;
        }
        // the pointer is recorded: over a hidden window its shape would tell where the snow, and so the edge, is
        m_quiet = owner ? owner->secret : m_world.veiled(at.x(), at.y());
        const Window *top = input()->findToplevel(at);
        if (top && (asLayer(top) || top->isPopupWindow() || top->isUnmanaged()) && !isBar(top) && !top->isDesktop()) {
            return false;
        }
        const auto &stack = workspace()->stackingOrder();
        for (auto it = stack.crbegin(); it != stack.crend(); ++it) {
            const Window *w = *it;
            // a closed window stays in the stack while it fades; KWin's own ones have no QWindow then, and asking crashes
            if (!w->isDeleted() && w->hasPopupGrab()) {
                return false; // the click closes a menu
            }
        }
        if (owner) {
            for (auto it = stack.crbegin(); it != stack.crend(); ++it) {
                if (quint64(quintptr(*it)) == owner->id) {
                    break;
                }
                if (*it == top) {
                    return false;
                }
            }
        }
        return true;
    }

    void cursor(std::optional<Qt::CursorShape> shape)
    {
        if (shape == m_cursor) {
            return;
        }
        m_cursor = shape;
        if (shape) {
            input()->pointer()->setEffectsOverrideCursor(*shape);
        } else {
            input()->pointer()->removeEffectsOverrideCursor();
        }
    }

    void letGo()
    {
        if (!m_balls.holding()) {
            return;
        }
        if (nowMs() - m_dragged > 80) {
            m_balls.rest();
        }
        m_balls.release(m_world);
        cursor(std::nullopt);
        hurry();
    }

    Window *windowOf(uint64_t body) const
    {
        const auto it = std::ranges::find_if(m_held, [&](const auto &e) { return quint64(quintptr(e.first)) == body; });
        return it == m_held.end() ? nullptr : it->first;
    }

    /// the window what must not be recorded is a part of
    Window *cloak() const
    {
        const snow::Body *b = m_world.cloak();
        return b ? reinterpret_cast<Window *>(quintptr(b->id)) : nullptr; // forget() takes closed ones out
    }

    /// Effects such as wobbly windows draw a moving window as one picture, with all that is a part of it, and seldom take
    /// a new one. Whatever reaches out of the window then bends it and stands still in the air. They also settle after it.
    bool unsteady(const Window *w) const
    {
        const auto it = m_held.find(const_cast<Window *>(w));
        return workspace()->moveResizeWindow() == w || (it != m_held.end() && nowMs() - it->second.moved < 1500);
    }

    /// takes away what is a part of a hidden window without lying on it, see unsteady()
    void bare(const Window *w)
    {
        if (w != cloak()) {
            return;
        }
        std::erase_if(m_world.crumbs, [](const snow::Crumb &c) { return c.veil; });
        m_veiled.reset();
        std::erase_if(m_figures, [w](const auto &e) { return e.second->on == w && e.second->loose; });
    }

    void showFigures()
    {
        std::erase_if(m_figures, [this](const auto &e) {
            const snow::Ball *b = m_balls.find(e.first);
            return !b || b->under;
        });
        for (const snow::Ball &b : m_balls.all) {
            if (b.under) {
                continue;
            }
            const bool loose = !b.on;
            Window *on = !loose ? windowOf(b.on) : b.veil ? cloak() : nullptr;
            if (b.veil && (!on || (loose && unsteady(on)))) {
                m_figures.erase(b.id); // rather unseen than recorded
                continue;
            }
            auto &item = m_figures[b.id];
            if (!item || item->on != on || item->loose != loose) {
                item.reset();
                Item *parent = on ? static_cast<Item *>(on->windowItem()) : effects->scene()->overlayItem();
                item = std::make_unique<FigureItem>(parent);
                item->on = on;
                item->loose = loose;
                if (on && loose) {
                    item->setZ(1000);
                } else if (on) {
                    item->stackBefore(on->windowItem()->windowContainer());
                } else {
                    item->setZ(-1); // under the pointer
                }
            }
            if (!loose && on) {
                // the snow lies in front of its foot
                const auto &held = m_held.at(on);
                if (held.item && item->front != held.item.get()) {
                    item->stackBefore(held.item.get());
                }
                item->front = held.item.get();
            }
            const LogicalOutput *output = workspace()->outputAt(QPointF(b.x, b.y));
            item->setOpacity(m_look.opacity);
            item->show(m_balls.figure(b.id), on ? QPointF(on->frameGeometry().topLeft()) : QPointF(), output ? output->scale() : 1, m_look, m_freshFigures);
        }
        m_freshFigures = false;
    }

    static qint64 nowMs()
    {
        return std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();
    }

    static QString runtimeDir()
    {
        const QString own = qEnvironmentVariable("KVARTS_RUNTIME_DIR");
        return own.isEmpty() ? QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QStringLiteral("/kvarts") : own;
    }

    static QJsonObject readJson(const QString &path)
    {
        QFile f(path);
        if (!f.open(QIODevice::ReadOnly) || f.size() > 256 * 1024) {
            return {};
        }
        return QJsonDocument::fromJson(f.readAll()).object();
    }

    void loadConfig()
    {
        const QJsonObject o = readJson(runtimeDir() + QStringLiteral("/snow.json")), l = o.value(QLatin1String("look")).toObject();
        const auto num = [](const QJsonValue &v, double fallback, double min, double max) {
            const double d = v.toDouble(fallback);
            return float(std::isfinite(d) ? std::clamp(d, min, max) : fallback);
        };
        const auto pair = [&](const char *key, double a, double b, double min, double max, float &low, float &high) {
            const QJsonArray v = l.value(QLatin1String(key)).toArray();
            low = num(v.at(0), a, min, max);
            high = std::max(low, num(v.at(1), b, min, max));
        };
        m_on = o.value(QLatin1String("on")).toBool(false);
        m_falling = o.value(QLatin1String("falling")).toBool(true);
        m_battery = o.value(QLatin1String("battery")).toString(QStringLiteral("piles"));
        m_fps = int(num(o.value(QLatin1String("fps")), 30, 15, 60));
        snow::Params &p = m_world.p;
        p.piles = o.value(QLatin1String("piles")).toBool(true);
        p.amount = num(o.value(QLatin1String("amount")), 1, 0.1, 3);
        p.speed = num(o.value(QLatin1String("speed")), 1, 0.2, 4);
        p.wind = num(o.value(QLatin1String("wind")), 0, -1, 1);
        p.size = num(o.value(QLatin1String("size")), 1, 0.3, 3);
        p.growth = num(o.value(QLatin1String("growth")), 1, 0.1, 10);
        p.ballSize = num(o.value(QLatin1String("ball_size")), 56, 20, 100);
        p.pileHeight = num(o.value(QLatin1String("pile_height")), 24, 4, 60);
        m_ballsOn = p.piles && o.value(QLatin1String("balls")).toBool(true);
        if (!m_ballsOn) {
            letGo();
            cursor(std::nullopt);
        }
        m_freshFigures = true;
        pair("size", 3, 9, 1, 64, p.sizeMin, p.sizeMax);
        pair("fall", 30, 80, 5, 600, p.fallMin, p.fallMax);
        p.sway = num(l.value(QLatin1String("sway")), 14, 0, 80);
        p.weight = num(l.value(QLatin1String("weight")), 1, 0.1, 10);
        p.stick = num(l.value(QLatin1String("stick")), 1, 0, 3);
        p.slope = num(l.value(QLatin1String("slope")), 0.7, 0.1, 3);

        Look look;
        for (const QJsonValue &v : l.value(QLatin1String("flakes")).toArray()) {
            if (QDir::isAbsolutePath(v.toString())) {
                look.files << v.toString();
            }
        }
        const auto color = [&](const char *key, QColor &to) {
            if (const QColor c(l.value(QLatin1String(key)).toString()); c.isValid()) {
                to = c;
            }
        };
        color("top", look.top);
        color("bottom", look.bottom);
        color("edge", look.edge);
        look.opacity = num(l.value(QLatin1String("opacity")), 0.95, 0.1, 1);
        m_look = look;
        m_atlas.build(m_look);
        p.sprites = m_atlas.count;
        for (auto &[w, held] : m_held) {
            held.pile.changed = held.pile.urgent = held.fresh = true;
        }
        for (auto &[w, item] : m_flakes) {
            item->setImage(m_atlas.image);
        }
        for (SpriteItem *item : {m_crumbs.get(), m_veiled.get()}) {
            if (item) {
                item->setImage(m_atlas.image);
            }
        }
    }

    void loadBars()
    {
        const QString dir = runtimeDir() + QStringLiteral("/bars");
        QDir().mkpath(dir);
        auto old = std::exchange(m_barShapes, {});
        bool gliding = false;
        const QStringList files = QDir(dir).entryList({QStringLiteral("*.json")}, QDir::Files);
        for (const QString &name : files) {
            const QJsonObject o = readJson(dir + QLatin1Char('/') + name);
            const RectF box(o.value(QLatin1String("x")).toDouble(), o.value(QLatin1String("y")).toDouble(),
                            std::max(0.0, o.value(QLatin1String("w")).toDouble()), std::max(0.0, o.value(QLatin1String("h")).toDouble()));
            Bar bar{o.value(QLatin1String("shown")).toBool(true) && !box.isEmpty(), box, box,
                    float(std::clamp(o.value(QLatin1String("radius")).toDouble(), 0.0, 60.0))};
            const QString screen = name.chopped(5);
            if (const auto it = old.find(screen); it != old.end() && it->second.shown && bar.shown) {
                const Bar &was = it->second;
                if (was.box == box) { // it is there, or on its way
                    bar.from = was.from;
                    bar.ms = was.ms;
                    bar.start = was.start;
                } else {
                    bar.from = was.now();
                    bar.ms = std::clamp(o.value(QLatin1String("ms")).toInt(), 0, 2000);
                    bar.start = nowMs();
                }
            }
            gliding |= bar.gliding();
            m_barShapes[screen] = bar;
        }
        // the files are replaced, not written into: a watch on a file is lost with it
        if (!m_bars.directories().contains(dir)) {
            m_bars.addPath(dir);
        }
        for (const QString &name : files) {
            m_bars.addPath(dir + QLatin1Char('/') + name);
        }
        if (m_tick.isActive()) {
            if (gliding) {
                double hz = 60;
                for (const LogicalOutput *o : workspace()->outputs()) {
                    hz = std::max(hz, o->refreshRate() / 1000.0);
                }
                m_glide.start(std::max(4, int(1000 / hz)));
            }
            glide();
            arrange();
            hurry();
        }
    }

    void watchPower()
    {
        QDBusConnection bus = QDBusConnection::systemBus();
        const QString name = QStringLiteral("org.freedesktop.UPower"), path = QStringLiteral("/org/freedesktop/UPower"),
                      props = QStringLiteral("org.freedesktop.DBus.Properties");
        bus.connect(name, path, props, QStringLiteral("PropertiesChanged"), this, SLOT(powerChanged(QString, QVariantMap, QStringList)));
        QDBusMessage ask = QDBusMessage::createMethodCall(name, path, props, QStringLiteral("Get"));
        ask << name << QStringLiteral("OnBattery");
        auto *watcher = new QDBusPendingCallWatcher(bus.asyncCall(ask), this);
        connect(watcher, &QDBusPendingCallWatcher::finished, this, [this](QDBusPendingCallWatcher *w) {
            w->deleteLater();
            if (const QDBusPendingReply<QDBusVariant> reply = *w; !reply.isError()) {
                m_onBattery = reply.value().variant().toBool();
                apply();
            }
        });
    }

    /// what is wanted now
    void apply()
    {
        const bool on = m_on && !(m_onBattery && m_battery == QLatin1String("off"));
        m_world.p.falling = m_falling && !(m_onBattery && m_battery == QLatin1String("piles"));
        m_world.ending = !on;
        wake();
    }

    bool resting() const
    {
        return effects->isScreenLocked() || workspace()->dpmsState() == Workspace::DpmsState::Off;
    }

    void wake()
    {
        const bool something = !m_world.ending || !m_held.empty() || !m_flakes.empty() || !m_balls.all.empty();
        if (resting() || !something) {
            m_tick.stop();
            listen(false);
            return;
        }
        listen(!m_world.ending && m_ballsOn);
        m_clock.start();
        hurry();
    }

    void hurry()
    {
        if (resting() || (m_world.ending && m_held.empty() && m_flakes.empty() && m_world.crumbs.empty() && m_balls.all.empty())) {
            return;
        }
        if (!m_tick.isActive() || m_tick.interval() != 1000 / m_fps) {
            m_tick.start(1000 / m_fps);
        }
    }

    void listen(bool on)
    {
        if (on == m_listening) {
            return;
        }
        m_listening = on;
        if (on) {
            m_pointer = input()->globalPointer();
            input()->installInputEventSpy(this);
            input()->installInputEventFilter(&m_grab);
        } else {
            letGo();
            cursor(std::nullopt);
            input()->uninstallInputEventSpy(this);
            input()->uninstallInputEventFilter(&m_grab);
        }
    }

    // ---- windows

    static bool isBar(const Window *w)
    {
        if (w->isDock()) {
            return true;
        }
        const LayerShellV1Window *layer = asLayer(w);
        const LayerSurfaceV1Interface *surface = layer ? surfaceOf(layer) : nullptr;
        return surface && surface->scope() == QLatin1String("kvarts-dock");
    }

    /// a window that lies on the desktop as a thing
    static bool isSolid(const Window *w)
    {
        if (w->isDeleted() || !w->readyForPainting() || !w->isShown() || !w->isOnCurrentDesktop() || !w->windowItem()) {
            return false;
        }
        if (isBar(w)) {
            return true;
        }
        return !asLayer(w) && !w->isDesktop() && !w->isPopupWindow()
            && (w->isNormalWindow() || w->isDialog() || w->isUtility()) && w->opacity() > 0.05;
    }

    static bool isFull(const Window *w)
    {
        return w->isFullScreen() || w->maximizeMode() == MaximizeFull;
    }

    /// The edge the snow lies on. Empty: this window holds none.
    RectF edgeOf(const Window *w, float &radius) const
    {
        const RectF frame = w->frameGeometry();
        radius = float(w->borderRadius().topLeft());
        if (!isBar(w)) {
            return frame;
        }
        if (const Bar *bar = barOf(w)) {
            radius = bar->radius;
            return bar->shown ? bar->edge().translated(frame.topLeft()) : RectF();
        }
        // a dock of someone else: where it takes clicks
        radius = 0;
        if (const SurfaceInterface *surface = w->surface()) {
            return surface->input().boundingRect().intersected(RectF(QPointF(), frame.size())).translated(frame.topLeft());
        }
        return frame;
    }

    void watch(Window *w)
    {
        connect(w, &Window::frameGeometryChanged, this, [this, w](const RectF &) { follow(w); });
        connect(w, &Window::minimizedChanged, this, [this, w] {
            if (w->isMinimized()) {
                shedAll(w);
            }
        });
        connect(w, &Window::interactiveMoveResizeStarted, this, [this, w] {
            bare(w);
        });
        connect(w, &Window::excludeFromCaptureChanged, this, [this] {
            if (m_tick.isActive()) { // at once: the next picture may be recorded
                effects->makeOpenGLContextCurrent();
                arrange();
                m_balls.refresh(m_world);
                showFigures();
                showCrumbs();
            }
        });
        hurry();
    }

    void forget(Window *w)
    {
        shedAll(w);
        effects->makeOpenGLContextCurrent();
        std::erase_if(m_figures, [w](const auto &e) { return e.second->on == w; });
        if (m_veiledOn == w) {
            m_veiled.reset();
        }
        m_held.erase(w);
        m_flakes.erase(w);
        std::erase_if(m_world.bodies, [w](const snow::Body &b) { return b.id == quint64(quintptr(w)); });
        unveil();
        disconnect(w, nullptr, this, nullptr);
        hurry();
    }

    void shedAll(Window *w)
    {
        const auto it = m_held.find(w);
        if (it == m_held.end()) {
            return;
        }
        spill(it->second, it->second.pile.shed(1), 0, 0);
        dropBalls(w, it->second.secret);
        hurry();
    }

    void dropBalls(const Window *w, bool secret)
    {
        const auto id = quint64(quintptr(w));
        secret ? m_balls.hide(id) : m_balls.lose(id);
    }

    void spill(const Held &held, const std::vector<snow::Pile::Cut> &cut, float vx, float vy)
    {
        if (!held.secret) { // it would have to be a part of the moving window: unsteady()
            m_world.drop(toBox(held.edge), cut, vx, vy);
        }
    }

    /// a window was moved or resized: at once, so that the snow does not trail behind its edge
    void follow(Window *w)
    {
        const auto it = m_held.find(w);
        if (it == m_held.end()) {
            return;
        }
        Held &held = it->second;
        float radius = 0;
        const RectF edge = edgeOf(w, radius), was = held.edge;
        if (edge == was) {
            return;
        }
        const qint64 now = nowMs();
        const float dt = std::clamp(float(now - held.moved) / 1000, 0.004f, 0.1f);
        const float dx = edge.x() - was.x(), dy = edge.y() - was.y();
        const bool byHand = workspace()->moveResizeWindow() == w;
        held.moved = now;
        bare(w);
        held.edge = edge;
        held.pile.radius = radius;
        if (isFull(w) || edge.isEmpty()) {
            held.edge = was;
            spill(held, held.pile.shed(1), 0, 0);
            held.edge = edge;
            dropBalls(w, held.secret);
        }
        const float before = held.vx;
        held.vx = held.vx * 0.6f + dx / dt * 0.4f;
        held.vy = held.vy * 0.6f + dy / dt * 0.4f;
        if (std::abs(edge.width() - was.width()) > 0.01) {
            // columns fall from where they were
            const auto cut = held.pile.resize(edge.width(), dx);
            const RectF now = std::exchange(held.edge, RectF(was.x(), edge.y(), was.width(), was.height()));
            spill(held, cut, 0, 0);
            held.edge = now;
            m_balls.resized(quint64(quintptr(w)), dx);
        } else if (byHand && std::abs(held.vx) > 1000) {
            held.slack -= std::copysign(std::min(12.f, (std::abs(held.vx) - 1000) * 0.008f), held.vx);
            if (std::abs(held.slack) >= snow::CELL) {
                spill(held, held.pile.shift(std::exchange(held.slack, 0.f)), held.vx * 0.25f, -40);
            }
        }
        if (byHand && std::abs(held.vy) > 1300) {
            spill(held, held.pile.shed(std::min(0.25f, (std::abs(held.vy) - 1300) / 12000)), held.vx * 0.2f, held.vy * 0.15f);
        }
        if (held.item) {
            if (held.pile.changed) {
                draw(w, held);
            } else {
                place(w, held);
            }
        }
        for (snow::Body &b : m_world.bodies) {
            if (b.id == quint64(quintptr(w))) {
                b.box = toBox(edge);
            }
        }
        if (!m_balls.all.empty()) {
            m_balls.carried(m_world, quint64(quintptr(w)), byHand ? held.vx - before : 0, byHand ? held.vx : 0, byHand ? held.vy : 0);
        }
        hurry();
    }

    QPointF inWindow(const Window *w, const Held &held) const
    {
        return held.edge.topLeft() - w->frameGeometry().topLeft();
    }

    void place(const Window *w, Held &held)
    {
        held.item->setPosition(inWindow(w, held) - QPointF(0, held.item->above()));
    }

    void draw(Window *w, Held &held)
    {
        held.pile.changed = held.pile.urgent = false;
        held.drawn = nowMs();
        if (held.pile.highest() < 0.15f || held.pile.h.empty()) {
            held.item.reset();
            return;
        }
        if (!held.item) {
            WindowItem *parent = w->windowItem();
            held.item = std::make_unique<PileItem>(parent);
            // above the shadow of the window, below the window
            held.item->stackBefore(parent->windowContainer());
        }
        const LogicalOutput *output = w->output();
        held.item->draw(held.pile, inWindow(w, held), output ? output->scale() : 1, m_look, std::exchange(held.fresh, false));
    }

    /// The last hidden window is gone, or hidden no more: what was a part of it goes too. In the open it would show where
    /// the window was.
    void unveil()
    {
        const bool cloaked = m_world.cloak();
        if (std::exchange(m_cloaked, cloaked) && !cloaked) {
            m_balls.unveil();
            std::erase_if(m_world.crumbs, [](const snow::Crumb &c) { return c.veil; });
        }
    }

    /// what lies where, from the top of the stack
    void arrange()
    {
        for (auto &[w, held] : m_held) {
            held.live = false;
        }
        m_world.bodies.clear();
        const auto &stack = workspace()->stackingOrder();
        std::vector<const Window *> covers;
        for (auto it = stack.crbegin(); it != stack.crend(); ++it) {
            Window *w = *it;
            if (!isSolid(w)) {
                continue;
            }
            float radius = 0;
            const RectF edge = edgeOf(w, radius);
            if (edge.isEmpty()) {
                if (const auto held = m_held.find(w); held != m_held.end() && held->second.pile.highest() > 0) {
                    shedAll(w); // a taskbar that slid away
                }
                continue;
            }
            snow::Body body{quint64(quintptr(w)), toBox(edge), nullptr, w->excludeFromCapture()};
            const LogicalOutput *output = w->output();
            const double top = output ? output->geometryF().top() : 0;
            if (isFull(w)) {
                covers.push_back(w);
            } else if (edge.width() >= 40 && edge.y() - top >= 6) {
                Held &held = m_held[w];
                if (held.edge.isEmpty()) {
                    held.pile.begin(edge.width(), radius, float(m_seed++ % 97));
                    held.edge = edge;
                } else if (held.edge != edge || held.pile.radius != radius) {
                    held.pile.radius = radius;
                    const double dx = edge.x() - held.edge.x();
                    if (std::abs(edge.width() - held.edge.width()) > 0.01) {
                        const auto cut = held.pile.resize(edge.width(), dx);
                        spill(held, cut, 0, 0);
                        m_balls.resized(body.id, dx);
                    }
                    held.edge = edge;
                    held.pile.changed = held.pile.urgent = true;
                }
                held.secret = body.secret;
                held.live = true;
                body.pile = &held.pile;
            }
            m_world.bodies.push_back(body);
        }
        unveil();

        // one sky for every wallpaper
        std::vector<snow::Sky> skies;
        for (Window *w : stack) {
            if (!w->isDesktop() || w->isDeleted() || !w->windowItem() || !w->isShown()) {
                continue;
            }
            snow::Sky sky{toBox(w->frameGeometry()), true, {}};
            for (const Window *c : covers) {
                sky.open &= c->output() != w->output();
            }
            const auto at = std::ranges::find(m_skyOf, w);
            if (at != m_skyOf.end() && size_t(at - m_skyOf.begin()) < m_world.skies.size()) {
                sky.flakes = std::move(m_world.skies[at - m_skyOf.begin()].flakes);
            }
            skies.push_back(std::move(sky));
            m_nextSkyOf.push_back(w);
        }
        m_world.skies = std::move(skies);
        m_skyOf = std::exchange(m_nextSkyOf, {});
    }

    void tick()
    {
        const float dt = std::clamp(m_clock.restart() / 1000.f, 0.001f, 0.3f);
        arrange();
        // a slow tick is cut into steps the falling can bear
        for (float left = dt; left > 0; left -= 0.05f) {
            m_world.step(std::min(left, 0.05f));
        }
        m_world.drift(dt);
        bool busy = false, left = false;
        if (!m_balls.all.empty() || m_balls.holding()) {
            if (m_world.ending || !m_ballsOn) {
                left |= m_balls.melt(m_balls.biggest(m_world) * dt / 2.5f);
            }
            for (float rest = dt; rest > 0; rest -= 0.02f) {
                m_balls.step(m_world, std::min(rest, 0.02f), m_pointer.x(), m_pointer.y());
            }
            busy |= m_balls.busy();
        }
        effects->makeOpenGLContextCurrent();
        const qint64 now = nowMs();
        for (auto &[w, held] : m_held) {
            if (m_world.ending || !m_world.p.piles) {
                left |= held.pile.melt(m_world.p.pileHeight * dt / 2.5f);
                held.pile.urgent |= held.pile.changed;
            }
            busy |= held.pile.moving && held.live;
            if (held.pile.changed && held.live && (held.pile.urgent || now - held.drawn > 250)) {
                draw(w, held);
            }
        }
        busy |= left;
        showFigures();
        showFlakes();
        showCrumbs();
        for (const snow::Sky &s : m_world.skies) {
            busy |= !s.flakes.empty();
        }
        busy |= !m_world.crumbs.empty();
        if (m_world.ending && !left && !busyFlakes() && m_world.crumbs.empty()) {
            m_figures.clear();
            m_held.clear();
            m_flakes.clear();
            m_crumbs.reset();
            m_veiled.reset();
            m_glide.stop();
            m_world.bodies.clear();
            m_world.skies.clear();
            m_skyOf.clear();
            m_tick.stop();
            return;
        }
        // only piles: they grow slowly, and a slow look is enough
        const int next = busy ? 1000 / m_fps : 250;
        if (m_tick.interval() != next) {
            m_tick.start(next);
        }
    }

    bool busyFlakes() const
    {
        return std::ranges::any_of(m_world.skies, [](const snow::Sky &s) { return !s.flakes.empty(); });
    }

    void showFlakes()
    {
        // melting: the flakes in the air fade
        m_fade = m_world.ending ? std::max(0.f, m_fade - 1.f / (2.5f * m_fps)) : 1;
        for (size_t i = 0; i < m_skyOf.size(); ++i) {
            Window *w = m_skyOf[i];
            snow::Sky &sky = m_world.skies[i];
            if (m_fade <= 0) {
                sky.flakes.clear();
            }
            // no empty entries: everything in the table is used without a look
            auto it = m_flakes.find(w);
            if (it == m_flakes.end()) {
                if (sky.flakes.empty()) {
                    continue;
                }
                it = m_flakes.emplace(w, std::make_unique<SpriteItem>(w->windowItem())).first;
                it->second->setZ(1000);
                it->second->setImage(m_atlas.image);
            }
            SpriteItem *item = it->second.get();
            if (sky.flakes.empty() && item->empty()) {
                continue;
            }
            item->setSize(w->frameGeometry().size());
            item->setOpacity(m_fade);
            const double scale = w->output() ? w->output()->scale() : 1;
            std::vector<SpriteItem::Sprite> sprites;
            sprites.reserve(sky.flakes.size());
            for (const snow::Flake &f : sky.flakes) {
                if (f.y + f.size < sky.box.y || f.x + f.size < sky.box.x || f.x - f.size > sky.box.right()) {
                    continue;
                }
                sprites.push_back({RectF(f.x - f.size / 2 - sky.box.x, f.y - f.size / 2 - sky.box.y, f.size, f.size),
                                   m_atlas.from(std::min(f.sprite, m_atlas.count - 1), f.size * scale)});
            }
            item->show(std::move(sprites));
        }
    }

    void showCrumbs()
    {
        // nothing falls in front of a game or a film
        std::erase_if(m_world.crumbs, [this](const snow::Crumb &c) {
            for (const snow::Sky &s : m_world.skies) {
                if (s.box.contains(c.x, c.y)) {
                    return !s.open;
                }
            }
            return false;
        });
        showLumps(m_crumbs, false, nullptr);
        Window *w = cloak();
        if (w != m_veiledOn) {
            m_veiled.reset();
            m_veiledOn = w;
        }
        if (w && unsteady(w)) {
            bare(w);
        } else if (w) {
            showLumps(m_veiled, true, w);
        }
    }

    /// `on`: the window they are a part of; nullptr: over everything
    void showLumps(std::unique_ptr<SpriteItem> &item, bool veil, Window *on)
    {
        RectF all;
        double scale = 1;
        for (const LogicalOutput *o : workspace()->outputs()) {
            all = all.united(o->geometryF());
            scale = std::max(scale, o->scale());
        }
        if (on) { // the window grows by what is a part of it: only as far as needed
            all = {};
            for (const snow::Crumb &c : m_world.crumbs) {
                if (c.veil == veil) {
                    all = all.united(RectF(c.x - c.size, c.y - c.size, c.size * 2, c.size * 2));
                }
            }
            all = RectF(QPointF(std::floor(all.left()), std::floor(all.top())), QPointF(std::ceil(all.right()), std::ceil(all.bottom())));
        }
        std::vector<SpriteItem::Sprite> sprites;
        for (const snow::Crumb &c : m_world.crumbs) {
            if (c.veil == veil) {
                sprites.push_back({RectF(c.x - c.size / 2 - all.x(), c.y - c.size / 2 - all.y(), c.size, c.size), m_atlas.from(m_atlas.count, c.size * scale)});
            }
        }
        if (sprites.empty()) {
            if (item) {
                item->show({});
                item.reset();
            }
            return;
        }
        if (!item) {
            item = std::make_unique<SpriteItem>(on ? static_cast<Item *>(on->windowItem()) : effects->scene()->overlayItem());
            item->setZ(on ? 1000 : -1); // -1: under the pointer
            item->setImage(m_atlas.image);
        }
        item->setGeometry(on ? all.translated(-on->frameGeometry().topLeft()) : all);
        item->show(std::move(sprites));
    }

    snow::World m_world;
    snow::Balls m_balls;
    std::unordered_map<int, std::unique_ptr<FigureItem>> m_figures; // by the lowest ball
    Grab m_grab{this};
    bool m_ballsOn = true, m_freshFigures = true;
    std::optional<Qt::CursorShape> m_cursor;
    bool m_quiet = false; // the pointer is over something hidden from screen sharing
    qint64 m_dragged = 0, m_shown = 0;
    Look m_look;
    Atlas m_atlas;
    bool m_on = false, m_falling = true, m_onBattery = false, m_listening = false;
    QString m_battery;
    int m_fps = 30;
    float m_fade = 1;
    unsigned m_seed = 0;
    QTimer m_tick;
    QTimer m_glide; // while a taskbar changes its shape
    QElapsedTimer m_clock;
    QPointF m_pointer;
    std::chrono::microseconds m_pointerTime{0};
    std::unordered_map<Window *, Held> m_held; // addresses of the piles stay: bodies point at them
    std::unordered_map<Window *, std::unique_ptr<SpriteItem>> m_flakes;
    std::vector<Window *> m_skyOf, m_nextSkyOf; // the wallpaper of every sky
    std::unique_ptr<SpriteItem> m_crumbs, m_veiled;
    Window *m_veiledOn = nullptr;
    bool m_cloaked = false;
    std::map<QString, Bar> m_barShapes;
    QFileSystemWatcher m_bars;
};

bool Grab::pointerMotion(PointerMotionEvent *event)
{
    return m_snow->takeMotion(event->position, event->buttons);
}

bool Grab::pointerButton(PointerButtonEvent *event)
{
    return m_snow->takeButton(event);
}

KWIN_EFFECT_FACTORY(KvartsSnow, "metadata.json")
} // namespace KWin

#include "kvarts-snow.moc"
