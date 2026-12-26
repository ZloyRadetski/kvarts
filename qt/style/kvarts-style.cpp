// The Kvarts widget style for Qt programs (their dialogs, buttons, fields): Fusion with flat, rounded, hairline
// controls. Dialogs look like the shell's own cards: no icons, capital button labels, the default one filled.
// It has no colours of its own — everything is mixed from the palette, which kvarts-look writes from
// the theme. The shape of the corners comes the same way: [Kvarts] Cut and Radius in kdeglobals.
#include <QAbstractButton>
#include <QAbstractItemView>
#include <QAbstractScrollArea>
#include <QAbstractSlider>
#include <QAbstractSpinBox>
#include <QComboBox>
#include <QDateTime>
#include <QDialogButtonBox>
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

namespace {
qreal Radius = 6;
bool Cut = false;

void readShape()
{
    const QSettings s(QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) + QStringLiteral("/kdeglobals"),
                      QSettings::IniFormat);
    Cut = s.value(QStringLiteral("Kvarts/Cut"), 0).toDouble() > 0;
    Radius = qBound(0.0, s.value(QStringLiteral("Kvarts/Radius"), 6).toDouble(), 12.0);
}

QColor mix(const QColor &a, const QColor &b, qreal t)
{
    return QColor::fromRgbF(a.redF() * (1 - t) + b.redF() * t, a.greenF() * (1 - t) + b.greenF() * t,
                            a.blueF() * (1 - t) + b.blueF() * t);
}

