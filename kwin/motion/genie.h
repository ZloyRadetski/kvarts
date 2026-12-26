// The shape of the magic lamp (kvarts-lamp.cpp), without KWin, so that test.cpp can check it.
//
// As on a Mac: the window's sides first bend into a neck that ends in the taskbar icon, and then the window is poured
// down that neck. The neck stays where it is; the window slides along it and is as wide as the neck is at that place.
// It goes in at the edge of the taskbar and is not drawn behind it: the bar lets light through.
#pragma once
#include <algorithm>
#include <cmath>

namespace genie
{
enum class Side { Bottom, Top, Left, Right }; // where the icon is, seen from the window

struct Rect {
    double x = 0, y = 0, w = 0, h = 0;
};
struct Spot {
    double x = 0, y = 0;
};

inline double smooth(double t)
{
    t = std::clamp(t, 0.0, 1.0);
    return t * t * (3 - 2 * t);
}

inline double mix(double a, double b, double t)
{
    return a + (b - a) * t;
}

/// Where the point (u, v) of a window is drawn; u, v are shares of its width and height (a shadow lies outside 0…1).
/// `t`: 0 the window as it is, 1 it is in the icon.
class Lamp
{
public:
    Lamp(const Rect &window, const Rect &icon, Side side, double t)
        : m_side(side)
    {
        // everything below thinks of an icon under the window: "along" goes from the window to the icon
        const Rect w = turned(window), i = turned(icon);
        m_left = w.x;
        m_right = w.x + w.w;
        m_iconLeft = i.x;
        m_iconRight = i.x + i.w;
        m_top = std::min(w.y, i.y - i.h); // a window as low as the icon needs a neck too
        m_edge = i.y;
        m_low = w.y;
        m_high = w.h;
        m_end = i.y + i.h;
        m_length = std::max(i.y - m_top, 1.0); // from there on it is as wide as the icon
        m_bend = smooth(t / 0.5);
        const double reach = smooth(t / 0.55); // the near side goes down to the icon while the neck forms
        m_cut = smooth(t / 0.3);
        const double pour = std::pow(smooth((t - 0.22) / 0.78), 1.15); // then the far side follows
        m_far = mix(w.y, i.y, pour);
        m_near = mix(w.y + w.h, m_end, reach);
        m_near = std::max(m_near, m_far);
    }

    Spot at(double u, double v) const
    {
        if (m_side == Side::Left || m_side == Side::Right) {
            std::swap(u, v);
        }
        if (m_side == Side::Top || m_side == Side::Left) {
            v = 1 - v;
        }
        // what is past the edge is in the bar already; a window that lay over the bar leaves it while it bends
        const double over = std::max(m_low + v * m_high - m_edge, 0.0) * (1 - m_cut);
        const double along = std::min(mix(m_far, m_near, v), m_edge + over);
        // the neck: straight at the window, straight at the icon, an S between them
        const double s = smooth((along - m_top) / m_length);
        const double left = mix(m_left, mix(m_left, m_iconLeft, s), m_bend);
        const double right = mix(m_right, mix(m_right, m_iconRight, s), m_bend);
        return back(mix(left, right, u), along);
    }

    /// at the very end it melts into the icon
    static double opacity(double t)
    {
        return 1 - smooth((t - 0.9) / 0.1);
    }

private:
    Rect turned(const Rect &r) const
    {
        switch (m_side) {
        case Side::Top:
            return {r.x, -(r.y + r.h), r.w, r.h};
        case Side::Left:
            return {r.y, -(r.x + r.w), r.h, r.w};
        case Side::Right:
            return {r.y, r.x, r.h, r.w};
        case Side::Bottom:
            break;
        }
        return r;
    }

    Spot back(double across, double along) const
    {
        switch (m_side) {
        case Side::Top:
            return {across, -along};
        case Side::Left:
            return {-along, across};
        case Side::Right:
            return {along, across};
        case Side::Bottom:
            break;
        }
        return {across, along};
    }

    Side m_side;
    double m_left, m_right, m_iconLeft, m_iconRight, m_top, m_end, m_length, m_bend, m_far, m_near, m_edge, m_low, m_high, m_cut;
};

/// The side of the screen the icon lies at: the taskbar's.
inline Side sideOf(const Rect &icon, const Rect &screen)
{
    const double left = icon.x - screen.x, right = screen.x + screen.w - icon.x - icon.w;
    const double top = icon.y - screen.y, bottom = screen.y + screen.h - icon.y - icon.h;
    const double least = std::min({left, right, top, bottom});
    return least == bottom ? Side::Bottom : least == top ? Side::Top : least == left ? Side::Left : Side::Right;
}
}
