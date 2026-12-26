// How the snowmen are dressed. Everything is measured in parts of the ball it sits on, so it fits any size.
// A new one: a value in Dress, a row in DRESSES, and its hat in hat() if it has its own.
#pragma once

#include "snow-balls.h"

#include <QPainter>
#include <QPainterPath>

#include <algorithm>
#include <cmath>

namespace snowmen
{

enum class Hat { None, Top, Knit, Santa, Bucket, Muffs, Bandana, Crown, Ears, Cap, Chef };
enum class Nose { Carrot, Coal, Pink };
enum class Neck { None, Scarf, Bow };

struct Dress {
    Hat hat;
    Nose nose;
    Neck neck;
    QRgb main, second; // of the hat and the scarf
    bool buttons = true, smile = true, mittens = false, broom = false;
    bool monocle = false, patch = false, shades = false, moustache = false, whiskers = false;
};

inline constexpr Dress DRESSES[] = {
    {Hat::None, Nose::Carrot, Neck::None, 0, 0, true, false}, // the plain one
    {Hat::Knit, Nose::Carrot, Neck::Scarf, 0xffc8453b, 0xfff2e6d8},
    {Hat::Top, Nose::Coal, Neck::Bow, 0xff26272e, 0xffa8323e, true, false, false, false, true, false, false, true}, // a gentleman
    {Hat::Ears, Nose::Pink, Neck::Bow, 0xff4a4d57, 0xffe58aa0, false, true, false, false, false, false, false, false, true}, // a cat
    {Hat::Santa, Nose::Carrot, Neck::None, 0xffd03a34, 0xfffafafa, true, true, true},
    {Hat::Bucket, Nose::Carrot, Neck::Scarf, 0xff6f8fa8, 0xff4f7d5a, true, true, false, true},
    {Hat::Bandana, Nose::Carrot, Neck::None, 0xff2f3340, 0xffd9b64a, true, true, false, false, false, true}, // a pirate
    {Hat::Muffs, Nose::Carrot, Neck::Scarf, 0xff5b8fd1, 0xff5b8fd1, false, true, true},
    {Hat::Cap, Nose::Carrot, Neck::None, 0xff3f9a8c, 0xfff0c04a, false, true, false, false, false, false, true},
    {Hat::Crown, Nose::Carrot, Neck::Scarf, 0xffeab72f, 0xff7a4fb0}, // a king
    {Hat::Chef, Nose::Coal, Neck::Scarf, 0xfffafafa, 0xffd9534a, true, false, false, false, false, false, false, true},
};

/// The head decides: it keeps its hat wherever it is put. One after the other, so that neighbours differ.
inline const Dress &dressOf(const snow::Ball &head)
{
    return DRESSES[size_t(std::max(0, head.id)) % std::size(DRESSES)];
}

inline constexpr double HEADROOM = 2.35; // from the middle of the head to the top of the tallest hat

inline const QColor COAL(0x2b, 0x2d, 0x33), WOOD(0x6b, 0x4a, 0x33);

inline QPen line(const QColor &c, double wide)
{
    return QPen(c, std::max(1.0, wide), Qt::SolidLine, Qt::RoundCap, Qt::RoundJoin);
}

inline void arms(QPainter &p, const QPointF &c, double r, double wave, const Dress &d)
{
    p.setBrush(Qt::NoBrush);
    for (int side : {-1, 1}) {
        // one arm waves
        const double turn = 0.45 + (side > 0 && wave > 0 ? 0.45 + 0.35 * std::sin(wave * 14) : 0);
        const auto dir = [&](double a) { return QPointF(side * std::cos(a), -std::sin(a)); };
        const QPointF from = c + dir(turn * 0.5) * r * 0.75, elbow = from + dir(turn) * r * 0.62, hand = elbow + dir(turn + 0.25) * r * 0.45;
        if (d.broom && side < 0) {
            const QPointF top = hand + QPointF(-0.1, -0.9) * r, low = hand + QPointF(0.05, 0.95) * r;
            p.setPen(line(QColor(0x9a, 0x70, 0x48), r * 0.09));
            p.drawLine(top, low);
            p.setPen(Qt::NoPen);
            p.setBrush(QColor(0xd8, 0xae, 0x5c));
            p.drawPolygon(QPolygonF{top + QPointF(-0.09, 0.05) * r, top + QPointF(0.09, 0.05) * r, top + QPointF(0.2, -0.55) * r, top + QPointF(-0.32, -0.5) * r});
            p.setBrush(Qt::NoBrush);
        }
        p.setPen(line(WOOD, r * 0.1));
        p.drawPolyline(QPolygonF{from, elbow, hand});
        if (d.mittens) {
            p.setPen(Qt::NoPen);
            p.setBrush(QColor(d.main));
            p.drawEllipse(hand, r * 0.19, r * 0.19);
            p.drawEllipse(hand + QPointF(-side * 0.16, -0.1) * r, r * 0.09, r * 0.09);
            p.setBrush(Qt::NoBrush);
            continue;
        }
        p.setPen(line(WOOD, r * 0.07));
        p.drawLine(elbow, elbow + dir(turn + 1.1) * r * 0.26);
        p.drawLine(elbow, elbow + dir(turn - 0.7) * r * 0.24);
    }
}

/// the body turns after the head, a little
inline void buttons(QPainter &p, const QPointF &c, const snow::Ball &b, const snow::Ball &head)
{
    p.setPen(Qt::NoPen);
    p.setBrush(COAL);
    for (double y : {-0.3, 0.12}) {
        p.drawEllipse(c + QPointF(head.lookX * 0.18, y) * b.r, std::max(0.9, b.r * 0.075), std::max(0.9, b.r * 0.075));
    }
}

/// between the head and the ball below
inline void neck(QPainter &p, const QPointF &c, const snow::Ball &head, const Dress &d)
{
    const double r = head.r;
    const QPointF at = c + QPointF(head.lookX * 0.08, 0.84) * r;
    p.setPen(Qt::NoPen);
    p.setBrush(QColor(d.second));
    if (d.neck == Neck::Scarf) {
        const QColor dark = QColor(d.second).darker(118);
        QPainterPath end;
        end.addRoundedRect(QRectF(at.x() + r * 0.3, at.y(), r * 0.3, r * 0.78), r * 0.06, r * 0.06);
        p.fillPath(end, dark);
        p.drawRoundedRect(QRectF(at.x() - r * 0.78, at.y() - r * 0.17, r * 1.56, r * 0.36), r * 0.18, r * 0.18);
        p.setPen(line(dark, r * 0.06));
        for (double x : {-0.45, -0.1, 0.25}) {
            p.drawLine(at + QPointF(x, -0.1) * r, at + QPointF(x + 0.07, 0.12) * r);
        }
    } else if (d.neck == Neck::Bow) {
        for (int side : {-1, 1}) {
            p.drawPolygon(QPolygonF{at, at + QPointF(side * 0.42, -0.24) * r, at + QPointF(side * 0.42, 0.24) * r});
        }
        p.setBrush(QColor(d.second).darker(125));
        p.drawEllipse(at, r * 0.11, r * 0.11);
    }
}

inline void face(QPainter &p, const QPointF &c, const snow::Ball &b, const Dress &d)
{
    const double r = b.r;
    const QPointF look(b.lookX, b.lookY), mid = c + QPointF(look.x() * 0.34, look.y() * 0.26 - 0.08) * r;
    const double eye = std::max(1.2, r * 0.13);
    QPointF eyes[2];
    for (int n : {0, 1}) {
        const int side = n ? 1 : -1;
        // the eye on the far side comes closer to the nose
        const QPointF at = eyes[n] = mid + QPointF(side * r * (0.32 - 0.07 * side * look.x()), -r * 0.16);
        if (d.shades || (d.patch && side < 0)) {
            continue;
        }
        if (b.blink < 0) {
            p.setPen(line(COAL, r * 0.08));
            p.drawLine(at - QPointF(eye, 0), at + QPointF(eye, 0));
            continue;
        }
        p.setPen(Qt::NoPen);
        p.setBrush(COAL);
        p.drawEllipse(at, eye, eye * 1.15);
        p.setBrush(QColor(255, 255, 255, 220));
        p.drawEllipse(at + QPointF(look.x() * 0.4 - 0.2, look.y() * 0.4 - 0.3) * eye, eye * 0.32, eye * 0.32);
    }
    if (d.patch) {
        p.setPen(line(COAL, r * 0.06));
        p.drawLine(eyes[0] + QPointF(-0.42, 0.12) * r, eyes[0] + QPointF(0.5, -0.3) * r);
        p.setPen(Qt::NoPen);
        p.setBrush(COAL);
        p.drawEllipse(eyes[0], r * 0.21, r * 0.2);
    }
    if (d.shades) {
        p.setPen(line(COAL, r * 0.08));
        p.drawLine(eyes[0], eyes[1]);
        p.setPen(Qt::NoPen);
        for (const QPointF &at : eyes) {
            p.setBrush(COAL);
            p.drawRoundedRect(QRectF(at.x() - r * 0.25, at.y() - r * 0.16, r * 0.5, r * 0.34), r * 0.12, r * 0.12);
            // the light on the glass goes with the look
            p.setPen(line(QColor(255, 255, 255, 150), r * 0.05));
            const QPointF glint = at + QPointF(look.x() * 0.1, 0) * r;
            p.drawLine(glint + QPointF(-0.06, 0.06) * r, glint + QPointF(0.04, -0.07) * r);
            p.setPen(Qt::NoPen);
        }
    }
    if (d.monocle) {
        p.setBrush(QColor(255, 255, 255, 50));
        p.setPen(line(QColor(0xc9, 0x9a, 0x3a), r * 0.05));
        p.drawEllipse(eyes[1], r * 0.23, r * 0.23);
        p.drawLine(eyes[1] + QPointF(0.2, 0.12) * r, eyes[1] + QPointF(0.26, 0.6) * r);
    }
    const QPointF nose = mid + QPointF(0, r * 0.12);
    if (d.smile) {
        p.setPen(Qt::NoPen);
        p.setBrush(COAL);
        for (int i = -2; i <= 2; ++i) {
            p.drawEllipse(nose + QPointF(i * 0.14, 0.36 - i * i * 0.035) * r, std::max(0.7, r * 0.045), std::max(0.7, r * 0.045));
        }
    }
    if (d.whiskers) {
        p.setPen(line(COAL, r * 0.035));
        for (int side : {-1, 1}) {
            for (double y : {-0.06, 0.05, 0.16}) {
                p.drawLine(nose + QPointF(side * 0.24, 0.06 + y * 0.4) * r, nose + QPointF(side * 0.68, 0.04 + y) * r);
            }
        }
    }
    if (d.moustache) {
        QPainterPath hair;
        const QPointF at = nose + QPointF(0, 0.15) * r;
        for (int side : {-1, 1}) {
            hair.moveTo(at);
            hair.cubicTo(at + QPointF(side * 0.18, -0.14) * r, at + QPointF(side * 0.36, 0.2) * r, at + QPointF(side * 0.56, -0.06) * r);
            hair.cubicTo(at + QPointF(side * 0.46, 0.3) * r, at + QPointF(side * 0.12, 0.26) * r, at);
        }
        p.fillPath(hair, QColor(0x4a, 0x35, 0x2a));
    }
    p.setPen(Qt::NoPen);
    if (d.nose == Nose::Coal) {
        p.setBrush(COAL);
        p.drawEllipse(nose, r * 0.1, r * 0.09);
    } else if (d.nose == Nose::Pink) {
        p.setBrush(QColor(0xe5, 0x8a, 0xa0));
        p.drawPolygon(QPolygonF{nose + QPointF(-0.12, -0.05) * r, nose + QPointF(0.12, -0.05) * r, nose + QPointF(0, 0.1) * r});
    } else {
        // the carrot points at the pointer; seen from the front it is short
        const double far = std::hypot(look.x(), look.y()), thick = r * 0.14;
        const QPointF dir = far > 0.05 ? look / far : QPointF(1, 0), across(-dir.y(), dir.x());
        p.setBrush(QColor(0xf0, 0x7f, 0x2e));
        p.drawEllipse(nose, thick, thick);
        p.drawPolygon(QPolygonF{nose + across * thick, nose + dir * r * (0.2 + 0.6 * far), nose - across * thick});
    }
}

inline void hat(QPainter &p, const QPointF &c, const snow::Ball &head, const Dress &d)
{
    if (d.hat == Hat::None) {
        return;
    }
    const QColor main(d.main), second(d.second), dark = main.darker(122);
    p.save();
    // from here on 1 is the radius of the head, 0,0 its middle; the hat leans to where it looks
    p.translate(c);
    p.scale(head.r, head.r);
    p.rotate(head.lookX * 7);
    p.setPen(Qt::NoPen);
    p.setBrush(main);
    const auto band = [&](double y, double wide, double high, const QColor &color) {
        p.setBrush(color);
        p.drawRoundedRect(QRectF(-wide, y - high / 2, wide * 2, high), high / 2, high / 2);
    };
    // the part of a round cap above y
    const auto dome = [&](double y, double wide, double high) {
        QPainterPath path(QPointF(-wide, y));
        path.cubicTo(QPointF(-wide, y - high * 1.3), QPointF(wide, y - high * 1.3), QPointF(wide, y));
        p.fillPath(path, main);
    };
    switch (d.hat) {
    case Hat::None:
        break;
    case Hat::Top:
        p.drawPolygon(QPolygonF{{-0.62, -0.7}, {-0.68, -1.75}, {0.68, -1.75}, {0.62, -0.7}});
        band(-0.88, 0.63, 0.2, second);
        band(-0.68, 1.02, 0.16, main);
        break;
    case Hat::Knit:
        dome(-0.55, 0.86, 0.85);
        band(-0.56, 0.92, 0.3, second);
        p.drawEllipse(QPointF(0, -1.45), 0.22, 0.22);
        break;
    case Hat::Santa: {
        QPainterPath cap(QPointF(-0.84, -0.55));
        cap.cubicTo(QPointF(-0.7, -1.5), QPointF(0.2, -1.95), QPointF(1.0, -1.15));
        cap.cubicTo(QPointF(0.72, -1.3), QPointF(0.72, -0.9), QPointF(0.84, -0.55));
        p.fillPath(cap, main);
        band(-0.56, 0.95, 0.3, second);
        p.drawEllipse(QPointF(1.02, -1.08), 0.2, 0.2);
        break;
    }
    case Hat::Bucket:
        p.rotate(-9);
        p.drawPolygon(QPolygonF{{-0.86, -0.55}, {-0.6, -1.55}, {0.6, -1.55}, {0.86, -0.55}});
        band(-0.58, 0.92, 0.14, dark);
        band(-1.52, 0.62, 0.1, dark);
        break;
    case Hat::Muffs:
        p.setPen(QPen(dark, 0.13));
        p.setBrush(Qt::NoBrush);
        p.drawArc(QRectF(-1.03, -1.08, 2.06, 2.06), 8 * 16, 164 * 16);
        p.setPen(Qt::NoPen);
        p.setBrush(main);
        p.drawEllipse(QPointF(-1.0, -0.08), 0.24, 0.33);
        p.drawEllipse(QPointF(1.0, -0.08), 0.24, 0.33);
        break;
    case Hat::Bandana:
        p.drawPolygon(QPolygonF{{0.8, -0.55}, {1.32, -0.78}, {1.2, -0.42}});
        p.drawPolygon(QPolygonF{{0.8, -0.55}, {1.25, -0.3}, {1.0, -0.12}});
        dome(-0.45, 0.93, 0.72);
        p.setBrush(second);
        for (const QPointF &at : {QPointF(-0.5, -0.7), QPointF(0, -0.62), QPointF(0.5, -0.7), QPointF(-0.25, -0.95), QPointF(0.25, -0.95)}) {
            p.drawEllipse(at, 0.07, 0.07);
        }
        break;
    case Hat::Crown:
        p.drawPolygon(QPolygonF{{-0.7, -0.68}, {-0.82, -1.45}, {-0.4, -1.08}, {0, -1.6}, {0.4, -1.08}, {0.82, -1.45}, {0.7, -0.68}});
        band(-0.7, 0.72, 0.18, dark);
        p.setBrush(QColor(0xd0, 0x3a, 0x4a));
        p.drawEllipse(QPointF(0, -1.02), 0.11, 0.11);
        p.setBrush(main);
        for (const QPointF &at : {QPointF(-0.82, -1.47), QPointF(0, -1.62), QPointF(0.82, -1.47)}) {
            p.drawEllipse(at, 0.1, 0.1);
        }
        break;
    case Hat::Ears:
        for (int side : {-1, 1}) {
            p.setBrush(main);
            p.drawPolygon(QPolygonF{{side * 0.92, -0.42}, {side * 0.82, -1.4}, {side * 0.22, -0.92}});
            p.setBrush(second);
            p.drawPolygon(QPolygonF{{side * 0.78, -0.65}, {side * 0.74, -1.14}, {side * 0.42, -0.9}});
        }
        break;
    case Hat::Cap: {
        dome(-0.52, 0.88, 0.72);
        const double side = head.lookX < 0 ? -1 : 1; // the peak is in front
        p.setBrush(dark);
        p.drawRoundedRect(QRectF(side > 0 ? 0.1 : -1.4, -0.62, 1.3, 0.17), 0.09, 0.09);
        p.setBrush(second);
        p.drawEllipse(QPointF(0, -1.2), 0.09, 0.07);
        break;
    }
    case Hat::Chef:
        p.setPen(QPen(QColor(0xc4, 0xcb, 0xd4), 0.04));
        for (const QPointF &at : {QPointF(-0.5, -1.4), QPointF(0.5, -1.4), QPointF(0, -1.6)}) {
            p.drawEllipse(at, 0.46, 0.42);
        }
        p.drawRect(QRectF(-0.62, -1.3, 1.24, 0.65));
        p.setPen(Qt::NoPen);
        p.drawRect(QRectF(-0.58, -1.5, 1.16, 0.5));
        break;
    }
    p.restore();
}

} // namespace snowmen
