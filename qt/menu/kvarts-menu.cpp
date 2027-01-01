// Menus of Qt Widgets programs (QMenu) are drawn by the Kvarts shell instead of the program.
//
// The platform theme (qt/platformtheme) loads this library into every program that has a QApplication. A menu opens as
// always, only its window is kept off the screen (WA_DontShowOnScreen, Qt's own way for native menus): exec() waits, the
// program fills its submenus and hears aboutToShow, aboutToHide and triggered as it is used to. What is to be seen goes to
// kvarts-wmd (menu.sock, crates/kvarts-wmd/src/menu.rs) and the number of a row comes back; the row is then chosen in the
// hidden QMenu with its Return key. Submenus are opened in the hidden menu when the user unfolds them, not before:
// "Copy to" of a file manager would read the whole disk.
// A program never loses its menu: whatever we cannot describe (a slider in the menu), and whatever the shell does not have
// on the screen in time, Qt shows as always. KVARTS_MENU=0 switches this off, KVARTS_MENU=debug says how long menus took.
#include <QtCore/QElapsedTimer>
#include <QtCore/QHash>
#include <QtCore/QJsonArray>
#include <QtCore/QJsonDocument>
#include <QtCore/QJsonObject>
#include <QtCore/QPointer>
#include <QtCore/QRegularExpression>
#include <QtCore/QSet>
#include <QtCore/QSocketNotifier>
#include <QtCore/QTimer>
#include <QtGui/QActionGroup>
#include <QtGui/QCursor>
#include <QtGui/QKeyEvent>
#include <QtGui/QWindow>
#include <QtWidgets/QAbstractButton>
#include <QtWidgets/QApplication>
#include <QtGui/QTextDocumentFragment>
#include <QtWidgets/QLabel>
#include <QtWidgets/QMainWindow>
#include <QtWidgets/QMenu>
#include <QtWidgets/QMenuBar>
#include <QtWidgets/QPushButton>
#include <QtWidgets/QToolButton>
#include <QtWidgets/QWidgetAction>
#include "kvarts-menu-client.h"

namespace {

bool debug = false;

QString plain(QString s)
{
    static const QRegularExpression cjk(QStringLiteral("\\s*\\(&[^&]\\)"));     // "文件(&F)"
    QString out;
    s = s.section(QLatin1Char('\t'), 0, 0).remove(cjk);
    for (int i = 0; i < s.size(); i++) {
        if (s[i] == QLatin1Char('&') && i + 1 < s.size()) i++;                  // "&Open" → "Open", "&&" → "&"
        out += s[i];
    }
    return out;
}

/// The widget that stands in the menu for this action. KDE's submenus are QWidgetActions too, without a widget.
QWidget *widget_of(QAction *a, QMenu *m)
{
    struct Open : QWidgetAction { static QList<QWidget *> made(const QWidgetAction *w) { return (w->*&Open::createdWidgets)(); } };
    auto *wa = qobject_cast<QWidgetAction *>(a);
    if (!wa) return nullptr;
    if (QWidget *w = wa->defaultWidget(); w && w->parentWidget() == m) return w;
    const auto made = Open::made(wa);
    for (QWidget *w : made) if (w->parentWidget() == m) return w;
    return nullptr;
}

/// The buttons and the text of a widget, false when it holds anything else
bool parts(QWidget *w, QList<QAbstractButton *> &buttons, QStringList &text)
{
    if (auto *b = qobject_cast<QAbstractButton *>(w)) { buttons.append(b); return true; }
    if (auto *l = qobject_cast<QLabel *>(w)) {
        const QString s = Qt::mightBeRichText(l->text()) ? QTextDocumentFragment::fromHtml(l->text()).toPlainText() : l->text();
        if (!s.trimmed().isEmpty()) text.append(s.trimmed());
        return true;
    }
    const QMetaObject *mo = w->metaObject();
    if (mo != &QWidget::staticMetaObject && mo != &QFrame::staticMetaObject) return false;
    const auto inside = w->findChildren<QWidget *>(Qt::FindDirectChildrenOnly);
    for (QWidget *c : inside) if (!c->isWindow() && !c->isHidden() && !parts(c, buttons, text)) return false;
    return true;
}

QMenu *menu_of(const QAbstractButton *b)
{
    if (auto *p = qobject_cast<const QPushButton *>(b)) return p->menu();
    if (auto *t = qobject_cast<const QToolButton *>(b)) return t->menu();
    return nullptr;
}

class Menus : public QObject
{
public:
    Menus()
    {
        patience.setSingleShot(true);
        patience.setInterval(KVARTS_MENU_PATIENCE);
        connect(&patience, &QTimer::timeout, this, [this] {
            if (debug) qInfo("kvarts-menu: the shell is too slow, Qt shows the menu");
            native();
        });
        qApp->installEventFilter(this);
    }

