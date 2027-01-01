// Mouse buttons and the wheel as shortcuts: "Super/Alt + button" runs any action of KGlobalAccel, and a window
// action goes to the window under the cursor. KWin's own window bindings could do three buttons and a few actions,
// and closed the panel and the wallpaper too.
//
// The same for keys with Super: KWin's window actions only know the active window, so for each of them there is a
// second action "Pointer <name>" here, and kvarts-wmd gives the Super keys to that one.
//
// "Window Quick Tile <side>" is a step of ours, not KWin's: where the window goes depends on where it stands (Up twice
// = the whole screen), see step(). The zones, their gaps and the shared border are KWin's quick tiles, the same that
// dragging a window to a screen edge uses. Options: kwinrc [Effect-kvartsmouse] (settings/66-windows.toml).
//
// A window of the shell on a layer (the shelf) is not KWin's to move: KWin refuses, and the click is already taken.
// So the shell is told what was asked for, "move", "resize" or "close", and when the button is let go, and does it
// itself (WindowDrag.qml). Any other window action passes it by; it must not fall through to the active window.
//
// $XDG_RUNTIME_DIR/kvarts/mousebinds (written by kvarts-wmd): "Meta+Mouse4<TAB>component<TAB>action" per line.
// While .../kvarts/recording is fresh nothing is bound, so that the settings window gets the click.
// .../kvarts/mouse-used (written here): the device clicked with last, "event12", read by kvarts-config (mice.rs).
#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <core/inputdevice.h>
#include <core/output.h>
#include <input.h>
#include <input_event.h>
#include <input_event_spy.h>
#include <options.h>
#include <outline.h>
#include <window.h>
#include <workspace.h>

#include <KConfigGroup>
#include <KGlobalAccel>
#include <KPluginFactory>
#include <KSharedConfig>
#include <QAction>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QDateTime>
#include <QElapsedTimer>
#include <QGuiApplication>
#include <QPointer>
#include <QFile>
#include <QFileInfo>
#include <QStandardPaths>
#include <QStyleHints>
#include <QTimer>
#include <algorithm>
#include <memory>
#include <vector>

namespace KWin
{
class KvartsMouse : public Effect, public InputEventSpy
{
    Q_OBJECT
public:
    KvartsMouse()
    {
        m_retry.setSingleShot(true);
        connect(&m_retry, &QTimer::timeout, this, &KvartsMouse::load);
        for (const char *name : {"Window Above Other Windows", "Window Below Other Windows", "Window Raise", "Window Lower",
                                 "Toggle Window Raise/Lower", "Increase Opacity", "Decrease Opacity", "Window Close",
                                 "Window Maximize", "Window Restore", "Window Minimize", "Window Fullscreen", "Window Operations Menu",
                                 "Window Quick Tile Left", "Window Quick Tile Right", "Window Quick Tile Top",
                                 "Window Quick Tile Bottom", "Window to Next Screen", "Window to Previous Screen",
                                 "Window One Desktop to the Left", "Window One Desktop to the Right",
                                 "Window One Desktop Up", "Window One Desktop Down"}) {
            addPointerAction(QString::fromLatin1(name));
        }
        m_flash.setSingleShot(true);
        connect(&m_flash, &QTimer::timeout, this, [] { workspace()->outline()->hide(); });
        const auto windows = workspace()->windows();
        for (Window *w : windows) {
            watch(w);
        }
        connect(workspace(), &Workspace::windowAdded, this, &KvartsMouse::watch);
        input()->installInputEventSpy(this);
        readOptions();
        load();
    }

    ~KvartsMouse() override
    {
        endSurfaceDrag();
        if (m_flash.isActive()) {
            workspace()->outline()->hide();
        }
    }

    /// KWin's default is true, and one such effect keeps every full-screen game and video from going straight to the
    /// screen; nothing is painted over a screen here
    bool blocksDirectScanout() const override
    {
        return false;
    }

