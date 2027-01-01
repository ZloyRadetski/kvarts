// The Kvarts widget style for Qt programs (their dialogs, buttons, fields): Fusion with flat, rounded, hairline
// controls. Dialogs look like the shell's own cards: no icons, capital button labels, the default one filled.
// It has no colours of its own — everything is mixed from the palette, which kvarts-look writes from
// the theme. The shape of the corners comes the same way: [Kvarts] Cut and Radius in kdeglobals; the numbers and colours
// of the parts (a slider, a progress bar) in Style, one word made by crates/kvarts-config/src/style.rs, to_line.
#include <QAbstractButton>
#include <QAbstractItemView>
#include <QAbstractScrollArea>
#include <QAbstractSlider>
#include <QAbstractSpinBox>
#include <QApplication>
#include <QComboBox>
#include <QDateTime>
#include <QDialogButtonBox>
#include <QFileSystemWatcher>
#include <QHash>
#include <QLabel>
#include <QMenu>
#include <QPointer>
#include <QPainter>
#include <QProxyStyle>
#include <QPushButton>
#include <QSettings>
#include <QStandardPaths>
#include <QStyleFactory>
#include <QStyleOption>
#include <QStylePlugin>
#include <QTimer>
#include <cstring>
#include <string_view>
#include <unordered_map>
#include <vector>