    bool eventFilter(QObject *o, QEvent *e) override
    {
        switch (e->type()) {
        case QEvent::Show:
            if (!e->spontaneous()) if (auto *m = qobject_cast<QMenu *>(o)) opening(m);
            break;
        case QEvent::Hide:
            if (!unseen.isEmpty() && unseen.remove(o)) static_cast<QWidget *>(o)->setAttribute(Qt::WA_DontShowOnScreen, false);
            if (top && o == top) forget();                      // the program closed it itself
            break;
        case QEvent::ShortcutOverride:
            if (!top) break;
            e->accept();                                        // a key, not a shortcut of the program
            return true;
        case QEvent::KeyPress:
            if (!top) break;
            key(static_cast<QKeyEvent *>(e));
            return true;
        case QEvent::KeyRelease:
        case QEvent::MouseButtonPress:
        case QEvent::MouseButtonRelease:
        case QEvent::MouseMove:
        case QEvent::Wheel:
            if (top) return true;                               // as with a menu of its own, the window behind gets nothing
            break;
        case QEvent::WindowDeactivate:
            if (top && o == owner) dismiss();
            break;
        default: break;
        }
        return false;
    }

private:
    struct Row { QPointer<QMenu> menu; QPointer<QAction> action; QPointer<QAbstractButton> button; };     // a button in a row, or the action
    QPointer<QMenu> top;                // the menu that is up
    QPointer<QWidget> owner;            // the window it belongs to
    QPointer<QMenu> popped, from;       // the open menu of a button that stands in the menu `from`
    QSet<QObject *> unseen;             // menus we keep off the screen
    QHash<quint32, Row> rows;
    quint32 last = 0;
    int fd = -1;
    QSocketNotifier *reading = nullptr;
    QTimer patience;
    QByteArray in;
    QElapsedTimer since;
    bool shown = false, unfolding = false;

    void hide(QMenu *m) { unseen.insert(m); m->setAttribute(Qt::WA_DontShowOnScreen); }

    void opening(QMenu *m)
    {
        if (top && m != top) {
            if (unfolding) { hide(m); return; }
            dismiss();
        }
        if (!top && offer(m)) hide(m);
    }

    /// what Qt would draw; `foreign`: there is something that is not a row
    QJsonArray describe(QMenu *m, bool &foreign)
    {
        QJsonArray out;
        bool sep = false;
        const bool context = !QCoreApplication::testAttribute(Qt::AA_DontShowShortcutsInContextMenus);
        const auto actions = m->actions();
        for (QAction *a : actions) {
            if (!a->isVisible()) continue;
            QList<QAbstractButton *> buttons;
            QStringList text;
            QWidget *const w = widget_of(a, m);
            if (w && !parts(w, buttons, text)) { foreign = true; continue; }
            if (w) {
                if (sep) out.append(QJsonObject{ { "sep", true } });
                sep = false;
                describe(m, buttons, text, out);
                continue;
            }
            if (a->isSeparator()) {
                if (!a->text().isEmpty()) { out.append(QJsonObject{ { "heading", true }, { "text", plain(a->text()) } }); sep = false; }
                else sep = !out.isEmpty();                      // one line, none at the ends
                continue;
            }
            if (sep) out.append(QJsonObject{ { "sep", true } });
            sep = false;
            rows.insert(++last, { m, a, nullptr });
            QJsonObject r{ { "id", qint64(last) }, { "text", plain(a->text()) } };
            const QString typed = a->text().section(QLatin1Char('\t'), 1);
            const QString shortcut = !typed.isEmpty() ? typed : context && a->isShortcutVisibleInContextMenu() ? a->shortcut().toString(QKeySequence::NativeText) : QString();
            if (!shortcut.isEmpty()) r["shortcut"] = shortcut;
            if (a->isIconVisibleInMenu() && !a->icon().name().isEmpty()) r["icon"] = a->icon().name();
            if (a->isCheckable()) {
                if (a->isChecked()) r["checked"] = true;
                const auto *g = a->actionGroup();
                if (!g || !g->isExclusive()) r["checkable"] = true;
            }
            if (!a->isEnabled()) r["disabled"] = true;
            if (a->menu()) r["lazy"] = true;
            out.append(r);
        }
        return out;
    }

