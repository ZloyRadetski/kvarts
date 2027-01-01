// The desktop picture from KWin's very first frame.
//
// The login screen ends on the wallpaper, but a KWin that has just started has no windows and draws black until the
// wallpaper's window comes, half a second to two seconds later. This plugin hangs a ready picture of the wallpaper over
// everything on each monitor, and lets it fade when the desktop windows are there: on all monitors together, so that the
// desktop does not come up piece by piece.
//
// The pointer stays hidden until it is moved: a new KWin puts it in the middle, which would be a jump.
//
// A plugin and not an effect: effects are loaded one by one while frames are already being drawn, plugins before the first.
//
// The login screen uses it too (scripts/kvarts-greeter): KVARTS_CURTAIN_DIR holds the boot splash's last frame, and there
// the first window of each monitor takes over, because a login screen has no desktop windows.
//
// With <cache>/kvarts/curtain/dark (shell/kvarts/modules/Opening.qml writes it) the login screen ends in the dark instead,
// and the wallpaper's window opens out of it by itself: then black hangs here, and it goes without a fade as soon as a
// monitor has its window. <runtime>/kvarts/opening tells that window that this is a login and not a restart of the shell
// in the middle of work. Both sides follow this one file, so they never disagree. The login screen's own KWin has an empty
// cache, so it is never dark there.
//
// Reads <cache>/kvarts/curtain/<monitor>.bmp, written by shell/kvarts/modules/Wallpaper.qml in the monitor's own size
// (a picture that needs no scaling and no unpacking). Without the file nothing is hung up.
#include <compositor.h>
#include <core/output.h>
#include <cursor.h>
#include <input.h>
#include <input_event_spy.h>
#include <main.h>
#include <plugin.h>
#include <scene/imageitem.h>
#include <scene/workspacescene.h>
#include <wayland_server.h>
#include <window.h>
#include <workspace.h>

#include <QDebug>
#include <QDir>
#include <QFile>
#include <QImage>
#include <QStandardPaths>
#include <QThread>
#include <QTimer>
#include <QVariantAnimation>

#include <memory>
#include <unordered_map>
#include <unordered_set>
#include <utility>

namespace KWin
{

class Curtain : public Plugin, public InputEventSpy
{
    Q_OBJECT
public:
    Curtain()
    {
        connect(workspace(), &Workspace::windowAdded, this, &Curtain::windowAdded);
        connect(workspace(), &Workspace::outputRemoved, this, [this](LogicalOutput *o) {
            m_pictures.erase(o);
            m_ready.erase(o);
        });
        connect(workspace(), &Workspace::geometryChanged, this, &Curtain::place);
        connect(Compositor::self(), &Compositor::aboutToDestroy, this, &Curtain::end);
        m_together.setSingleShot(true);
        m_together.setInterval(TOGETHER);
        connect(&m_together, &QTimer::timeout, this, &Curtain::fade);
        // whatever happens to the wallpaper, the desktop must be reachable
        QTimer::singleShot(LONGEST, this, &Curtain::end);
        hang();
    }

    ~Curtain() override
    {
        showPointer();
        tell(false);
    }

    void pointerMotion(PointerMotionEvent *) override
    {
        // not from inside the walk over the spies
        QMetaObject::invokeMethod(this, &Curtain::showPointer, Qt::QueuedConnection);
    }

private:
    static constexpr int LONGEST = 5000;
    static constexpr int TOGETHER = 500; // how long a finished monitor waits for the others
    static constexpr int FADE = 200;
    static constexpr int WAIT = 1000; // for the boot splash's last frame

    // the wallpaper's window reads this when it starts
    void tell(bool opening)
    {
        if (!m_login.isEmpty()) {
            return;
        }
        QString dir = qEnvironmentVariable("KVARTS_RUNTIME_DIR");
        if (dir.isEmpty()) {
            dir = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QLatin1String("/kvarts");
        }
        QFile file(dir + QLatin1String("/opening"));
        if (!opening) {
            file.remove();
        } else if (!QDir().mkpath(dir) || !file.open(QIODevice::WriteOnly) || file.write("login") < 0) {
            m_dark = false;
        }
    }