    bool isActive() const override
    {
        return false;
    }

    void reconfigure(ReconfigureFlags) override
    {
        readOptions();
        load();
    }

    void pointerButton(PointerButtonEvent *event) override
    {
        if (event->state == PointerButtonState::Released) {
            endSurfaceDrag();
        } else if (event->device && event->device != m_lastDevice) {
            m_lastDevice = event->device;
            noteMouse(event->device->sysPath().section(QLatin1Char('/'), -1));
        }
    }

private Q_SLOTS:
    // KWin makes the quick tiles of a screen and desktop with halves and no gap, and goes back to halves when the last
    // window leaves them, so this runs before every use and after a window left.
    void prepareTiles()
    {
        const auto outputs = workspace()->outputs();
        for (LogicalOutput *output : outputs) {
            for (QObject *root : quickRoots(output)) {
                root->setProperty("padding", m_gap);
                const QObjectList tiles = root->children();
                bool empty = true;
                for (QObject *tile : tiles) {
                    connect(tile, SIGNAL(windowRemoved(KWin::Window *)), this, SLOT(prepareTiles()), Qt::UniqueConnection);
                    empty = empty && tile->property("windows").value<QList<KWin::Window *>>().isEmpty();
                }
                if (empty) { // otherwise the user may have dragged the border
                    setSplit(root, true, m_split);
                }
            }
        }
    }

private:
    enum class Repeat {
        Maximize, // Up: the whole screen; to the sides: the next screen
        Size, // 1/2, 2/3, 1/3 of the screen
        Nothing,
    };

    // which mouse is in the user's hand: the Mouse page of the settings opens on it
    void noteMouse(const QString &node)
    {
        if (node.isEmpty() || node == m_mouse) {
            return;
        }
        QFile file(QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QStringLiteral("/kvarts/mouse-used"));
        if (file.open(QIODevice::WriteOnly) && file.write(node.toUtf8()) > 0) {
            m_mouse = node;
        }
    }

    void readOptions()
    {
        auto config = KSharedConfig::openConfig(QStringLiteral("kwinrc"));
        config->reparseConfiguration();
        const KConfigGroup group = config->group(QStringLiteral("Effect-kvartsmouse"));
        const QString repeat = group.readEntry("SnapRepeat", QStringLiteral("maximize"));
        m_repeat = repeat == QLatin1String("size") ? Repeat::Size : repeat == QLatin1String("none") ? Repeat::Nothing : Repeat::Maximize;
        m_minimize = group.readEntry("SnapMinimize", true);
        m_preview = group.readEntry("SnapKeyPreview", true);
        m_gap = std::clamp(group.readEntry("SnapGap", 0.0), 0.0, 64.0);
        m_split = std::clamp(group.readEntry("SnapSplit", 50.0), 25.0, 75.0) / 100.0;
        prepareTiles();
    }

    void watch(Window *w)
    {
        connect(w, &Window::interactiveMoveResizeStarted, this, [this] {
            if (m_flash.isActive()) { // the preview now belongs to the drag
                m_flash.stop();
                workspace()->outline()->hide();
            }
            prepareTiles();
        });
    }

    // KWin installs no headers for its tiles; they are QObjects, and what is needed here are properties for scripts.
    static QObjectList quickRoots(LogicalOutput *output)
    {
        QObjectList roots;
        if (auto *manager = reinterpret_cast<QObject *>(workspace()->tileManager(output))) {
            const QObjectList children = manager->children();
            for (QObject *child : children) {
                if (child->inherits("KWin::QuickRootTile")) {
                    roots << child;
                }
            }
        }
        return roots;
    }