    /// widgets in a menu: text is a heading, buttons with nothing but an icon stand in a row, others are rows
    void describe(QMenu *m, const QList<QAbstractButton *> &buttons, const QStringList &text, QJsonArray &out)
    {
        if (!text.isEmpty()) out.append(QJsonObject{ { "heading", true }, { "text", text.join(QLatin1Char(' ')) } });
        QJsonArray strip, rest;
        for (QAbstractButton *b : buttons) {
            rows.insert(++last, { m, nullptr, b });
            const QString icon = b->icon().name(), tip = b->toolTip().isEmpty() ? b->accessibleName() : b->toolTip();
            QString name = plain(b->text());
            const bool only = name.isEmpty() && !icon.isEmpty() && !menu_of(b);
            if (name.isEmpty() || menu_of(b)) name = tip.isEmpty() ? name : tip;        // "Other" says nothing outside its row
            QJsonObject r{ { "id", qint64(last) }, { "text", name } };
            if (!icon.isEmpty()) r["icon"] = icon;
            if (b->isCheckable() && !only) { r["checkable"] = true; if (b->isChecked()) r["checked"] = true; }
            if (!b->isEnabled()) r["disabled"] = true;
            if (menu_of(b)) r["lazy"] = true;
            (only ? strip : rest).append(r);
        }
        if (!strip.isEmpty()) out.append(QJsonObject{ { "strip", true }, { "submenu", strip } });
        for (const auto &r : std::as_const(rest)) out.append(r);
    }

    /// what the menu belongs to, counted from the pointer: a program does not know where its window is, KWin knows where
    /// the pointer is
    static QRect anchor(QMenu *m)
    {
        const QPoint at = QCursor::pos();
        const QRect menu(m->pos(), m->size());
        for (QWidget *w = QApplication::widgetAt(at); w; w = w->parentWidget()) {
            if (!qobject_cast<QAbstractButton *>(w)) continue;
            const QRect b(w->mapToGlobal(QPoint(0, 0)), w->size());
            if (menu.adjusted(-8, -8, 8, 8).intersects(b)) return b.translated(-at);
            break;
        }
        if (menu.adjusted(-8, -8, 8, 8).contains(at)) return QRect(0, 0, 0, 0);
        return QRect(menu.topLeft() - at, QSize(0, 0));
    }

    bool offer(QMenu *m)
    {
        owner = QApplication::activeWindow();
        // not: over another popup, away from the pointer (its place would be a guess), in a menu bar (that one goes from
        // menu to menu by itself)
        if (!owner || !owner->underMouse() || QApplication::activePopupWidget() || m->graphicsProxyWidget() || !m->isWindow() || m->windowType() != Qt::Popup) return false;
        if (auto *mw = qobject_cast<QMainWindow *>(owner)) {
            if (const auto *bar = mw->findChild<QMenuBar *>(QString(), Qt::FindDirectChildrenOnly)) {
                if (bar->activeAction() && bar->activeAction()->menu() == m) return false;
            }
        } else {
            const auto bars = owner->findChildren<QMenuBar *>();
            for (const auto *bar : bars) if (bar->activeAction() && bar->activeAction()->menu() == m) return false;
        }

        since.start();
        rows.clear();
        last = 0;
        bool foreign = false;
        const QJsonArray list = describe(m, foreign);
        if (foreign || rows.isEmpty() || rows.size() > KVARTS_MENU_MAX_ROWS) return false;
        fd = kvarts_menu_connect();
        if (fd < 0) return false;
        const QRect a = anchor(m);
        if (!say({ { "cmd", "open" }, { "x", a.x() }, { "y", a.y() }, { "w", a.width() }, { "h", a.height() }, { "rows", list } })) {
            close(fd);
            fd = -1;
            return false;
        }
        top = m;
        shown = false;
        in.clear();
        reading = new QSocketNotifier(fd, QSocketNotifier::Read, this);
        connect(reading, &QSocketNotifier::activated, this, [this] { read(); });
        patience.start();
        return true;
    }

    bool say(const QJsonObject &o)
    {
        const QByteArray line = QJsonDocument(o).toJson(QJsonDocument::Compact) + '\n';
        return kvarts_menu_send(fd, line.constData(), line.size());
    }

    void key(const QKeyEvent *e)
    {
        const char *name = nullptr;
        switch (e->key()) {
        case Qt::Key_Up: case Qt::Key_Backtab: name = "up"; break;
        case Qt::Key_Down: case Qt::Key_Tab: name = "down"; break;
        case Qt::Key_Left: name = "left"; break;
        case Qt::Key_Right: name = "right"; break;
        case Qt::Key_Home: name = "home"; break;
        case Qt::Key_End: name = "end"; break;
        case Qt::Key_Return: case Qt::Key_Enter: case Qt::Key_Space: name = "enter"; break;
        case Qt::Key_Escape: name = "escape"; break;
        default: break;
        }
        if (shown && name) say({ { "cmd", "key" }, { "key", name } });
    }