    void hang()
    {
        tell(false); // left by a KWin that crashed
        if (!kwinApp()->scene() || waylandServer()->isScreenLocked()) {
            return;
        }
        const QString dir = m_login.isEmpty()
            ? QStandardPaths::writableLocation(QStandardPaths::GenericCacheLocation) + QLatin1String("/kvarts/curtain/")
            : m_login + QLatin1Char('/');
        m_dark = m_login.isEmpty() && QFile::exists(dir + QLatin1String("dark"));
        // The splash's frame is saved while this KWin starts. KWin must not draw before that: there would be black instead
        // of the splash, and the frame would be read from a monitor that shows KWin's own picture.
        for (int waited = 0; !m_login.isEmpty() && waited < WAIT && !QFile::exists(dir + QLatin1String("done")); waited += 5) {
            QThread::msleep(5);
        }
        if (m_dark) {
            tell(true);
        }
        for (LogicalOutput *o : workspace()->outputs()) {
            const QString path = dir + o->name() + QLatin1String(".bmp");
            QImage picture;
            if (m_dark) {
                if (!QFile::exists(path)) {
                    continue;
                }
                picture = QImage(1, 1, QImage::Format_RGBA8888_Premultiplied);
                picture.fill(Qt::black);
            } else {
                picture = QImage(path);
                if (picture.isNull()) {
                    continue;
                }
                if (picture.format() != QImage::Format_RGBA8888_Premultiplied) {
                    picture = picture.convertToFormat(QImage::Format_RGBA8888_Premultiplied);
                }
            }
            auto item = std::make_unique<ImageItem>(kwinApp()->scene()->overlayItem());
            item->setImage(picture);
            item->setZ(1000);
            m_pictures[o] = std::move(item);
        }
        place();
        qInfo() << "kvarts-curtain: up on" << m_pictures.size() << "monitors" << (m_dark ? "(dark)" : "");
        if (!m_pictures.empty() && input()) {
            Cursors::self()->hideCursor();
            input()->installInputEventSpy(this);
            m_pointerHidden = true;
        }
    }

    void showPointer()
    {
        if (!m_pointerHidden) {
            return;
        }
        m_pointerHidden = false;
        if (input()) {
            input()->uninstallInputEventSpy(this);
        }
        if (Cursors::self()) {
            Cursors::self()->showCursor();
        }
    }

    void place()
    {
        for (auto &[output, item] : m_pictures) {
            item->setGeometry(output->geometryF());
        }
    }

    void windowAdded(Window *w)
    {
        if (m_login.isEmpty() && !w->isDesktop()) {
            return;
        }
        // the wallpaper's window comes with its picture already drawn
        if (!m_pictures.contains(w->output())) {
            return;
        }
        if (m_dark) {
            // its window is as black as this
            m_pictures.erase(w->output());
            qInfo() << "kvarts-curtain: down, monitors left:" << m_pictures.size();
            return;
        }
        m_ready.insert(w->output());
        for (const auto &[output, item] : m_pictures) {
            if (!m_ready.contains(output)) {
                if (!m_together.isActive()) {
                    m_together.start();
                }
                return;
            }
        }
        fade();
    }

    // the monitors whose desktop is there; one that comes later fades on its own
    void fade()
    {
        m_together.stop();
        for (LogicalOutput *o : std::exchange(m_ready, {})) {
            if (!m_pictures.contains(o)) {
                continue;
            }
            auto run = new QVariantAnimation(this);
            run->setDuration(FADE);
            run->setStartValue(1.0);
            run->setEndValue(0.0);
            run->setEasingCurve(QEasingCurve::InOutQuad);
            connect(run, &QVariantAnimation::valueChanged, this, [this, o](const QVariant &v) {
                if (auto it = m_pictures.find(o); it != m_pictures.end()) {
                    it->second->setOpacity(v.toReal());
                }
            });
            connect(run, &QVariantAnimation::finished, this, [this, o] {
                if (m_pictures.erase(o)) {
                    qInfo() << "kvarts-curtain: down, monitors left:" << m_pictures.size();
                }
            });
            run->start(QAbstractAnimation::DeleteWhenStopped);
        }
    }

    void end()
    {
        m_together.stop();
        m_pictures.clear();
        showPointer();
        tell(false);
    }

    const QString m_login = qEnvironmentVariable("KVARTS_CURTAIN_DIR");
    bool m_dark = false;
    bool m_pointerHidden = false;
    QTimer m_together;
    std::unordered_set<LogicalOutput *> m_ready;
    std::unordered_map<LogicalOutput *, std::unique_ptr<ImageItem>> m_pictures;
};

class CurtainFactory : public PluginFactory
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID PluginFactory_iid FILE "metadata.json")
    Q_INTERFACES(KWin::PluginFactory)
public:
    std::unique_ptr<Plugin> create() const override
    {
        return std::make_unique<Curtain>();
    }
};

} // namespace KWin

#include "kvarts-curtain.moc"
