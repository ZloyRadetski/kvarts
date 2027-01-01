// A window hidden from screen sharing can leave a black or a blurred shape instead of nothing.
//
// KWin itself keeps the window out of every share, recording and screenshot (Window::excludeFromCapture), and that is
// never switched off here: this effect only paints a shape where the window would have been. Without the effect, without
// its file or when anything fails, the window is simply absent.
//
// The blurred shape is not a filter over the window: it is made of a few average colours, one per CELL × CELL points,
// taken at most once a second. What the picture does not contain cannot be sharpened back.
//
// Reads $KVARTS_RUNTIME_DIR/veil.json (written by kvarts-wmd): the first match wins, "absent" is the default
//   { "look": "absent|black|blur", "apps": { "<class or desktop id, lower case>": look }, "windows": { "<id>": look } }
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
#include <scene/borderradius.h>
#include <scene/itemrenderer.h>
#include <scene/scene.h>
#include <scene/windowitem.h>
#include <scene/workspacescene.h>
#include <window.h>
#include <workspace.h>

#include <KPluginFactory>
#include <QFile>
#include <QHash>
#include <QJsonDocument>
#include <QJsonObject>
#include <QStandardPaths>
#include <QTimer>
#include <QUuid>

#include <algorithm>
#include <chrono>
#include <cmath>
#include <memory>
#include <unordered_map>
#include <unordered_set>
#include <vector>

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
        for (Window *w : workspace()->windows()) {
            watch(w);
        }
    }

    ~KvartsVeil() override
    {
        effects->makeOpenGLContextCurrent();
        m_blurred.clear();
        m_black.reset();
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
        effects->addRepaintFull();
    }

    void prePaintScreen(ScreenPrePaintData &data) override
    {
        m_veils.clear();
        m_order.clear();
        m_next = 0;
        // a picture for somebody else: no monitor behind the view
        auto *view = data.view && !data.view->backendOutput() ? qobject_cast<SceneView *>(data.view) : nullptr;
        if (view && !(m_look == Absent && m_apps.isEmpty() && m_windows.isEmpty())) {
            collect(view, data.paint);
        }
        effects->prePaintScreen(data);
        if (data.mask & (PAINT_SCREEN_TRANSFORMED | PAINT_SCREEN_WITH_TRANSFORMED_WINDOWS)) {
            m_veils.clear(); // the windows are not where they say they are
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
    using Clock = std::chrono::steady_clock;
    static constexpr auto EVERY = std::chrono::milliseconds(1000);
    static constexpr double CELL = 48; // logical points; a line of text is 15 to 20 high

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
        quint64 serial;
        bool operator==(const Veil &o) const { return window == o.window && look == o.look && rect == o.rect && serial == o.serial; }
    };

    static Look look(const QJsonValue &v)
    {
        const QString s = v.toString();
        return s == QLatin1String("black") ? Black : s == QLatin1String("blur") ? Blur : Absent;
    }

    void loadConfig()
    {
        m_look = Absent;
        m_apps.clear();
        m_windows.clear();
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
            forget(w);
        });
    }

    void forget(Window *w)
    {
        if (!w->excludeFromCapture() || w->isDeleted()) {
            m_hidden.erase(w);
        }
        if (m_blurred.contains(w)) {
            effects->makeOpenGLContextCurrent();
            m_blurred.erase(w);
        }
    }

    /// finds the hidden windows of this picture and asks for a repaint where they were and where they are now
    void collect(SceneView *view, Region &paint)
    {
        m_view = view;
        if (effects->activeFullScreenEffect()) {
            return; // an overview shows windows elsewhere: nothing there instead of a shape in a wrong place
        }
        const RectF area = view->viewport();
        size_t n = 0;
        for (Item *item : effects->scene()->containerItem()->sortedChildItems()) {
            auto *wi = static_cast<WindowItem *>(item);
            Window *w = wi->window();
            m_order[w] = ++n;
            if (!w->excludeFromCapture() || !wi->isVisible() || !w->frameGeometry().intersects(area)) {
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
                m_veils.push_back({w, l, n, w->frameGeometry(), serial});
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
                    paint |= v.rect.roundedOut();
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
            const bool ok = renderer->renderItem(target, viewport, w->windowItem(), Scene::PAINT_WINDOW_TRANSFORMED, Region::infinite(), WindowPaintData{}, {}, {});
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
                        view->addDeviceRepaint(view->mapToDeviceCoordinatesAligned(v.rect));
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
        const Region clip = viewport.transform().map(m_region & viewport.mapToDeviceCoordinatesAligned(v.rect) & target.transformedRect(), target.transformedSize());
        if (!texture || rect.isEmpty() || clip.isEmpty()) {
            return;
        }
        QMatrix4x4 mvp = viewport.projectionMatrix();
        mvp.translate(rect.x(), rect.y());
        ShaderBinder binder(ShaderTrait::MapTexture | ShaderTrait::RoundedCorners | ShaderTrait::TransformColorspace);
        GLShader *shader = binder.shader();
        const float w = rect.width() / 2.f, h = rect.height() / 2.f;
        shader->setUniform(GLShader::Mat4Uniform::ModelViewProjectionMatrix, mvp);
        shader->setUniform(GLShader::Vec4Uniform::Box, QVector4D(w, h, w, h));
        shader->setUniform(GLShader::Vec4Uniform::CornerRadius, v.window->borderRadius().scaled(viewport.scale()).toVector());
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
    quint64 m_serial = 0;
    QTimer m_refresh;
};

KWIN_EFFECT_FACTORY(KvartsVeil, "metadata.json")
} // namespace KWin

#include "kvarts-veil.moc"