    /// the shell has nothing to do with the menu any more; the QMenu stays as it is
    void forget()
    {
        patience.stop();
        if (reading) { reading->setEnabled(false); reading->deleteLater(); reading = nullptr; }
        if (fd >= 0) close(fd);
        fd = -1;
        top = nullptr;
    }

    void dismiss()
    {
        QPointer<QMenu> m = top;
        forget();
        if (m) m->close();
    }

    void native()
    {
        QPointer<QMenu> m = top;
        forget();
        if (!m || !m->isVisible() || !m->windowHandle()) return;
        unseen.remove(m);
        m->setAttribute(Qt::WA_DontShowOnScreen, false);
        m->windowHandle()->setGeometry(m->geometry());          // not passed on while it is kept off the screen
        m->windowHandle()->setVisible(true);                    // the rest of showing it has happened already
        m->update();
    }

    void choose(quint32 id)
    {
        const Row r = rows.value(id);
        QPointer<QMenu> m = top;
        forget();                                               // the action may open a dialog and stay in it for long
        if (r.menu && r.button && r.button->isEnabled() && !menu_of(r.button)) {
            r.button->click();
            if (m && m->isVisible()) m->close();
            return;
        }
        if (!r.menu || !r.action || !r.menu->isVisible() || !r.action->isEnabled() || r.action->menu()) { if (m) m->close(); return; }
        r.menu->setActiveAction(r.action);
        QKeyEvent enter(QEvent::KeyPress, Qt::Key_Return, Qt::NoModifier);
        if (r.menu && r.menu->activeAction() == r.action) QCoreApplication::sendEvent(r.menu, &enter);
        if (m && m->isVisible()) m->close();                    // nothing was chosen, or in the menu of a button
    }

    void unfold(quint32 id)
    {
        const Row r = rows.value(id);
        QJsonArray list;
        bool foreign = false;                                   // too late for Qt's menu: such rows are left out
        if (popped && r.menu && r.menu == from) popped->close();
        if (r.menu && r.button && menu_of(r.button)) {
            popped = menu_of(r.button);
            from = r.menu;
            unfolding = true;
            popped->popup(QCursor::pos());
            unfolding = false;
            if (!top) return;
            if (popped && popped->isVisible()) list = describe(popped, foreign);
        } else if (r.menu && r.action && r.menu->isVisible() && r.action->menu()) {
            unfolding = true;
            r.menu->setActiveAction(r.action);
            unfolding = false;
            if (!top) return;
            if (r.action && r.action->menu() && r.action->menu()->isVisible()) list = describe(r.action->menu(), foreign);
        }
        if (foreign && debug) qInfo("kvarts-menu: rows with widgets in a submenu are left out");
        if (!say({ { "cmd", "rows" }, { "id", qint64(id) }, { "rows", list } })) say({ { "cmd", "rows" }, { "id", qint64(id) }, { "rows", QJsonArray() } });
    }

    void read()
    {
        char buf[1024];
        const ssize_t n = recv(fd, buf, sizeof buf, MSG_DONTWAIT);
        if (n < 0 && (errno == EAGAIN || errno == EINTR)) return;
        if (n <= 0 || in.size() > 4096) { shown ? dismiss() : native(); return; }     // the daemon is gone
        in.append(buf, n);
        for (qsizetype nl; top && (nl = in.indexOf('\n')) >= 0;) {
            const QJsonObject e = QJsonDocument::fromJson(in.left(nl)).object();
            in.remove(0, nl + 1);
            const QString type = e["type"].toString();
            if (type == QLatin1String("shown")) {
                if (debug) qInfo("kvarts-menu: on the screen after %lld ms", since.elapsed());
                shown = true;
                patience.stop();
            } else if (type == QLatin1String("expand")) unfold(e["id"].toInteger());
            else if (type == QLatin1String("activate")) { choose(e["id"].toInteger()); return; }
            else if (type == QLatin1String("closed")) { shown ? dismiss() : native(); return; }
        }
    }
};

}

extern "C" Q_DECL_EXPORT void kvarts_menus()
{
    const QByteArray how = qgetenv("KVARTS_MENU");
    static Menus *one = nullptr;
    if (one || how == "0" || !qobject_cast<QApplication *>(QCoreApplication::instance()) || !QGuiApplication::platformName().startsWith(QLatin1String("wayland"))
        || QGuiApplication::platformName().contains(QLatin1String("kwin"))) return;
    debug = how == "debug";
    one = new Menus;        // for the life of the program
}