void box(QPainter *p, const QRect &r, const QColor &fill, const QColor &edge, qreal radius = Radius, bool round = false)
{
    p->save();
    p->setRenderHint(QPainter::Antialiasing);
    p->setPen(edge.isValid() ? QPen(edge, 1) : QPen(Qt::NoPen));
    p->setBrush(fill.isValid() ? QBrush(fill) : QBrush(Qt::NoBrush));
    const QRectF f = QRectF(r).adjusted(.5, .5, -.5, -.5);
    const qreal c = qMin(radius, qMin(f.width(), f.height()) / 3);
    if (!Cut || round || c <= 0)
        p->drawRoundedRect(f, radius, radius);
    else
        p->drawPolygon(QPolygonF({{f.left() + c, f.top()}, {f.right() - c, f.top()}, {f.right(), f.top() + c},
                                  {f.right(), f.bottom() - c}, {f.right() - c, f.bottom()}, {f.left() + c, f.bottom()},
                                  {f.left(), f.bottom() - c}, {f.left(), f.top() + c}}));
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

bool inButtonBox(const QWidget *w) { return w && qobject_cast<const QDialogButtonBox *>(w->parentWidget()); }

class KvartsStyle : public QProxyStyle
{
public:
    KvartsStyle() : QProxyStyle(QStyleFactory::create(QStringLiteral("Fusion"))) { readShape(); }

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
            if (b && (b->features & QStyleOptionButton::Flat) && !down && !hover)
                return;
            if (main && on && inButtonBox(w)) {
                box(p, o->rect, down ? mix(ink, win, .2) : hover ? mix(ink, win, .1) : ink, ink);
                return;
            }
            box(p, o->rect, down ? mix(button, ink, .14) : hover ? mix(button, ink, .07) : button,
                focus || main ? strong : line);
            return;
        }
        case PE_PanelButtonTool:
            if (down || hover)
                box(p, o->rect, mix(button, ink, down ? .14 : .07), line);
            return;
        case PE_PanelMenu:
            box(p, o->rect, win, line, Radius / .6);
            return;
        case PE_FrameMenu:
            return;
        case PE_PanelTipLabel:
            box(p, o->rect, pal.color(QPalette::ToolTipBase), mix(pal.color(QPalette::ToolTipBase), pal.color(QPalette::ToolTipText), .25));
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
                box(p, o->rect, pal.color(o->state & State_Active ? QPalette::Active : QPalette::Inactive, QPalette::Highlight), QColor());
            else if (hover)
                box(p, o->rect, mix(pal.color(QPalette::Base), pal.color(QPalette::Text), .08), QColor());
            return;
        }
        case PE_FrameDefaultButton:
        case PE_FrameFocusRect:
            return;
        case PE_IndicatorCheckBox:
        case PE_IndicatorRadioButton: {
            const bool radio = el == PE_IndicatorRadioButton;
            const QRect r = o->rect.adjusted(1, 1, -1, -1);
            const qreal round = radio ? r.width() / 2.0 : Cut ? 2.5 : 4;
            const bool set = o->state & (State_On | State_NoChange);
            box(p, r, set ? ink : pal.color(QPalette::Base), set ? ink : hover || focus ? strong : mix(win, ink, .3), round, radio);
            if (!set)
                return;
            p->save();
            p->setRenderHint(QPainter::Antialiasing);
            p->setPen(QPen(win, 2, Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin));
            const QRectF f(r);
            auto at = [&f](qreal x, qreal y) { return QPointF(f.x() + f.width() * x, f.y() + f.height() * y); };
            if (radio) {
                p->setPen(Qt::NoPen);
                p->setBrush(win);
                p->drawEllipse(f.center(), f.width() * .2, f.height() * .2);
            } else if (o->state & State_NoChange) {
                p->drawLine(at(.27, .5), at(.73, .5));
            } else {
                tick(p, f, win);
            }
            p->restore();
            return;
        }
        case PE_PanelLineEdit: {
            const auto *f = qstyleoption_cast<const QStyleOptionFrame *>(o);
            const bool framed = f && f->lineWidth > 0;
            box(p, o->rect, pal.color(QPalette::Base), framed ? (focus ? strong : line) : QColor(), framed ? Radius : 0);
            return;
        }
        case PE_FrameLineEdit:
            box(p, o->rect, QColor(), focus ? strong : line);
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
        if (el == CE_PushButtonLabel && b && inButtonBox(w)) {
            QStyleOptionButton own = *b;
            own.icon = QIcon();
            if ((b->features & QStyleOptionButton::DefaultButton) && (b->state & State_Enabled))
                own.palette.setColor(QPalette::ButtonText, b->palette.color(QPalette::Window));
            QProxyStyle::drawControl(el, &own, p, w);
            return;
        }
        // a tab over its page: the chosen one is raised, the others are only words
        const auto *t = qstyleoption_cast<const QStyleOptionTab *>(o);
        if (el == CE_TabBarTabShape && t) {
            const QColor win = o->palette.color(QPalette::Window), ink = o->palette.color(QPalette::WindowText);
            const bool chosen = o->state & State_Selected, hover = (o->state & State_Enabled) && (o->state & State_MouseOver);
            if (chosen || hover)
                box(p, o->rect.adjusted(1, 1, -1, -1), mix(win, ink, chosen ? .12 : .06), chosen ? mix(win, ink, .3) : QColor());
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
            p->fillRect(thin(o), mix(win, ink, .17));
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
                box(p, o->rect.adjusted(1, 2, -1, -2), mix(win, ink, m->state & State_Sunken ? .2 : .12), QColor());
            proxy()->drawItemText(p, o->rect, Qt::AlignCenter | Qt::TextHideMnemonic | Qt::TextSingleLine, o->palette,
                                  m->state & State_Enabled, m->text, QPalette::WindowText);
            return;
        }
        QProxyStyle::drawControl(el, o, p, w);
    }

    static QRect thin(const QStyleOption *o)
    {
        const QRect r = o->rect;
        return o->state & State_Horizontal ? QRect(r.left(), r.center().y() - BarThick / 2 + 1, r.width(), BarThick)
                                           : QRect(r.center().x() - BarThick / 2 + 1, r.top(), BarThick, r.height());
    }

    void drawProgress(const QStyleOptionProgressBar *o, QPainter *p, const QWidget *w) const
    {
        const bool lying = o->state & State_Horizontal;
        const QRect track = thin(o);
        const int room = lying ? track.width() : track.height();
        // from the left, or from the bottom; the other way round when the bar says so
        const bool back = lying ? (o->direction == Qt::RightToLeft) != o->invertedAppearance : !o->invertedAppearance;
        int from = 0, size = 0;
        if (o->minimum == 0 && o->maximum == 0) {
            size = qMax(qMin(32, room), room * 28 / 100);
            const bool moves = proxy()->styleHint(SH_Widget_Animation_Duration, o, w) > 0;
            from = moves ? int((QDateTime::currentMSecsSinceEpoch() % 1400) / 1400.0 * (room + size)) - size : (room - size) / 2;
            if (moves && w)     // drawn again only as long as it is drawn: a hidden bar costs nothing
                QTimer::singleShot(33, w, [w = QPointer<QWidget>(const_cast<QWidget *>(w))] { if (w) w->update(); });
        } else if (o->maximum > o->minimum) {
            size = int(room * qBound(0.0, (double(o->progress) - o->minimum) / (double(o->maximum) - o->minimum), 1.0));
        }
        const int end = qMin(room, from + size);
        from = qMax(0, from);
        if (end <= from)
            return;
        const int at = back ? room - end : from;
        p->fillRect(lying ? QRect(track.left() + at, track.top(), end - from, BarThick) : QRect(track.left(), track.top() + at, BarThick, end - from),
                    o->palette.color(o->state & State_Enabled ? QPalette::Active : QPalette::Disabled, QPalette::WindowText));
    }

    // a ruler, as the shell's sliders are (TickRuler): the ticks up to the mark are lit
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
        const auto bar = [&](int at, int thick, int tall, const QColor &c) {
            p->fillRect(lying ? QRect(at, mid - tall / 2, thick, tall) : QRect(mid - tall / 2, at, tall, thick), c);
        };
        if (o->subControls & SC_SliderGroove && groove.isValid()) {
            for (int at = begin, i = 0; at <= end; at += 6, i++)
                bar(at, 1, i % 5 ? 5 : 8, (at <= mark) != o->upsideDown ? mix(win, ink, on ? 1 : .4) : mix(win, ink, .22));
        }
        if (o->subControls & SC_SliderHandle)
            bar(mark - 1, 3, lively ? 18 : 14, on ? ink : mix(win, ink, .4));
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
        const int thick = held || hover ? 6 : 4;
        const QRect r = proxy()->subControlRect(CC_ScrollBar, o, SC_ScrollBarSlider, w);
        p->fillRect(o->orientation == Qt::Horizontal ? QRect(r.left(), r.center().y() - thick / 2 + 1, r.width(), thick)
                                                     : QRect(r.center().x() - thick / 2 + 1, r.top(), thick, r.height()),
                    mix(under, ink, held ? .8 : hover ? .55 : .3));
    }

    void drawSpinBox(const QStyleOptionSpinBox *o, QPainter *p, const QWidget *w) const
    {
        const QColor win = o->palette.color(QPalette::Window), ink = o->palette.color(QPalette::WindowText);
        const bool on = o->state & State_Enabled;
        if (o->frame)
            box(p, o->rect, o->palette.color(QPalette::Base), mix(win, ink, o->state & State_HasFocus ? .45 : .17));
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
            box(p, list ? r.adjusted(MenuPad, 0, -MenuPad, 0) : r, mix(win, ink, m->state & State_Sunken ? .2 : .12), QColor());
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
        p->setPen(on ? ink : faint);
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
        box(p, o->rect, b->editable ? pal.color(QPalette::Base) : down ? mix(button, ink, .14) : hover ? mix(button, ink, .07) : button,
            mix(win, ink, o->state & State_HasFocus ? .45 : .17));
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
            return w && (w->inherits("QComboBoxPrivateContainer") || w->inherits("QComboBox")) ? qMax<int>(MenuPad, qCeil(Radius / .6)) : MenuPad;
        case PM_SubMenuOverlap:
            return -2;
        case PM_ScrollBarExtent:
            return ScrollThick;
        case PM_ScrollBarSliderMin:
            return 32;
        case PM_ButtonShiftHorizontal:
        case PM_ButtonShiftVertical:
            return 0;
        case PM_IndicatorWidth:
        case PM_IndicatorHeight:
        case PM_ExclusiveIndicatorWidth:
        case PM_ExclusiveIndicatorHeight:
            return 18;
        default:
            break;
        }
        return QProxyStyle::pixelMetric(m, o, w);
    }

    QSize sizeFromContents(ContentsType t, const QStyleOption *o, const QSize &s, const QWidget *w) const override
    {
        if (const auto *m = qstyleoption_cast<const QStyleOptionMenuItem *>(o); t == CT_MenuItem && m) {
            if (m->menuItemType == QStyleOptionMenuItem::Separator)
                return QSize(m->text.isEmpty() ? 1 : m->fontMetrics.horizontalAdvance(m->text) + 60, m->text.isEmpty() ? MenuLineHeight : MenuRowHeight - 6);
            // the column of the shortcuts is added by QMenu itself; what is left at the end parts them, or holds the chevron
            const bool lead = m->menuHasCheckableItems || m->maxIconWidth > 0;
            const QFontMetrics fm(m->font);
            const int words = fm.boundingRect(QRect(), Qt::TextSingleLine | Qt::TextHideMnemonic, m->text.section(QLatin1Char('\t'), 0, 0)).width();
            return QSize(2 * MenuEdge + (lead ? MenuLead : 0) + words + 28, MenuRowHeight);
        }
        if (t == CT_MenuBarItem)
            return QSize(s.width() + 18, qMax(s.height() + 10, 28));
        QSize size = QProxyStyle::sizeFromContents(t, o, s, w);
        const auto *b = qstyleoption_cast<const QStyleOptionButton *>(o);
        if (t == CT_PushButton && b && !b->icon.isNull() && inButtonBox(w))
            size.rwidth() -= b->iconSize.width();
        const auto *f = qstyleoption_cast<const QStyleOptionFrame *>(o);
        if (t == CT_ComboBox || t == CT_SpinBox || (t == CT_LineEdit && f && f->lineWidth > 0))
            size = QSize(size.width() + (t == CT_LineEdit ? 2 : 1) * FieldPad, qMax<int>(size.height(), FieldHeight));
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
