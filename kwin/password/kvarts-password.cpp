// While a password is asked for, and on the lock screen: the English layout and no Caps Lock; afterwards both are as
// they were.
//
// D-Bus, on KWin's own name: org.kde.KWin /org/kvarts/PasswordKeyboard org.kvarts.PasswordKeyboard.Hold(b). The lock
// screen is KWin's own business and needs no call. Several
// programs may hold it; the keyboard goes back when the last one lets go or leaves the bus (a crash). It is in KWin
// because only the compositor can take Caps Lock off without a virtual keyboard device (/dev/uinput).
// Option: kwinrc [Effect-kvartspassword] Enabled (settings/42-polkit.toml).
#include <effect/effect.h>
#include <effect/effecthandler.h>
#include <input.h>
#include <keyboard_input.h>
#include <xkb.h>

#include <KConfigGroup>
#include <KPluginFactory>
#include <KSharedConfig>
#include <QDBusConnection>
#include <QDBusContext>
#include <QDBusMessage>
#include <QDBusPendingCall>
#include <QDBusServiceWatcher>
#include <QSet>
#include <optional>

namespace KWin
{
class KvartsPassword : public Effect, protected QDBusContext
{
    Q_OBJECT
    Q_CLASSINFO("D-Bus Interface", "org.kvarts.PasswordKeyboard")
public:
    KvartsPassword()
    {
        m_watcher.setConnection(QDBusConnection::sessionBus());
        m_watcher.setWatchMode(QDBusServiceWatcher::WatchForUnregistration);
        connect(&m_watcher, &QDBusServiceWatcher::serviceUnregistered, this, &KvartsPassword::release);
        reconfigure(ReconfigureAll);
        connect(effects, &EffectsHandler::screenLockingChanged, this, &KvartsPassword::holdForLock);
        if (effects->isScreenLocked()) {
            holdForLock(true);
        }
        QDBusConnection::sessionBus().registerObject(QStringLiteral("/org/kvarts/PasswordKeyboard"), this, QDBusConnection::ExportScriptableSlots);
    }

    ~KvartsPassword() override
    {
        QDBusConnection::sessionBus().unregisterObject(QStringLiteral("/org/kvarts/PasswordKeyboard"));
        restore();
    }

    void reconfigure(ReconfigureFlags) override
    {
        auto config = KSharedConfig::openConfig(QStringLiteral("kwinrc"));
        config->reparseConfiguration();
        m_enabled = config->group(QStringLiteral("Effect-kvartspassword")).readEntry("Enabled", true);
        if (!m_enabled) {
            restore();
        }
    }

    bool isActive() const override
    {
        return false; // it draws nothing
    }

public Q_SLOTS:
    Q_SCRIPTABLE void Hold(bool on)
    {
        const QString who = message().service();
        if (on) {
            m_watcher.addWatchedService(who);
        }
        hold(who, on);
    }

private:
    struct Before {
        quint32 layout;
        bool caps;
    };

    // no service on the bus has this name: theirs begin with a colon
    void holdForLock(bool locked)
    {
        hold(QStringLiteral("lock"), locked);
    }

    void hold(const QString &who, bool on)
    {
        if (!on) {
            release(who);
            return;
        }
        m_holders.insert(who);
        if (m_enabled && !m_before) {
            prepare();
        }
    }

    void release(const QString &who)
    {
        m_watcher.removeWatchedService(who);
        if (m_holders.remove(who) && m_holders.isEmpty()) {
            restore();
        }
    }

    void prepare()
    {
        const Xkb *xkb = input()->keyboard()->xkb();
        m_before = Before{xkb->currentLayout(), bool(xkb->lockedModifiers() & Xkb::Lock)};
        setCaps(false);
        const auto english = [xkb](quint32 i) {
            return xkb->layoutName(i).startsWith(QLatin1String("English"));
        };
        if (english(m_before->layout)) {
            return;
        }
        for (quint32 i = 0; i < xkb->numberOfLayouts(); ++i) {
            if (english(i)) {
                setLayout(i);
                return;
            }
        }
    }

    void restore()
    {
        if (!m_before) {
            return;
        }
        const Before before = *m_before;
        m_before.reset();
        setLayout(before.layout);
        setCaps(before.caps);
    }

    // the way everybody else does it, so that the indicator on the panel hears of it; never blocking: this very process answers
    static void setLayout(quint32 index)
    {
        QDBusMessage call = QDBusMessage::createMethodCall(QStringLiteral("org.kde.keyboard"), QStringLiteral("/Layouts"),
                                                           QStringLiteral("org.kde.KeyboardLayouts"), QStringLiteral("setLayout"));
        call << uint(index);
        QDBusConnection::sessionBus().asyncCall(call);
    }

    static void setCaps(bool on)
    {
        Xkb *xkb = input()->keyboard()->xkb();
        if (bool(xkb->lockedModifiers() & Xkb::Lock) != on) {
            xkb->setModifierLocked(Xkb::Lock, on);
            xkb->forwardModifiers();
        }
    }

    QDBusServiceWatcher m_watcher;
    QSet<QString> m_holders;
    std::optional<Before> m_before; // set while the keyboard is ours
    bool m_enabled = true;
};

KWIN_EFFECT_FACTORY(KvartsPassword, "metadata.json")
}
#include "kvarts-password.moc"
