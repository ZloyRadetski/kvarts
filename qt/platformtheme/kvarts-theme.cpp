// The Kvarts platform theme for Qt programs: everything comes from qt6ct (palette, fonts, icons, style, hints),
// except the file dialog, which comes from Qt's xdg-desktop-portal theme, so that every Qt program (Telegram, ...)
// opens the Kvarts file picker (our FileChooser portal) instead of Qt's own "Look in:" dialog.
// qt6ct alone has no native dialogs, and Qt takes only one platform theme, hence this thin wrapper.
// Uses private Qt API (QPlatformThemeFactory): rebuild after a Qt update (session/install.sh does).
//
// Traps found on the way:
//  - the portal theme asks the factory for "the" platform theme (from QT_QPA_PLATFORMTHEME), which is this plugin
//    again, without end: while it is built, create() hands it plain qt6ct (forPortal);
//  - it cannot be built inside our constructor (the factory returns nothing for a nested plugin), so it is built
//    right after start-up, from the event loop;
//  - it learns the FileChooser portal version through an asynchronous D-Bus call, and answers "no dialog" until the
//    reply came, so it must not be built at the moment the first dialog opens.
#include <QtCore/QCoreApplication>
#include <QtCore/QLibrary>
#include <QtCore/QTimer>
#include <QtGui/QFont>
#include <QtGui/QIcon>
#include <QtGui/QPalette>
#include <QtGui/QPixmap>
#include <QtCore/QFileInfo>
#include <dlfcn.h>
#include <qpa/qplatformtheme.h>
#include <qpa/qplatformthemefactory_p.h>
#include <qpa/qplatformthemeplugin.h>

static bool forPortal = false;

class KvartsTheme : public QPlatformTheme
{
public:
    explicit KvartsTheme(QPlatformTheme *qt6ct) : base(qt6ct)
    {
        QTimer::singleShot(0, QCoreApplication::instance(), [this] { portalTheme(); loadMenus(); });
    }
    ~KvartsTheme() override { delete base; delete portal; }

    // The portal theme calls QGuiApplication's current theme (this one) from inside its own answers; those inner
    // calls go to qt6ct (or, for the question "native file dialog?", say yes), or they would recurse without end.
    bool usePlatformNativeDialog(DialogType t) const override
    {
        if (busy) return t == FileDialog && portalTheme() ? true : base->usePlatformNativeDialog(t);
        Guard g(busy);
        return from(t)->usePlatformNativeDialog(t);
    }
    QPlatformDialogHelper *createPlatformDialogHelper(DialogType t) const override
    {
        if (busy) return base->createPlatformDialogHelper(t);
        Guard g(busy);
        return from(t)->createPlatformDialogHelper(t);
    }

    QPlatformMenuItem *createPlatformMenuItem() const override { return base->createPlatformMenuItem(); }
    QPlatformMenu *createPlatformMenu() const override { return base->createPlatformMenu(); }
    QPlatformMenuBar *createPlatformMenuBar() const override { return base->createPlatformMenuBar(); }
    void showPlatformMenuBar() override { base->showPlatformMenuBar(); }
    QPlatformSystemTrayIcon *createPlatformSystemTrayIcon() const override { return base->createPlatformSystemTrayIcon(); }
    Qt::ColorScheme colorScheme() const override { return base->colorScheme(); }
    const QPalette *palette(Palette t = SystemPalette) const override { return base->palette(t); }
    const QFont *font(Font t = SystemFont) const override { return base->font(t); }
    QVariant themeHint(ThemeHint h) const override { return base->themeHint(h); }
    QPixmap standardPixmap(StandardPixmap sp, const QSizeF &size) const override { return base->standardPixmap(sp, size); }
    QIcon fileIcon(const QFileInfo &fi, QPlatformTheme::IconOptions o = {}) const override { return base->fileIcon(fi, o); }
    QIconEngine *createIconEngine(const QString &name) const override { return base->createIconEngine(name); }
    QList<QKeySequence> keyBindings(QKeySequence::StandardKey k) const override { return base->keyBindings(k); }
    QString standardButtonText(int b) const override { return base->standardButtonText(b); }
    QKeySequence standardButtonShortcut(int b) const override { return base->standardButtonShortcut(b); }
    void requestColorScheme(Qt::ColorScheme s) override { base->requestColorScheme(s); }
    Qt::ContrastPreference contrastPreference() const override { return base->contrastPreference(); }
    Qt::MotionPreference motionPreference() const override { return base->motionPreference(); }

    // The plugin hands out plain qt6ct while the portal theme is being built (see the top of the file)
    static bool buildingPortal() { return forPortal; }

    // The menus of programs with widgets are the shell's (qt/menu): a library of its own, because this plugin is loaded
    // into programs without Qt Widgets too
    static void loadMenus()
    {
        Dl_info here;
        if (!QCoreApplication::instance()->inherits("QApplication") || !dladdr(reinterpret_cast<void *>(&KvartsTheme::loadMenus), &here)) return;
        const QString lib = QFileInfo(QString::fromLocal8Bit(here.dli_fname)).path() + QStringLiteral("/../menus/libkvarts-menu-qt.so");
        if (!QFileInfo::exists(lib)) return;
        if (auto start = reinterpret_cast<void (*)()>(QLibrary::resolve(lib, "kvarts_menus"))) start();
    }

private:
    struct Guard
    {
        explicit Guard(bool &f) : flag(f) { flag = true; }
        ~Guard() { flag = false; }
        bool &flag;
    };
    struct Building
    {
        Building() { forPortal = true; }
        ~Building() { forPortal = false; }
    };

    QPlatformTheme *portalTheme() const
    {
        if (!tried) {
            tried = true;
            Building b;
            portal = QPlatformThemeFactory::create(QStringLiteral("xdgdesktopportal"));
        }
        return portal;
    }
    // The portal theme answers for the file dialog only (if it is missing, qt6ct's "no native dialog" stands).
    QPlatformTheme *from(DialogType t) const { return t == FileDialog && portalTheme() ? portal : base; }

    QPlatformTheme *base;
    mutable QPlatformTheme *portal = nullptr;
    mutable bool tried = false;
    mutable bool busy = false;
};

class StubTheme : public QPlatformTheme
{
};

class KvartsThemePlugin : public QPlatformThemePlugin
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QPlatformThemeFactoryInterface_iid FILE "kvarts-theme.json")
public:
    QPlatformTheme *create(const QString &key, const QStringList &) override
    {
        if (key.compare(QLatin1String("kvarts"), Qt::CaseInsensitive) != 0) return nullptr;
        // KvartsTheme only delegates FileDialog to xdgdesktopportal; returning a lightweight stub avoids
        // instantiating a second Qt6CTPlatformTheme (double qt6ct.conf parse, palette, and inotify watch).
        if (KvartsTheme::buildingPortal()) return new StubTheme();
        // without qt6ct there is nobody to pass the questions on to: Qt takes its own theme then
        QPlatformTheme *qt6ct = QPlatformThemeFactory::create(QStringLiteral("qt6ct"));
        return qt6ct ? new KvartsTheme(qt6ct) : nullptr;
    }
};

#include "kvarts-theme.moc"