    // One tile is told, KWin moves the others (and their windows) along. In KWin's order the first is the left half,
    // the third the top half.
    static void setSplit(QObject *root, bool horizontal, qreal share)
    {
        const QObjectList tiles = root->children();
        if (tiles.size() < 8) {
            return;
        }
        tiles[horizontal ? 0 : 2]->setProperty("relativeGeometry", QVariant::fromValue(horizontal ? RectF(0, 0, share, 1) : RectF(0, 0, 1, share)));
    }

    // the share of the screen the window's zone has along the axis: 1/2 -> 2/3 -> 1/3
    static void nextSize(Window *w, bool horizontal)
    {
        QObject *tile = w->property("tile").value<QObject *>();
        if (!tile || !tile->parent()) {
            return;
        }
        const RectF at = tile->property("relativeGeometry").value<RectF>();
        const qreal now = horizontal ? at.width() : at.height();
        const qreal next = now < 0.42 ? 0.5 : now < 0.6 ? 2.0 / 3 : 1.0 / 3;
        const bool first = (horizontal ? at.x() : at.y()) < 0.01;
        setSplit(tile->parent(), horizontal, first ? next : 1 - next);
    }

    // KWin takes a snapped window to the next screen but leaves the place it goes back to on the old one: the next
    // press would throw the window back there. The place moves along, same spot on the new screen.
    static void restoreHere(Window *w)
    {
        if (w->requestedQuickTileMode() == QuickTileMode(QuickTileFlag::None) && w->requestedMaximizeMode() == MaximizeRestore) {
            return; // floating: it is where it is
        }
        RectF back = w->geometryRestore();
        LogicalOutput *now = workspace()->outputAt(w->moveResizeGeometry().center());
        LogicalOutput *then = workspace()->outputAt(back.center());
        if (!back.isValid() || !now || !then || now == then) {
            return;
        }
        const RectF from = workspace()->clientArea(PlacementArea, w, then);
        const RectF to = workspace()->clientArea(PlacementArea, w, now);
        const qreal width = std::min(back.width(), to.width());
        const qreal height = std::min(back.height(), to.height());
        const qreal x = std::clamp(to.x() + back.x() - from.x(), to.x(), to.x() + to.width() - width);
        const qreal y = std::clamp(to.y() + back.y() - from.y(), to.y(), to.y() + to.height() - height);
        w->setGeometryRestore(RectF(x, y, width, height));
    }

    // One press of an arrow. The window moves at once and the next press goes on from there: nothing waits for a
    // second press.
    void step(Window *w, QuickTileMode side)
    {
        if (w->isFullScreen() || !w->isResizable()) {
            return;
        }
        prepareTiles();
        restoreHere(w); // it may have come here another way
        const RectF from = w->frameGeometry();
        const bool maximized = w->requestedMaximizeMode() == MaximizeFull;
        QuickTileMode at = w->requestedQuickTileMode();
        if (at & QuickTileFlag::Custom) {
            at = QuickTileFlag::None;
        }
        const bool horizontal = bool(side & QuickTileFlag::Horizontal);
        const QuickTileMode axis = horizontal ? QuickTileFlag::Horizontal : QuickTileFlag::Vertical;
        const bool up = side == QuickTileMode(QuickTileFlag::Top);
        const bool down = side == QuickTileMode(QuickTileFlag::Bottom);
        const QuickTileMode across = at & ~axis;
        const auto tile = [w](QuickTileMode mode) {
            // between two zones the first may be left empty, and KWin forgets the chosen sizes: they are put back
            QObject *old = w->property("tile").value<QObject *>();
            const QPointer<QObject> root = old && w->requestedQuickTileMode() != QuickTileMode(QuickTileFlag::None) ? old->parent() : nullptr;
            const auto share = [&root](bool horizontal) {
                const QObjectList tiles = root->children();
                const RectF first = tiles.size() < 8 ? RectF(0, 0, 0.5, 0.5) : tiles[horizontal ? 0 : 2]->property("relativeGeometry").value<RectF>();
                return horizontal ? first.width() : first.height();
            };
            const qreal width = root ? share(true) : 0;
            const qreal height = root ? share(false) : 0;
            w->setQuickTileMode(mode, w->moveResizeGeometry().center());
            if (root && mode != QuickTileMode(QuickTileFlag::None)) {
                setSplit(root, true, width);
                setSplit(root, false, height);
            }
        };

        if (maximized) {
            if (up) {
                return;
            }
            if (down) {
                w->maximize(MaximizeRestore);
                return;
            }
            tile(side);
        } else if (at & side) { // already on this side
            if (down) {
                if (m_minimize && w->isMinimizable()) {
                    w->setMinimized(true);
                }
                return;
            }
            if (m_repeat == Repeat::Nothing) {
                return;
            }
            if (m_repeat == Repeat::Size) {
                nextSize(w, horizontal);
            } else if (up) {
                w->maximize(MaximizeFull);
            } else {
                w->handleQuickTileShortcut(side); // KWin's own way to the next screen
                restoreHere(w);
            }
        } else if (at & axis) { // on the opposite side
            if (across == QuickTileMode(QuickTileFlag::None)) {
                tile(QuickTileFlag::None); // a half: back to where it was
                return;
            }
            tile(horizontal ? across | side : across); // a quarter: over to the other edge, or half the screen
        } else {
            tile(at | side);
        }
        flash(w, from);
    }

