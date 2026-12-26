// Shaking the pointer while something is dragged calls the shelf (packages/shelves). Only the compositor sees the
// pointer during a drag: the program being dragged over gets it, nobody else.
//
// It looks at the pointer only while a drag lasts, and says one thing: org.kvarts.Wm.Shaken(x, y, output). What is
// dragged is not looked at.
// Options: kwinrc [Effect-kvartsshake] Enabled, Turns (settings/46-shelf.toml).
#include <core/output.h>
#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <input.h>
#include <input_event.h>
#include <input_event_spy.h>
#include <wayland/seat.h>
#include <wayland_server.h>
#include <workspace.h>

#include <KConfigGroup>
#include <KPluginFactory>
#include <KSharedConfig>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <algorithm>
#include <chrono>
#include <cmath>
#include <deque>

namespace KWin
{
using namespace std::chrono_literals;

class KvartsShake : public Effect, public InputEventSpy
{
    Q_OBJECT
public:
    KvartsShake()
    {
        reconfigure(ReconfigureAll);
        connect(waylandServer()->seat(), &SeatInterface::dragStarted, this, &KvartsShake::begin);
        connect(waylandServer()->seat(), &SeatInterface::dragEnded, this, &KvartsShake::end);
    }

    ~KvartsShake() override
    {
        end();
    }

    void reconfigure(ReconfigureFlags) override
    {
        auto config = KSharedConfig::openConfig(QStringLiteral("kwinrc"));
        config->reparseConfiguration();
        const KConfigGroup group = config->group(QStringLiteral("Effect-kvartsshake"));
        m_enabled = group.readEntry("Enabled", true);
        m_turns = std::clamp(group.readEntry("Turns", 4), 2, 10);
        if (!m_enabled) {
            end();
        }
    }

    bool isActive() const override
    {
        return false; // it draws nothing
    }

    void pointerMotion(PointerMotionEvent *event) override
    {
        const QPointF at = event->position;
        const double step = at.x() - m_extreme.x();
        // a turn: the pointer came back far enough from the farthest point of the way it was going
        if (m_direction == 0) {
            if (std::abs(step) >= s_leg) {
                m_direction = step > 0 ? 1 : -1;
                m_extreme = at;
            }
            return;
        }
        if (step * m_direction >= 0) {
            m_extreme = at;
            return;
        }
        if (std::abs(step) < s_leg) {
            return;
        }
        m_direction = -m_direction;
        m_extreme = at;
        m_seen.push_back(event->timestamp);
        while (!m_seen.empty() && event->timestamp - m_seen.front() > s_within) {
            m_seen.pop_front();
        }
        if (int(m_seen.size()) >= m_turns) {
            m_seen.clear();
            tell(at);
        }
    }

private:
    static constexpr double s_leg = 40; // logical pixels: a shaking hand is less, a shake is more
    static constexpr std::chrono::microseconds s_within = 900ms;

    void begin()
    {
        if (!m_enabled || m_watching || !waylandServer()->seat()->isDragPointer()) {
            return;
        }
        m_watching = true;
        m_direction = 0;
        m_extreme = input()->globalPointer();
        m_seen.clear();
        input()->installInputEventSpy(this);
    }

    void end()
    {
        if (m_watching) {
            m_watching = false;
            input()->uninstallInputEventSpy(this);
        }
    }

    static void tell(const QPointF &at)
    {
        const LogicalOutput *output = workspace()->outputAt(at);
        if (!output) {
            return;
        }
        // the shelf counts from the corner of its screen, KWin from the corner of the whole desktop
        const QPointF local = at - QPointF(output->geometry().topLeft());
        QDBusMessage call = QDBusMessage::createMethodCall(QStringLiteral("org.kvarts.Wm"), QStringLiteral("/org/kvarts/Wm"),
                                                           QStringLiteral("org.kvarts.Wm"), QStringLiteral("Shaken"));
        call.setAutoStartService(false);
        call << local.x() << local.y() << output->name();
        QDBusConnection::sessionBus().asyncCall(call);
    }

    bool m_enabled = true;
    bool m_watching = false;
    int m_turns = 4;
    int m_direction = 0;
    QPointF m_extreme;
    std::deque<std::chrono::microseconds> m_seen;
};

KWIN_EFFECT_FACTORY(KvartsShake, "metadata.json")
}
#include "kvarts-shake.moc"