namespace {
struct ParsedVal {
    QString raw;
    bool hasBool = false;
    bool b = false;
    bool hasNum = false;
    int n = 0;
    qreal r = 0;
    QColor c;
};

qreal Radius = 6;
bool Cut = false;
QHash<QString, QString> Parts;      // "slider.hover.thumb_size" → "18"; empty under a colour scheme that is not ours
std::vector<QByteArray> ParsedKeys;
std::unordered_map<std::string_view, ParsedVal> Parsed;

void readShape()
{
    const QSettings s(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/kdeglobals"),
                      QSettings::IniFormat);
    Cut = s.value(QStringLiteral("Kvarts/Cut"), 0).toDouble() > 0;
    Radius = qBound(0.0, s.value(QStringLiteral("Kvarts/Radius"), 6).toDouble(), 40.0);
    // a comma would come as a list, but the word has none
    Parts.clear();
    Parsed.clear();
    ParsedKeys.clear();
    const QStringList parts = s.value(QStringLiteral("Kvarts/Style")).toString().split(QLatin1Char(':'), Qt::SkipEmptyParts);
    ParsedKeys.reserve(parts.size());
    Parsed.reserve(parts.size());
    for (const QString &p : parts) {
        const QString k = p.section(QLatin1Char('='), 0, 0);
        const QString v = p.section(QLatin1Char('='), 1);
        Parts.insert(k, v);
        ParsedVal pv;
        pv.raw = v;
        if (!v.isEmpty()) {
            pv.hasBool = true;
            pv.b = (v == QLatin1String("true"));
            bool ok = false;
            const double d = v.toDouble(&ok);
            if (ok) {
                pv.hasNum = true;
                pv.r = d;
                pv.n = qBound(0, qRound(d), 200);
            }
            if (v.size() == 9 && v.at(0) == QLatin1Char('#')) {
                const QColor c(QLatin1Char('#') + v.mid(7, 2) + v.mid(1, 6));
                if (c.isValid())
                    pv.c = c;
            }
        }
        ParsedKeys.push_back(k.toUtf8());
        const QByteArray &stored = ParsedKeys.back();
        Parsed.emplace(std::string_view(stored.constData(), stored.size()), std::move(pv));
    }
}

const ParsedVal *findParsed(std::string_view key)
{
    const auto it = Parsed.find(key);
    return it == Parsed.end() ? nullptr : &it->second;
}

// A value of the style in use, or what the part looked like before there were styles.
QString part(const char *key)
{
    const ParsedVal *pv = findParsed(key);
    return pv ? pv->raw : QString();
}
bool flag(const char *key, bool otherwise)
{
    const ParsedVal *pv = findParsed(key);
    return pv && pv->hasBool ? pv->b : otherwise;
}
int number(const char *key, int otherwise)
{
    const ParsedVal *pv = findParsed(key);
    return pv && pv->hasNum ? pv->n : otherwise;
}
QColor colour(std::string_view key, const QColor &otherwise)
{
    const ParsedVal *pv = findParsed(key);
    return pv && pv->c.isValid() ? pv->c : otherwise;
}

qreal real(const char *key, qreal otherwise)
{
    const ParsedVal *pv = findParsed(key);
    return pv && pv->hasNum ? pv->r : otherwise;
}
// The corner of a part: its share of the theme's radius.
qreal corner(const char *key, qreal otherwise)
{
    const ParsedVal *pv = findParsed(key);
    return !pv || !pv->hasNum || pv->r < 0 ? otherwise : pv->r * Radius;
}
// "button.fill" as it is while pointed at, pressed, on…: "button.hover.fill". An empty state is the part at rest.
QColor look(const char *key, const char *state, const QColor &otherwise)
{
    if (!*state)
        return colour(key, otherwise);
    const char *dot = std::strchr(key, '.');
    if (!dot)
        return colour(key, otherwise);
    const size_t prefix = size_t(dot - key);
    const size_t slen = std::strlen(state);
    const size_t rest = std::strlen(dot);
    char buf[96];
    if (prefix + 1 + slen + rest >= sizeof(buf))
        return otherwise;
    std::memcpy(buf, key, prefix);
    buf[prefix] = '.';
    std::memcpy(buf + prefix + 1, state, slen);
    std::memcpy(buf + prefix + 1 + slen, dot, rest);
    return colour(std::string_view(buf, prefix + 1 + slen + rest), otherwise);
}
const char *stateOf(bool on, bool down, bool hover) { return on ? "on" : down ? "press" : hover ? "hover" : ""; }

QColor mix(const QColor &a, const QColor &b, qreal t)
{
    return QColor::fromRgbF(a.redF() * (1 - t) + b.redF() * t, a.greenF() * (1 - t) + b.greenF() * t,
                            a.blueF() * (1 - t) + b.blueF() * t);
}

void box(QPainter *p, const QRect &r, const QColor &fill, const QColor &edge, qreal radius = Radius, bool round = false, int width = 1)
{
    p->save();
    p->setRenderHint(QPainter::Antialiasing);
    p->setPen(edge.isValid() && edge.alpha() && width > 0 ? QPen(edge, width) : QPen(Qt::NoPen));
    p->setBrush(fill.isValid() ? QBrush(fill) : QBrush(Qt::NoBrush));
    const qreal in = qMax(1, width) / 2.0;
    const QRectF f = QRectF(r).adjusted(in, in, -in, -in);
    const qreal c = qMin(radius, qMin(f.width(), f.height()) / 3);
    if (!Cut || round || c <= 0) {
        const qreal most = qMin(radius, qMin(f.width(), f.height()) / 2);   // Qt makes an ellipse of more
        p->drawRoundedRect(f, most, most);
    } else {
        p->drawPolygon(QPolygonF({{f.left() + c, f.top()}, {f.right() - c, f.top()}, {f.right(), f.top() + c},
                                  {f.right(), f.bottom() - c}, {f.right() - c, f.bottom()}, {f.left() + c, f.bottom()},
                                  {f.left(), f.bottom() - c}, {f.left(), f.top() + c}}));
    }
    p->restore();
}

// the chevron of what drops down or leads further, 8 px wide
void chevron(QPainter *p, const QPointF &m, const QColor &ink, qreal turn = 0)
{
    p->save();
    p->setRenderHint(QPainter::Antialiasing);
    p->setPen(QPen(ink, 1.4));
    p->translate(m);
    p->rotate(turn);
    p->drawPolyline(QPolygonF({{-4, -2}, {0, 2}, {4, -2}}));
    p->restore();
}

void tick(QPainter *p, const QRectF &f, const QColor &ink)
{
    p->save();
    p->setRenderHint(QPainter::Antialiasing);
    p->setPen(QPen(ink, 2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
    p->drawPolyline(QPolygonF({{f.x() + f.width() * .25, f.y() + f.height() * .52}, {f.x() + f.width() * .43, f.y() + f.height() * .69},
                               {f.x() + f.width() * .76, f.y() + f.height() * .32}}));
    p->restore();
}

// Menus that Qt draws itself: those of a menu bar, the list of a combo box, and any the shell could not show.
// The sizes are those of the shell's own menus (MenuRow, MenuList).
enum { MenuRowHeight = 32, MenuLineHeight = 9, MenuPad = 6, MenuEdge = 10, MenuLead = 26 };

enum { BarThick = 4, ScrollThick = 12, FieldPad = 5, FieldHeight = 28 };

int rowHeight() { return qMax(20, number("size.item", MenuRowHeight)); }

bool inButtonBox(const QWidget *w) { return w && qobject_cast<const QDialogButtonBox *>(w->parentWidget()); }

class KvartsStyle : public QProxyStyle
{
public:
    KvartsStyle() : QProxyStyle(QStyleFactory::create(QStringLiteral("Fusion")))
    {
        readShape();
        // another rice, theme or style: a program that runs already follows. The file is written several times in a row.
        const QString file = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/kdeglobals");
        auto *watch = new QFileSystemWatcher({file}, this);
        auto *soon = new QTimer(this);
        soon->setSingleShot(true);
        soon->setInterval(200);
        connect(watch, &QFileSystemWatcher::fileChanged, soon, [soon] { soon->start(); });
        connect(soon, &QTimer::timeout, this, [watch, file] {
            watch->addPath(file);       // it is replaced, not written over
            const auto before = std::tuple(Cut, Radius, Parts);
            readShape();
            if (before != std::tuple(Cut, Radius, Parts))
                for (QWidget *w : QApplication::allWidgets())
                    w->update();
        });
    }

    void drawPrimitive(PrimitiveElement el, const QStyleOption *o, QPainter *p, const QWidget *w) const override
    {
        const QPalette &pal = o->palette;
        const QColor win = pal.color(QPalette::Window), ink = pal.color(QPalette::WindowText);
        const QColor button = pal.color(QPalette::Button), line = mix(win, ink, .17), strong = mix(win, ink, .45);
        const bool on = o->state & State_Enabled;
        const bool hover = on && (o->state & State_MouseOver);
        const bool down = o->state & (State_Sunken | State_On);
        const bool focus = o->state & State_HasFocus;
        switch (el) {
        case PE_PanelButtonCommand: {
            const auto *b = qstyleoption_cast<const QStyleOptionButton *>(o);
            const bool main = b && (b->features & QStyleOptionButton::DefaultButton);
            const qreal round = corner("button.radius", Radius);
            const char *state = stateOf(false, down, hover);
            if (b && (b->features & QStyleOptionButton::Flat)) {
                if (down || hover)
                    box(p, o->rect, look("quiet.fill", state, mix(button, ink, down ? .14 : .07)), look("quiet.line", state, line), round);
                return;
            }
            const qreal before = p->opacity();
            p->setOpacity(before * (on ? real("button.opacity", 1) : 1 - (1 - real("button.off.opacity", 1)) / 2));   // the words have the colour of the disabled already
            if (main && on && inButtonBox(w)) {
                const QColor fill = colour("button.on.fill", ink);
                box(p, o->rect, down ? mix(fill, win, .2) : hover ? mix(fill, win, .1) : fill, colour("button.on.line", ink), round);
            } else {
                const bool marked = focus || main;
                box(p, o->rect, look("button.fill", state, down ? mix(button, ink, .14) : hover ? mix(button, ink, .07) : button),
                    marked ? colour("button.mark", strong) : look("button.line", state, line), round, false,
                    marked ? number("button.mark_width", 1) : 1);
            }
            p->setOpacity(before);
            return;
        }
        case PE_PanelButtonTool:
            if (down || hover)
                box(p, o->rect, look("quiet.fill", stateOf(false, down, hover), mix(button, ink, down ? .14 : .07)),
                    look("quiet.line", stateOf(false, down, hover), line), corner("button.radius", Radius));
            return;
        case PE_PanelMenu:
            box(p, o->rect, colour("material.menu.tint", win), colour("material.menu.line", line), corner("material.menu.radius", Radius / .6));
            return;
        case PE_FrameMenu:
            return;
        case PE_PanelTipLabel:
            box(p, o->rect, colour("material.tip.tint", pal.color(QPalette::ToolTipBase)),
                colour("material.tip.line", mix(pal.color(QPalette::ToolTipBase), pal.color(QPalette::ToolTipText), .25)),
                corner("material.tip.radius", Radius));
            return;
        case PE_FrameGroupBox:
            box(p, o->rect, QColor(), line);
            return;
        case PE_IndicatorToolBarSeparator: {
            const QRect at = o->rect;
            p->fillRect(o->state & State_Horizontal ? QRect(at.center().x(), at.top() + 5, 1, at.height() - 10)
                                                    : QRect(at.left() + 5, at.center().y(), at.width() - 10, 1), line);
            return;
        }
        case PE_IndicatorHeaderArrow:
            if (const auto *h = qstyleoption_cast<const QStyleOptionHeader *>(o); h && h->sortIndicator != QStyleOptionHeader::None)
                chevron(p, QRectF(o->rect).center(), mix(win, ink, .72), h->sortIndicator == QStyleOptionHeader::SortUp ? 180 : 0);
            return;
        case PE_IndicatorArrowDown:
        case PE_IndicatorArrowUp:
        case PE_IndicatorArrowLeft:
        case PE_IndicatorArrowRight:
            chevron(p, QRectF(o->rect).center(), on ? ink : mix(win, ink, .4),
                    el == PE_IndicatorArrowUp ? 180 : el == PE_IndicatorArrowLeft ? 90 : el == PE_IndicatorArrowRight ? -90 : 0);
            return;
        case PE_IndicatorBranch:
            if (o->state & State_Children)
                chevron(p, QRectF(o->rect).center(), hover ? ink : mix(win, ink, .6),
                        o->state & State_Open ? 0 : o->direction == Qt::RightToLeft ? 90 : -90);
            return;
        case PE_PanelItemViewItem: {
            // a row of its own is raised with the corners of a button; the cells of a table are one band, as Qt draws them
            const auto *v = qstyleoption_cast<const QStyleOptionViewItem *>(o);
            const bool chosen = o->state & State_Selected;
            if (!v || (v->viewItemPosition != QStyleOptionViewItem::OnlyOne && v->viewItemPosition != QStyleOptionViewItem::Invalid))
                break;
            if (v->backgroundBrush.style() != Qt::NoBrush)
                p->fillRect(o->rect, v->backgroundBrush);
            if (chosen)
                box(p, o->rect, pal.color(o->state & State_Active ? QPalette::Active : QPalette::Inactive, QPalette::Highlight), QColor(), corner("row.radius", Radius));
            else if (hover)
                box(p, o->rect, look("row.fill", "hover", mix(pal.color(QPalette::Base), pal.color(QPalette::Text), .08)), QColor(), corner("row.radius", Radius));
            return;
        }
        case PE_FrameDefaultButton:
        case PE_FrameFocusRect:
            return;
        case PE_IndicatorCheckBox:
        case PE_IndicatorRadioButton: {
            const bool radio = el == PE_IndicatorRadioButton;
            const QRect r = o->rect.adjusted(1, 1, -1, -1);
            const qreal round = radio ? r.width() / 2.0 : corner("check.radius", Cut ? 2.5 : 4);
            const bool set = o->state & (State_On | State_NoChange);
            const char *state = stateOf(set, false, hover || focus);
            const QColor mark = look("check.mark", state, win);
            box(p, r, look("check.fill", state, set ? ink : pal.color(QPalette::Base)),
                look("check.line", state, set ? ink : hover || focus ? strong : mix(win, ink, .3)), round, radio);
            if (!set)
                return;
            p->save();
            p->setRenderHint(QPainter::Antialiasing);
            p->setPen(QPen(mark, 2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
            const QRectF f(r);
            auto at = [&f](qreal x, qreal y) { return QPointF(f.x() + f.width() * x, f.y() + f.height() * y); };
            if (radio) {
                p->setPen(Qt::NoPen);
                p->setBrush(mark);
                p->drawEllipse(f.center(), f.width() * .2, f.height() * .2);
            } else if (o->state & State_NoChange) {
                p->drawLine(at(.27, .5), at(.73, .5));
            } else {
                tick(p, f, mark);
            }
            p->restore();
            return;
        }
        case PE_PanelLineEdit: {
            const auto *f = qstyleoption_cast<const QStyleOptionFrame *>(o);
            const bool framed = f && f->lineWidth > 0;
            const char *state = focus ? "focus" : hover ? "hover" : "";
            // the text inside a number field or a list: the frame around it is painted already
            if (!framed && w && w->parentWidget()) {
                const auto *spin = qobject_cast<const QAbstractSpinBox *>(w->parentWidget());
                const auto *list = qobject_cast<const QComboBox *>(w->parentWidget());
                if ((spin && spin->hasFrame()) || (list && list->hasFrame()))
                    return;
            }
            box(p, o->rect, framed ? look("field.fill", state, pal.color(QPalette::Base)) : pal.color(QPalette::Base),
                framed ? look("field.line", state, focus ? strong : line) : QColor(), framed ? corner("field.radius", Radius) : 0);
            return;
        }
        case PE_FrameLineEdit:
            box(p, o->rect, QColor(), look("field.line", focus ? "focus" : hover ? "hover" : "", focus ? strong : line), corner("field.radius", Radius));
            return;
        default:
            break;
        }
        QProxyStyle::drawPrimitive(el, o, p, w);
    }

    // the program gives its dialog buttons icons itself, whatever the style hint says: leave them undrawn
    void drawControl(ControlElement el, const QStyleOption *o, QPainter *p, const QWidget *w) const override
    {
        const auto *b = qstyleoption_cast<const QStyleOptionButton *>(o);
        if (el == CE_PushButtonLabel && b) {
            QStyleOptionButton own = *b;
            const bool answer = inButtonBox(w);
            if (answer)
                own.icon = QIcon();
            if (b->state & State_Enabled) {
                const QColor words = b->palette.color(QPalette::ButtonText);
                const char *state = stateOf(false, b->state & (State_Sunken | State_On), b->state & State_MouseOver);
                own.palette.setColor(QPalette::ButtonText, answer && (b->features & QStyleOptionButton::DefaultButton)
                                         ? colour("button.on.text", b->palette.color(QPalette::Window))
                                         : b->features & QStyleOptionButton::Flat ? look("quiet.text", state, words) : look("button.text", state, words));
            }
            QProxyStyle::drawControl(el, &own, p, w);
            return;
        }
        // a tab over its page: the chosen one is raised, the others are only words
        const auto *t = qstyleoption_cast<const QStyleOptionTab *>(o);
        if (el == CE_TabBarTabShape && t) {
            const QColor win = o->palette.color(QPalette::Window), ink = o->palette.color(QPalette::WindowText);
            const bool chosen = o->state & State_Selected, hover = (o->state & State_Enabled) && (o->state & State_MouseOver);
            const char *state = stateOf(chosen, false, hover);
            box(p, o->rect.adjusted(1, 1, -1, -1), look("tabs.plate", state, chosen || hover ? mix(win, ink, chosen ? .12 : .06) : QColor()),
                look("tabs.plate_line", state, chosen ? mix(win, ink, .3) : QColor()), corner("tabs.plate_radius", Radius), false,
                number("tabs.plate_width", 1));
            return;
        }
        if (el == CE_TabBarTabLabel && t && (o->state & State_Enabled)) {
            QStyleOptionTab own = *t;
            const QColor words = o->palette.color(QPalette::WindowText);
            own.palette.setColor(QPalette::WindowText, look("tabs.text", stateOf(o->state & State_Selected, false, o->state & State_MouseOver), words));
            QProxyStyle::drawControl(el, &own, p, w);
            return;
        }
        const auto *m = qstyleoption_cast<const QStyleOptionMenuItem *>(o);
        if (el == CE_MenuItem && m) {
            drawMenuRow(m, p, qobject_cast<const QComboBox *>(w));
            return;
        }
        const QColor win = o->palette.color(QPalette::Window), ink = o->palette.color(QPalette::WindowText);
        if (const auto *h = qstyleoption_cast<const QStyleOptionHeader *>(o); el == CE_HeaderEmptyArea || (el == CE_HeaderSection && h)) {
            const QColor base = o->palette.color(QPalette::Base);
            const bool lively = el == CE_HeaderSection && (o->state & State_Enabled) && (o->state & (State_MouseOver | State_Sunken));
            p->fillRect(o->rect, lively ? mix(base, ink, .08) : base);
            const QRect at = o->rect;
            const bool lying = !h || h->orientation == Qt::Horizontal;
            p->fillRect(lying ? QRect(at.left(), at.bottom(), at.width(), 1) : QRect(at.right(), at.top(), 1, at.height()), mix(win, ink, .17));
            if (el == CE_HeaderSection && lying && h->position != QStyleOptionHeader::End && h->position != QStyleOptionHeader::OnlyOneSection)
                p->fillRect(QRect(at.right(), at.top() + 6, 1, at.height() - 12), mix(win, ink, .17));
            return;
        }
        if (el == CE_ToolBar) {
            p->fillRect(o->rect, win);
            return;
        }
        if (const auto *bar = qstyleoption_cast<const QStyleOptionProgressBar *>(o); bar && el == CE_ProgressBar) {
            // Qt asks its own style for the places, not this one
            QStyleOptionProgressBar part = *bar;
            for (const auto &[what, where] : {std::pair{CE_ProgressBarGroove, SE_ProgressBarGroove}, {CE_ProgressBarContents, SE_ProgressBarContents},
                                              {CE_ProgressBarLabel, SE_ProgressBarLabel}}) {
                part.rect = proxy()->subElementRect(where, bar, w);
                proxy()->drawControl(what, &part, p, w);
            }
            return;
        } else if (bar && el == CE_ProgressBarGroove) {
            QRect rest = thin(o);
            const int split = number("progress.split", 0);
            if (const int done = part(bar, rest).second; split > 0 && done > 0 && bar->maximum > bar->minimum) {
                if (!(o->state & State_Horizontal))
                    backward(bar) ? rest.setBottom(rest.bottom() - done - split) : rest.setTop(rest.top() + done + split);
                else
                    backward(bar) ? rest.setRight(rest.right() - done - split) : rest.setLeft(rest.left() + done + split);
            }
            strip(p, rest, colour("progress.line", mix(win, ink, .17)), flag("progress.round", false));
            return;
        } else if (bar && el == CE_ProgressBarContents) {
            drawProgress(bar, p, w);
            return;
        } else if (bar && el == CE_ProgressBarLabel) {
            if (bar->textVisible && (o->state & State_Horizontal))
                proxy()->drawItemText(p, o->rect, Qt::AlignVCenter | (o->direction == Qt::RightToLeft ? Qt::AlignLeft : Qt::AlignRight),
                                      o->palette, o->state & State_Enabled, bar->text, QPalette::WindowText);
            return;
        }
        if (el == CE_MenuEmptyArea)     // the panel is under it already, with its corners
            return;
        if ((el == CE_MenuBarItem || el == CE_MenuBarEmptyArea) && o) {
            p->fillRect(o->rect, win);
            if (el == CE_MenuBarEmptyArea || !m)
                return;
            if ((m->state & State_Selected) && (m->state & State_Enabled))
                box(p, o->rect.adjusted(1, 2, -1, -2), look("row.fill", m->state & State_Sunken ? "press" : "hover", mix(win, ink, m->state & State_Sunken ? .2 : .12)),
                    QColor(), corner("row.radius", Radius));
            proxy()->drawItemText(p, o->rect, Qt::AlignCenter | Qt::TextHideMnemonic | Qt::TextSingleLine, o->palette,
                                  m->state & State_Enabled, m->text, QPalette::WindowText);
            return;
        }
        QProxyStyle::drawControl(el, o, p, w);
    }

    // a solid track or the filled part of one
    // `flat`: the side that looks at a gap, its corners are only a little round
    static void strip(QPainter *p, const QRect &r, const QColor &c, bool round, Qt::Edges flat = {})
    {
        if (r.isEmpty())
            return;
        if (round && flat) {
            const int more = qMax(0, qMin(r.width(), r.height()) / 2 - 2);
            p->save();
            p->setClipRect(r, Qt::IntersectClip);
            strip(p, r.adjusted(flat & Qt::LeftEdge ? -more : 0, flat & Qt::TopEdge ? -more : 0, flat & Qt::RightEdge ? more : 0, flat & Qt::BottomEdge ? more : 0), c, true);
            p->restore();
            return;
        }
        if (!round)
            return p->fillRect(r, c);
        p->save();
        p->setRenderHint(QPainter::Antialiasing);
        p->setPen(Qt::NoPen);
        p->setBrush(c);
        const qreal half = qMin(r.width(), r.height()) / 2.0;
        p->drawRoundedRect(r, half, half);
        p->restore();
    }

    static QRect thin(const QStyleOption *o)
    {
        const QRect r = o->rect;
        const int thick = number("progress.track", BarThick);
        return o->state & State_Horizontal ? QRect(r.left(), r.center().y() - thick / 2 + 1, r.width(), thick)
                                           : QRect(r.center().x() - thick / 2 + 1, r.top(), thick, r.height());
    }

    // from the left, or from the bottom; the other way round when the bar says so
    static bool backward(const QStyleOptionProgressBar *o)
    {
        return o->state & State_Horizontal ? (o->direction == Qt::RightToLeft) != o->invertedAppearance : !o->invertedAppearance;
    }

    // the room along the track and how much of it is done
    static std::pair<int, int> part(const QStyleOptionProgressBar *o, const QRect &track)
    {
        const int room = o->state & State_Horizontal ? track.width() : track.height();
        const bool known = o->maximum > o->minimum;
        return {room, known ? int(room * qBound(0.0, (double(o->progress) - o->minimum) / (double(o->maximum) - o->minimum), 1.0)) : 0};
    }

    void drawProgress(const QStyleOptionProgressBar *o, QPainter *p, const QWidget *w) const
    {
        const bool lying = o->state & State_Horizontal;
        const QRect track = thin(o);
        const auto [room, done] = part(o, track);
        const bool back = backward(o);
        int from = 0, size = done;
        if (o->minimum == 0 && o->maximum == 0) {
            size = qMax(qMin(32, room), room * 28 / 100);
            const bool moves = proxy()->styleHint(SH_Widget_Animation_Duration, o, w) > 0;
            from = moves ? int((QDateTime::currentMSecsSinceEpoch() % 1400) / 1400.0 * (room + size)) - size : (room - size) / 2;
            if (moves && w)     // drawn again only as long as it is drawn: a hidden bar costs nothing
                QTimer::singleShot(33, w, [w = QPointer<QWidget>(const_cast<QWidget *>(w))] { if (w) w->update(); });
        }
        const int end = qMin(room, from + size);
        from = qMax(0, from);
        if (end <= from)
            return;
        const int at = back ? room - end : from;
        const bool on = o->state & State_Enabled;
        const QColor ink = o->palette.color(on ? QPalette::Active : QPalette::Disabled, QPalette::WindowText);
        strip(p, lying ? QRect(track.left() + at, track.top(), end - from, track.height()) : QRect(track.left(), track.top() + at, track.width(), end - from),
              on ? colour("progress.fill", ink) : ink, flag("progress.round", false));
    }

    // as the shell's sliders are (TickRuler): where the values are few, a tick for each, else a solid track
    void drawSlider(const QStyleOptionSlider *o, QPainter *p, const QWidget *w) const
    {
        const QColor win = o->palette.color(QPalette::Window), ink = o->palette.color(QPalette::WindowText);
        const bool on = o->state & State_Enabled, lying = o->orientation == Qt::Horizontal;
        const bool lively = on && (o->state & (State_MouseOver | State_HasFocus | State_Sunken));
        const QRect r = o->rect, handle = proxy()->subControlRect(CC_Slider, o, SC_SliderHandle, w);
        const QRect groove = proxy()->subControlRect(CC_Slider, o, SC_SliderGroove, w);
        const int half = (lying ? handle.width() : handle.height()) / 2;
        const int mark = lying ? handle.center().x() : handle.center().y(), mid = lying ? handle.center().y() : handle.center().x();
        const int begin = (lying ? r.left() : r.top()) + half, end = (lying ? r.right() : r.bottom()) - half;
        const int room = lying ? r.height() : r.width();
        const auto place = [&](int at, int thick, int tall) {
            return lying ? QRect(at, mid - tall / 2, thick, tall) : QRect(mid - tall / 2, at, tall, thick);
        };
        const int track = qMin(room, number("slider.track", 8));
        const QString thumb = Parts.value(QStringLiteral("slider.thumb"), QStringLiteral("bar"));
        const bool bar = thumb == QLatin1String("bar"), pill = thumb == QLatin1String("pill");
        const bool narrow = bar || pill;    // as long along the track as thumb_width says
        const QColor lit = on ? colour("slider.fill", ink) : colour("slider.off.fill", mix(win, ink, .4));
        const QColor rest = on ? colour("slider.line", mix(win, ink, .22)) : colour("slider.off.line", mix(win, ink, .22));
        if (o->subControls & SC_SliderGroove && groove.isValid()) {
            const bool ruled = flag("slider.ticks", true);
            const int range = o->maximum - o->minimum;
            const int steps = o->singleStep > 0 && range % o->singleStep == 0 ? range / o->singleStep : 0;
            if (ruled && steps > 0 && (end - begin) / steps >= qMax(2, number("slider.gap", 8))) {
                for (int i = 0; i <= steps; i++) {
                    const int at = begin + qRound(i * double(end - begin) / steps);
                    p->fillRect(place(at, 1, track), (at <= mark) != o->upsideDown ? lit : rest);
                }
            } else {
                const int thick = ruled ? qMax(2, qRound(track / 2.0)) : track;
                const bool round = flag("slider.round", false);
                const int split = thumb == QLatin1String("none") ? 0 : number("slider.split", 0);
                if (split > 0) {
                    const int away = ((narrow ? number("slider.thumb_width", 3) : number("slider.thumb_size", 14)) + 1) / 2 + split;
                    const Qt::Edges before = lying ? Qt::RightEdge : Qt::BottomEdge, after = lying ? Qt::LeftEdge : Qt::TopEdge;
                    strip(p, place(begin, mark - away - begin + 1, thick), o->upsideDown ? rest : lit, round, before);
                    strip(p, place(mark + away, end - mark - away + 1, thick), o->upsideDown ? lit : rest, round, after);
                } else {
                    strip(p, place(begin, end - begin + 1, thick), rest, round);
                    const int from = o->upsideDown ? mark : begin, to = o->upsideDown ? end : mark;
                    strip(p, place(from, to - from + 1, thick), lit, round);
                }
            }
        }
        if (o->subControls & SC_SliderHandle && thumb != QLatin1String("none")) {
            const int tall = qMin(room, lively ? number("slider.hover.thumb_size", 18) : number("slider.thumb_size", 14));
            const QColor c = on ? colour("slider.thumb_color", ink) : colour("slider.off.thumb_color", mix(win, ink, .4));
            const int thick = narrow ? number("slider.thumb_width", 3) : tall;
            // a pill fills its handle's rectangle: centred on the mark it would be a pixel out at the ends
            const int from = pill ? (lying ? handle.left() : handle.top()) : mark - thick / 2;
            strip(p, place(from, thick, tall), c, bar ? flag("slider.round", false) : pill || thumb == QLatin1String("round"));
        }
    }

    void drawScrollBar(const QStyleOptionSlider *o, QPainter *p, const QWidget *w) const
    {
        const QWidget *area = w && w->parentWidget() ? w->parentWidget()->parentWidget() : nullptr;
        const QColor under = o->palette.color(qobject_cast<const QAbstractScrollArea *>(area) ? QPalette::Base : QPalette::Window);
        const QColor ink = o->palette.color(QPalette::WindowText);
        if (w)      // a bar that a Qt Quick program shows has the page behind it
            p->fillRect(o->rect, under);
        if (o->maximum <= o->minimum || !(o->state & State_Enabled))
            return;
        const bool held = (o->activeSubControls & SC_ScrollBarSlider) && (o->state & State_Sunken);
        const bool hover = o->state & State_MouseOver;
        const int rest = number("scroll.track", 4), thick = qMin<int>(ScrollThick, held || hover ? rest + 2 : rest);
        const QRect r = proxy()->subControlRect(CC_ScrollBar, o, SC_ScrollBarSlider, w);
        const QColor fill = colour("scroll.fill", ink);
        strip(p, o->orientation == Qt::Horizontal ? QRect(r.left(), r.center().y() - thick / 2 + 1, r.width(), thick)
                                                  : QRect(r.center().x() - thick / 2 + 1, r.top(), thick, r.height()),
              mix(under, fill, held ? .8 : hover ? .55 : .3), flag("scroll.round", false));
    }

    // the frame of what is typed into, where Qt does not ask for PE_PanelLineEdit
    static void drawField(const QStyleOption *o, QPainter *p)
    {
        const QColor win = o->palette.color(QPalette::Window), ink = o->palette.color(QPalette::WindowText);
        const bool focus = o->state & State_HasFocus, hover = (o->state & State_Enabled) && (o->state & State_MouseOver);
        const char *state = focus ? "focus" : hover ? "hover" : "";
        box(p, o->rect, look("field.fill", state, o->palette.color(QPalette::Base)), look("field.line", state, mix(win, ink, focus ? .45 : .17)),
            corner("field.radius", Radius));
    }

    void drawSpinBox(const QStyleOptionSpinBox *o, QPainter *p, const QWidget *w) const
    {
        const QColor win = o->palette.color(QPalette::Window), ink = o->palette.color(QPalette::WindowText);
        const bool on = o->state & State_Enabled;
        if (o->frame)
            drawField(o, p);
        if (o->buttonSymbols == QAbstractSpinBox::NoButtons)
            return;
        for (const SubControl c : {SC_SpinBoxUp, SC_SpinBoxDown}) {
            const bool can = on && (o->stepEnabled & (c == SC_SpinBoxUp ? QAbstractSpinBox::StepUpEnabled : QAbstractSpinBox::StepDownEnabled));
            const bool lively = can && (o->activeSubControls & c) && (o->state & (State_MouseOver | State_Sunken));
            const QPointF m = QRectF(proxy()->subControlRect(CC_SpinBox, o, c, w)).center();
            const QColor c2 = mix(win, ink, lively ? 1 : can ? .6 : .25);
            if (o->buttonSymbols == QAbstractSpinBox::PlusMinus) {
                p->fillRect(QRectF(m.x() - 3.5, m.y() - .5, 7, 1), c2);
                if (c == SC_SpinBoxUp)
                    p->fillRect(QRectF(m.x() - .5, m.y() - 3.5, 1, 7), c2);
            } else {
                chevron(p, m, c2, c == SC_SpinBoxUp ? 180 : 0);
            }
        }
    }

    // a scroll bar is only its thumb: no arrows at the ends
    QRect subControlRect(ComplexControl c, const QStyleOptionComplex *o, SubControl s, const QWidget *w) const override
    {
        const auto *b = qstyleoption_cast<const QStyleOptionSlider *>(o);
        if (c != CC_ScrollBar || !b) {
            const QRect r = QProxyStyle::subControlRect(c, o, s, w);
            const auto *spin = qstyleoption_cast<const QStyleOptionSpinBox *>(o);
            const auto *combo = qstyleoption_cast<const QStyleOptionComboBox *>(o);
            const bool words = (spin && spin->frame && c == CC_SpinBox && s == SC_SpinBoxEditField)
                || (combo && combo->frame && c == CC_ComboBox && s == SC_ComboBoxEditField);
            return !words ? r : o->direction == Qt::RightToLeft ? r.adjusted(0, 0, -FieldPad, 0) : r.adjusted(FieldPad, 0, 0, 0);
        }
        const bool lying = b->orientation == Qt::Horizontal;
        const int room = lying ? b->rect.width() : b->rect.height();
        const qint64 range = qint64(b->maximum) - b->minimum;
        int size = room;
        if (range > 0)
            size = qMin(room, qMax<int>(proxy()->pixelMetric(PM_ScrollBarSliderMin, o, w), int(qint64(b->pageStep) * room / qMax<qint64>(1, range + b->pageStep))));
        const int at = sliderPositionFromValue(b->minimum, b->maximum, b->sliderPosition, room - size, b->upsideDown);
        const auto part = [&](int from, int length) {
            const QRect r = lying ? QRect(b->rect.left() + from, b->rect.top(), length, b->rect.height())
                                  : QRect(b->rect.left(), b->rect.top() + from, b->rect.width(), length);
            return visualRect(b->direction, b->rect, r);
        };
        switch (s) {
        case SC_ScrollBarGroove: return part(0, room);
        case SC_ScrollBarSlider: return part(at, size);
        case SC_ScrollBarSubPage: return part(0, at);
        case SC_ScrollBarAddPage: return part(at + size, room - at - size);
        default: return QRect();
        }
    }

    // the words of a progress bar stand after it, not on it
    QRect subElementRect(SubElement e, const QStyleOption *o, const QWidget *w) const override
    {
        if (const auto *f = qstyleoption_cast<const QStyleOptionFrame *>(o); f && e == SE_LineEditContents && f->lineWidth > 0)
            return QProxyStyle::subElementRect(e, o, w).adjusted(FieldPad, 0, -FieldPad, 0);
        const auto *b = qstyleoption_cast<const QStyleOptionProgressBar *>(o);
        if (!b || (e != SE_ProgressBarGroove && e != SE_ProgressBarContents && e != SE_ProgressBarLabel))
            return QProxyStyle::subElementRect(e, o, w);
        const bool words = b->textVisible && (b->state & State_Horizontal) && !b->text.isEmpty();
        const int room = words ? qMin(b->rect.width() / 2, qMax(b->fontMetrics.horizontalAdvance(b->text), b->fontMetrics.horizontalAdvance(QStringLiteral("100%"))) + 10) : 0;
        QRect r = b->rect;
        if (e == SE_ProgressBarLabel)
            r.setLeft(r.right() - room + 1);
        else
            r.setWidth(r.width() - room);
        return visualRect(b->direction, b->rect, r);
    }

    // `list`: a row of a combo box, whose chosen one is bold with a tick at its end
    void drawMenuRow(const QStyleOptionMenuItem *m, QPainter *p, bool list) const
    {
        const QColor win = m->palette.color(QPalette::Window), ink = m->palette.color(QPalette::WindowText);
        const QColor dim = mix(win, ink, .72), faint = mix(win, ink, .4);
        const bool on = m->state & State_Enabled, rtl = m->direction == Qt::RightToLeft;
        const QRect r = m->rect;
        const auto at = [&](const QRect &own) { return visualRect(m->direction, r, own); };
        const int side = rtl ? Qt::AlignRight : Qt::AlignLeft, other = rtl ? Qt::AlignLeft : Qt::AlignRight;
        p->save();
        if (m->menuItemType == QStyleOptionMenuItem::Separator) {
            QRect rule = r.adjusted(MenuEdge, 0, -MenuEdge, 0);
            if (!m->text.isEmpty()) {
                QFont f = m->font;
                f.setCapitalization(QFont::AllUppercase);
                f.setPointSizeF(f.pointSizeF() * .85);
                p->setFont(f);
                p->setPen(dim);
                p->drawText(at(rule), side | Qt::AlignVCenter | Qt::TextSingleLine, m->text);
                rule.setLeft(rule.left() + QFontMetrics(f).horizontalAdvance(m->text.toUpper()) + 10);
            }
            p->fillRect(at(QRect(rule.left(), r.center().y(), rule.width(), 1)), mix(win, ink, .17));
            p->restore();
            return;
        }
        if (on && (m->state & State_Selected))
            box(p, list ? r.adjusted(MenuPad, 0, -MenuPad, 0) : r, look("row.fill", m->state & State_Sunken ? "press" : "hover", mix(win, ink, m->state & State_Sunken ? .2 : .12)),
                QColor(), corner("row.radius", Radius));
        // the lead: a mark or a picture; with both, the mark is the frame of the picture
        const bool marked = !list && m->checkType != QStyleOptionMenuItem::NotCheckable;
        int x = r.left() + MenuEdge + (list ? MenuPad : 0);
        const bool lead = list ? !m->icon.isNull() : m->menuHasCheckableItems || m->maxIconWidth > 0;
        const QRect spot(x, r.center().y() - 8, 17, 17);
        if (marked && m->icon.isNull()) {
            QStyleOption mark = *m;
            mark.rect = at(spot);
            mark.state = (on ? State_Enabled : State_None) | (m->checked ? State_On : State_Off);
            if (!on)
                p->setOpacity(.45);
            proxy()->drawPrimitive(m->checkType == QStyleOptionMenuItem::Exclusive ? PE_IndicatorRadioButton : PE_IndicatorCheckBox, &mark, p, nullptr);
            p->setOpacity(1);
        } else if (!m->icon.isNull()) {
            if (marked && m->checked)
                box(p, at(spot.adjusted(-3, -3, 3, 3)), mix(win, ink, .2), mix(win, ink, .45), 4);
            m->icon.paint(p, at(spot).adjusted(0, 0, -1, -1), Qt::AlignCenter, on ? QIcon::Normal : QIcon::Disabled);
        }
        x += lead ? MenuLead : 0;
        const int tab = m->text.indexOf(QLatin1Char('\t'));
        const bool sub = m->menuItemType == QStyleOptionMenuItem::SubMenu;
        const int end = r.right() - MenuEdge - (list ? MenuPad : 0);
        QRect words(x, r.top(), end - x, r.height());
        QFont f = m->font;
        if (m->menuItemType == QStyleOptionMenuItem::DefaultItem || (list && m->checked))
            f.setWeight(QFont::DemiBold);
        if (tab >= 0) {
            QFont keys = m->font;
            keys.setPointSizeF(keys.pointSizeF() * .9);
            p->setFont(keys);
            p->setPen(on ? dim : faint);
            p->drawText(at(words), other | Qt::AlignVCenter | Qt::TextSingleLine, m->text.mid(tab + 1));
            words.setRight(end - QFontMetrics(keys).horizontalAdvance(m->text.mid(tab + 1)) - 12);
        } else if (sub || (list && m->checked)) {
            words.setRight(end - 16);
        }
        if (list && m->checked)
            tick(p, at(QRect(end - 13, r.center().y() - 6, 13, 13)), ink);
        p->setFont(f);
        p->setPen(on ? look("row.text", stateOf(list && m->checked, false, m->state & State_Selected), ink) : faint);
        p->drawText(at(words), side | Qt::AlignVCenter | Qt::TextSingleLine | Qt::TextHideMnemonic, m->text.left(tab));
        if (sub)
            chevron(p, QRectF(at(QRect(end - 8, r.top(), 8, r.height()))).center(), on ? dim : faint, rtl ? 90 : -90);
        p->restore();
    }

    void drawComplexControl(ComplexControl c, const QStyleOptionComplex *o, QPainter *p, const QWidget *w) const override
    {
        if (const auto *s = qstyleoption_cast<const QStyleOptionSlider *>(o); s && c == CC_Slider)
            return drawSlider(s, p, w);
        else if (s && c == CC_ScrollBar)
            return drawScrollBar(s, p, w);
        if (const auto *s = qstyleoption_cast<const QStyleOptionSpinBox *>(o); s && c == CC_SpinBox)
            return drawSpinBox(s, p, w);
        const auto *b = qstyleoption_cast<const QStyleOptionComboBox *>(o);
        if (c != CC_ComboBox || !b || !b->frame) {
            QProxyStyle::drawComplexControl(c, o, p, w);
            return;
        }
        const QPalette &pal = o->palette;
        const QColor win = pal.color(QPalette::Window), ink = pal.color(QPalette::WindowText), button = pal.color(QPalette::Button);
        const bool on = o->state & State_Enabled, hover = on && (o->state & State_MouseOver);
        const bool down = o->state & (State_Sunken | State_On);
        const char *state = stateOf(false, down, hover);
        if (b->editable)
            drawField(o, p);
        else
            box(p, o->rect, look("button.fill", state, down ? mix(button, ink, .14) : hover ? mix(button, ink, .07) : button),
                o->state & State_HasFocus ? colour("button.mark", mix(win, ink, .45)) : look("button.line", state, mix(win, ink, .17)),
                corner("button.radius", Radius));
        const QPointF m = QRectF(proxy()->subControlRect(CC_ComboBox, o, SC_ComboBoxArrow, w)).center();
        chevron(p, m, pal.color(QPalette::ButtonText));
    }

    int pixelMetric(PixelMetric m, const QStyleOption *o, const QWidget *w) const override
    {
        switch (m) {
        case PM_LayoutLeftMargin:
        case PM_LayoutTopMargin:
        case PM_LayoutRightMargin:
        case PM_LayoutBottomMargin:
            if (w && w->isWindow())
                return 18;
            break;
        case PM_MenuPanelWidth:
            return 0;
        case PM_MenuHMargin:
            return MenuPad;
        case PM_MenuVMargin:        // Qt paints the rows of a combo box edge to edge: they begin where the corner ends
            return w && (w->inherits("QComboBoxPrivateContainer") || w->inherits("QComboBox")) ? qMax<int>(MenuPad, qCeil(qMin(16.0, corner("material.menu.radius", Radius / .6)))) : MenuPad;
        case PM_SubMenuOverlap:
            return -2;
        case PM_ScrollBarExtent:
            return ScrollThick;
        case PM_ScrollBarSliderMin:
            return 32;
        case PM_SliderLength:       // a pill is wider than Fusion's handle: the groove, the value and the pointer have to count it
            if (Parts.value(QStringLiteral("slider.thumb")) == QLatin1String("pill"))
                return number("slider.thumb_width", 3);
            break;
        case PM_ButtonShiftHorizontal:
        case PM_ButtonShiftVertical:
            return 0;
        case PM_IndicatorWidth:
        case PM_IndicatorHeight:
        case PM_ExclusiveIndicatorWidth:
        case PM_ExclusiveIndicatorHeight:
            return qBound(10, number("check.size", 16), 32) + 2;
        default:
            break;
        }
        return QProxyStyle::pixelMetric(m, o, w);
    }

    QSize sizeFromContents(ContentsType t, const QStyleOption *o, const QSize &s, const QWidget *w) const override
    {
        if (const auto *m = qstyleoption_cast<const QStyleOptionMenuItem *>(o); t == CT_MenuItem && m) {
            if (m->menuItemType == QStyleOptionMenuItem::Separator)
                return QSize(m->text.isEmpty() ? 1 : m->fontMetrics.horizontalAdvance(m->text) + 60, m->text.isEmpty() ? MenuLineHeight : rowHeight() - 6);
            // the column of the shortcuts is added by QMenu itself; what is left at the end parts them, or holds the chevron
            const bool lead = m->menuHasCheckableItems || m->maxIconWidth > 0;
            const QFontMetrics fm(m->font);
            const int words = fm.boundingRect(QRect(), Qt::TextSingleLine | Qt::TextHideMnemonic, m->text.section(QLatin1Char('\t'), 0, 0)).width();
            return QSize(2 * MenuEdge + (lead ? MenuLead : 0) + words + 28, rowHeight());
        }
        if (t == CT_MenuBarItem)
            return QSize(s.width() + 18, qMax(s.height() + 10, 28));
        QSize size = QProxyStyle::sizeFromContents(t, o, s, w);
        const auto *b = qstyleoption_cast<const QStyleOptionButton *>(o);
        if (t == CT_PushButton && b && !b->icon.isNull() && inButtonBox(w))
            size.rwidth() -= b->iconSize.width();
        const auto *f = qstyleoption_cast<const QStyleOptionFrame *>(o);
        if (t == CT_ComboBox || t == CT_SpinBox || (t == CT_LineEdit && f && f->lineWidth > 0))
            size = QSize(size.width() + (t == CT_LineEdit ? 2 : 1) * FieldPad, qMax<int>(size.height(), number("size.control", FieldHeight)));
        if (t == CT_PushButton)
            size = QSize(size.width() + 12, qMax(size.height(), 32));
        return size;
    }

    int styleHint(StyleHint h, const QStyleOption *o, const QWidget *w, QStyleHintReturn *r) const override
    {
        if (h == SH_DialogButtonBox_ButtonsHaveIcons)
            return 0;
        if (h == SH_UnderlineShortcut)
            return 0;
        return QProxyStyle::styleHint(h, o, w, r);
    }

    using QProxyStyle::polish;
    void polish(QWidget *w) override
    {
        QProxyStyle::polish(w);
        // the corners of a menu are cut or round: what lies outside them is not the menu's. The list of an editable combo box
        // is no menu to Qt but a plain list, and stays one
        const auto *combo = w->inherits("QComboBoxPrivateContainer") ? qobject_cast<QComboBox *>(w->parentWidget()) : nullptr;
        if (qobject_cast<QMenu *>(w) || w->inherits("QTipLabel") || (combo && !combo->isEditable()))
            w->setAttribute(Qt::WA_TranslucentBackground);
        if (auto *list = w->inherits("QComboBoxListView") ? static_cast<QAbstractItemView *>(w) : nullptr;
            list && list->window()->testAttribute(Qt::WA_TranslucentBackground))
            list->viewport()->setAutoFillBackground(false);
        if (qobject_cast<QAbstractButton *>(w) || qobject_cast<QAbstractSlider *>(w) || qobject_cast<QAbstractSpinBox *>(w))
            w->setAttribute(Qt::WA_Hover);
        // semibold labels, as on the shell's buttons
        if (auto *b = qobject_cast<QPushButton *>(w); b && inButtonBox(b)) {
            QFont f = b->font();
            f.setWeight(QFont::DemiBold);
            b->setFont(f);
        }
        // the big question or warning sign of a message box (KDE's and Qt's own)
        if (auto *l = qobject_cast<QLabel *>(w); l && !l->pixmap().isNull()
            && (l->window()->inherits("KMessageDialog") || l->window()->inherits("QMessageBox")))
            l->setMaximumSize(0, 0);
    }
};
}

class KvartsStylePlugin : public QStylePlugin
{
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QStyleFactoryInterface_iid FILE "kvarts-style.json")
public:
    QStyle *create(const QString &key) override
    {
        return key.compare(QLatin1String("KvartsUI"), Qt::CaseInsensitive) == 0 ? new KvartsStyle : nullptr;
    }
};

#include "kvarts-style.moc"