    // the same preview as for dragging, for a moment, while the window is on its way
    void flash(Window *w, const RectF &from)
    {
        const RectF to = w->moveResizeGeometry();
        const int time = int(260 * effects->animationTimeFactor());
        if (!m_preview || time <= 0 || to == from) {
            return;
        }
        workspace()->outline()->hide(); // a second press starts it anew
        workspace()->outline()->show(to.toRect(), from.toRect());
        m_flash.start(time);
    }

    void addPointerAction(const QString &name)
    {
        auto *action = new QAction(this);
        action->setObjectName(QStringLiteral("Pointer ") + name);
        action->setText(QStringLiteral("Kvarts: ") + name + QStringLiteral(" (under the pointer)"));
        action->setProperty("componentName", QStringLiteral("kwin"));
        action->setAutoRepeat(!name.startsWith(QLatin1String("Window Quick Tile"))); // holding an arrow is one step
        connect(action, &QAction::triggered, this, [this, name] {
            run(QStringLiteral("kwin"), name, false, false);
        });
        KGlobalAccel::self()->setShortcut(action, {}); // no keys of its own: the saved ones are loaded
    }

    // A window that was tiled or moved away from the resting pointer stays the target while it is the active one
    // (Left, then Up = a quarter), however long the user takes.
    Window *target(const QPointF &pos, bool sticky)
    {
        if (sticky && m_last && pos == m_lastPos && !m_last->isMinimized() && m_last == workspace()->activeWindow()) {
            return m_last;
        }
        // never the panel, the wallpaper or a popup of the shell
        Window *w = input()->findToplevel(pos);
        return w && (w->isNormalWindow() || w->isDialog() || w->isUtility()) ? w : nullptr;
    }

    void load()
    {
        m_actions.clear(); // KWin forgets a shortcut when its action goes away
        const QString dir = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation) + QStringLiteral("/kvarts/");
        const QFileInfo recording(dir + QStringLiteral("recording"));
        if (recording.exists() && recording.lastModified().secsTo(QDateTime::currentDateTime()) < 11) {
            m_retry.start(12000); // the settings window died while recording: come back anyway
            return;
        }
        QFile file(dir + QStringLiteral("mousebinds"));
        if (!file.open(QIODevice::ReadOnly)) {
            return;
        }
        const QStringList lines = QString::fromUtf8(file.readAll()).split(QLatin1Char('\n'), Qt::SkipEmptyParts);
        for (const QString &line : lines) {
            const QStringList part = line.split(QLatin1Char('\t'));
            if (part.size() == 3) {
                bind(part[0], part[1], part[2]);
            }
        }
    }

    void bind(const QString &trigger, const QString &component, const QString &name)
    {
        QStringList keys = trigger.split(QLatin1Char('+'));
        const QString button = keys.takeLast();
        Qt::KeyboardModifiers mods;
        for (const QString &k : std::as_const(keys)) {
            if (k == QLatin1String("Meta")) {
                mods |= Qt::MetaModifier;
            } else if (k == QLatin1String("Alt")) {
                mods |= Qt::AltModifier;
            } else if (k == QLatin1String("Ctrl")) {
                mods |= Qt::ControlModifier;
            } else if (k == QLatin1String("Shift")) {
                mods |= Qt::ShiftModifier;
            }
        }
        if (!(mods & (Qt::MetaModifier | Qt::AltModifier))) {
            return; // a bare button would be taken from every program
        }
        auto action = std::make_unique<QAction>();
        const bool wheelUp = button == QLatin1String("WheelUp");
        const bool wheel = wheelUp || button == QLatin1String("WheelDown");
        connect(action.get(), &QAction::triggered, this, [this, component, name, wheel, wheelUp] {
            run(component, name, wheel, wheelUp);
        });
        if (wheel) {
            effects->registerAxisShortcut(mods, wheelUp ? PointerAxisUp : PointerAxisDown, action.get());
        } else {
            const Qt::MouseButton b = button == QLatin1String("LMB") ? Qt::LeftButton
                : button == QLatin1String("MMB")                     ? Qt::MiddleButton
                : button == QLatin1String("RMB")                     ? Qt::RightButton
                : button == QLatin1String("Mouse4")                  ? Qt::BackButton
                : button == QLatin1String("Mouse5")                  ? Qt::ForwardButton
                                                                     : Qt::NoButton;
            if (b == Qt::NoButton) {
                return;
            }
            effects->registerPointerShortcut(mods, b, action.get());
        }
        m_actions.push_back(std::move(action));
    }

    static bool isSurface(const Window *w)
    {
        return w->inherits("KWin::LayerShellV1Window");
    }

    // the place is counted from the corner of the screen, as the shell counts it
    void tellSurface(const QString &act, const QPointF &pos)
    {
        LogicalOutput *output = workspace()->outputAt(pos);
        if (!output) {
            return;
        }
        const QPointF at = pos - QPointF(output->geometry().topLeft());
        QDBusMessage call = QDBusMessage::createMethodCall(QStringLiteral("org.kvarts.Wm"), QStringLiteral("/org/kvarts/Wm"),
                                                           QStringLiteral("org.kvarts.Wm"), QStringLiteral("Surface"));
        call << m_surfaceSerial << act << at.x() << at.y() << output->name();
        QDBusConnection::sessionBus().asyncCall(call);
    }

    void endSurfaceDrag()
    {
        if (m_surfaceDrag) {
            m_surfaceDrag = false;
            tellSurface(QStringLiteral("end"), effects->cursorPos());
        }
    }

    // the drag button pressed again on a window that has not moved since the first press: a double click
    bool twice(Window *w)
    {
        const bool again = m_clicked == w && m_sinceClick.elapsed() <= QGuiApplication::styleHints()->mouseDoubleClickInterval()
            && w->frameGeometry() == m_clickedAt;
        m_clicked = again ? nullptr : w;
        m_clickedAt = w->frameGeometry();
        m_sinceClick.start();
        return again;
    }

    void run(const QString &component, const QString &name, bool wheel, bool wheelUp)
    {
        const QPointF pos = effects->cursorPos();
        const bool drag = component == QLatin1String("mouse");
        const bool onWindow = drag
            || (component == QLatin1String("kwin") && (name.startsWith(QLatin1String("Window ")) || name.endsWith(QLatin1String("Opacity")) || name == QLatin1String("Toggle Window Raise/Lower")));
        if (onWindow) {
            // Never trigger maximize/tile/fullscreen or a nested drag while an interactive move/resize
            // is in progress: combining a wobbly resize with KWin's maximize animation
            // causes severe visual glitches.
            if (workspace()->moveResizeWindow() != nullptr) {
                return;
            }
            const bool moves = name.startsWith(QLatin1String("Window Quick Tile")) || name == QLatin1String("Window Maximize")
                || name == QLatin1String("Window Restore") || name.startsWith(QLatin1String("Window to ")) || name.startsWith(QLatin1String("Window One "));
            Window *w = target(pos, moves);
            // the wallpaper's window is never moved itself, but it holds the desktop widgets, which the shell moves
            if (!w && drag) {
                Window *under = input()->findToplevel(pos);
                if (under && under->isDesktop() && isSurface(under)) {
                    w = under;
                }
            }
            m_last = moves ? w : nullptr;
            m_lastPos = pos;
            if (!w) {
                return;
            }
            if (isSurface(w)) {
                if (!drag && name != QLatin1String("Window Close")) {
                    return;
                }
                endSurfaceDrag();
                ++m_surfaceSerial;
                tellSurface(!drag ? QStringLiteral("close") : w->isDesktop() ? QStringLiteral("desktop-") + name : name, pos);
                m_surfaceDrag = drag;
                return;
            }
            if (drag) {
                const bool resize = name == QLatin1String("resize");
                if (resize) {
                    workspace()->activateWindow(w, true); // KWin raises a window for a move, not for this resize
                } else if (twice(w) && w->isMaximizable()) {
                    workspace()->activateWindow(w, true);
                    w->maximize(w->maximizeMode() == MaximizeFull ? MaximizeRestore : MaximizeFull);
                    return;
                }
                w->performMousePressCommand(resize ? Options::MouseUnrestrictedResize : Options::MouseUnrestrictedMove, pos);
                return;
            }
            workspace()->activateWindow(w, true); // KWin's window actions work on the active window
            if (wheel && name == QLatin1String("Window Maximize")) {
                w->maximize(wheelUp ? MaximizeFull : MaximizeRestore); // up maximizes, down restores
                return;
            }
            for (const auto &[action, side] : {std::pair{"Window Quick Tile Left", QuickTileFlag::Left}, {"Window Quick Tile Right", QuickTileFlag::Right},
                                               {"Window Quick Tile Top", QuickTileFlag::Top}, {"Window Quick Tile Bottom", QuickTileFlag::Bottom}}) {
                if (name == QLatin1String(action)) {
                    step(w, side);
                    return;
                }
            }
        }
        QDBusMessage call = QDBusMessage::createMethodCall(QStringLiteral("org.kde.kglobalaccel"), QStringLiteral("/component/") + component,
                                                           QStringLiteral("org.kde.kglobalaccel.Component"), QStringLiteral("invokeShortcut"));
        call << name;
        QDBusConnection::sessionBus().asyncCall(call); // never blocking: kglobalaccel lives in this process
    }

    std::vector<std::unique_ptr<QAction>> m_actions;
    const InputDevice *m_lastDevice = nullptr;
    QString m_mouse; // the content of mouse-used
    QTimer m_retry;
    QPointer<Window> m_last;
    QPointF m_lastPos;
    QPointer<Window> m_clicked;
    QElapsedTimer m_sinceClick;
    RectF m_clickedAt;
    bool m_surfaceDrag = false;
    uint m_surfaceSerial = 0; // the messages of one press; they may arrive in another order
    QTimer m_flash; // while it runs the preview is ours
    Repeat m_repeat = Repeat::Maximize;
    bool m_minimize = true;
    bool m_preview = true;
    qreal m_gap = 0;
    qreal m_split = 0.5;
};

KWIN_EFFECT_FACTORY(KvartsMouse, "metadata.json")
}
#include "kvarts-mouse.moc"
