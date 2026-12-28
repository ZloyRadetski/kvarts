// The physics of the wobbly windows (kvarts-jelly.cpp), without KWin, so that test.cpp can check it.
//
// A window is a grid of points. Each has a place where it belongs (its share of the window's rectangle) and a shift from
// it, pulled back by a damped spring. When the window moves, a point keeps its place on the screen and is left behind;
// the closer to the pointer, the less. The springs are solved exactly, so the result does not depend on the frame rate
// and cannot blow up.
//
// Whatever the user does, the picture never folds: the shift never changes by more than `limit` of the distance between
// two points. So the opposite sides of a window can never pass each other, however small it is.
#pragma once
#include <algorithm>
#include <array>
#include <cmath>

namespace jelly
{
struct Vec {
    double x = 0, y = 0;
};
struct Box {
    double x = 0, y = 0, w = 0, h = 0;
};

// Both are 0…1, from Settings.
struct Feel {
    double softness = 0.5; // how far it stretches and how slowly it comes back
    double bounce = 0.4; // how long it swings
};

class Sheet
{
public:
    static constexpr int N = 25; // points along each side
    static constexpr double limit = 0.42; // the most a stretch may be; below 0.5 no cell can turn over

    void setFeel(const Feel &f)
    {
        m_feel = {std::clamp(f.softness, 0.0, 1.0), std::clamp(f.bounce, 0.0, 1.0)};
        tune();
    }

    /// the window is taken at `at`
    void grab(const Box &box, Vec at)
    {
        m_box = box;
        // in shares of the window: a pointer outside of it (the wide edge to resize by) holds the nearest point
        m_grab = {box.w > 0 ? std::clamp((at.x - box.x) / box.w, 0.0, 1.0) : 0.5, box.h > 0 ? std::clamp((at.y - box.y) / box.h, 0.0, 1.0) : 0.5};
        tune();
    }

    /// The window is somewhere else now. `left`: its points are left behind; otherwise they go with it.
    void place(const Box &box, bool left)
    {
        if (left) {
            for (int j = 0; j < N; ++j) {
                for (int i = 0; i < N; ++i) {
                    const Vec was = home(m_box, i, j), is = home(box, i, j);
                    Point &p = m_points[j * N + i];
                    p.due.x -= (is.x - was.x) * p.loose;
                    p.due.y -= (is.y - was.y) * p.loose;
                }
            }
        }
        m_box = box;
    }

    /// Before every picture, with the time since the last one (0 if there was none).
    void step(double seconds)
    {
        // the window moved all the time since the last picture, not at its end: the middle is the fair place for it
        swing(seconds / 2);
        for (Point &p : m_points) {
            p.at = {p.at.x + p.due.x, p.at.y + p.due.y};
            p.due = {};
        }
        // far more than can be shown would only stay at the limit for a long time after the hand has stopped
        const double most = steepest();
        if (most > limit * 1.6) {
            const double k = limit * 1.6 / most;
            for (Point &p : m_points) {
                p.at = {p.at.x * k, p.at.y * k};
                p.speed = {p.speed.x * k, p.speed.y * k};
            }
        }
        swing(seconds / 2);
        m_shown = shownPart();
    }

    /// flat at once: nothing is left of how it was pulled
    void rest()
    {
        for (Point &p : m_points) {
            p.at = p.speed = p.due = {};
        }
        m_shown = 1;
    }

    /// settle at once, without swinging (a move that must not wobble starts after a resize that did)
    void calm(bool on)
    {
        m_calm = on;
    }

    bool still() const
    {
        return std::ranges::all_of(m_points, [](const Point &p) {
            return std::abs(p.at.x) < 0.3 && std::abs(p.at.y) < 0.3 && std::abs(p.speed.x) < 6 && std::abs(p.speed.y) < 6;
        });
    }

    /// how far from its place a point of the grid is drawn
    Vec shift(int i, int j) const
    {
        const Point &p = m_points[j * N + i];
        return {p.at.x * m_shown, p.at.y * m_shown};
    }

    const Box &box() const
    {
        return m_box;
    }

    static Vec home(const Box &b, int i, int j)
    {
        return {b.x + b.w * i / (N - 1), b.y + b.h * j / (N - 1)};
    }

private:
    struct Point {
        Vec at, speed;
        Vec due; // left behind by, since the last picture
        double loose = 1; // the part of a movement that leaves it behind
        double pull = 12; // of its spring, radians in a second
    };

    void swing(double seconds)
    {
        if (seconds <= 0) {
            return;
        }
        for (Point &p : m_points) {
            // x'' = -w²x - 2zwx', solved for the whole time
            const double w = p.pull * (m_calm ? 2.2 : 1), z = m_calm ? 0.95 : m_damping;
            const double wd = w * std::sqrt(1 - z * z), e = std::exp(-z * w * seconds);
            const double s = std::sin(wd * seconds), c = std::cos(wd * seconds);
            const auto go = [&](double &x, double &v) {
                const double b = (v + z * w * x) / wd, a = x;
                x = e * (a * c + b * s);
                v = e * ((b * wd - z * w * a) * c - (a * wd + z * w * b) * s);
            };
            go(p.at.x, p.speed.x);
            go(p.at.y, p.speed.y);
        }
    }

    void tune()
    {
        m_damping = 0.88 - 0.62 * m_feel.bounce;
        const double base = 26 - 17 * m_feel.softness;
        // Real distances, not shares: a wide, low window bends along its length, not across it.
        const double reach = 0.75 * std::max({m_box.w, m_box.h, 1.0});
        for (int j = 0; j < N; ++j) {
            for (int i = 0; i < N; ++i) {
                const double dx = (double(i) / (N - 1) - m_grab.x) * m_box.w, dy = (double(j) / (N - 1) - m_grab.y) * m_box.h;
                const double r = std::hypot(dx, dy) / reach;
                Point &p = m_points[j * N + i];
                p.loose = 1 - std::exp(-2.2 * r * r); // flat at the pointer: no peak under it
                p.pull = base * (1 + 0.5 * std::exp(-1.5 * r * r)); // the far end answers later: a wave runs through it
            }
        }
    }

    /// the largest change of the shift between two neighbours, as a part of the distance between them
    double steepest() const
    {
        const double cw = std::max(m_box.w / (N - 1), 1e-3), ch = std::max(m_box.h / (N - 1), 1e-3);
        double most = 0;
        for (int j = 0; j < N; ++j) {
            for (int i = 0; i < N; ++i) {
                const Vec &p = m_points[j * N + i].at;
                if (i + 1 < N) {
                    const Vec &q = m_points[j * N + i + 1].at;
                    most = std::max({most, std::abs(q.x - p.x) / cw, std::abs(q.y - p.y) / cw * s_shear});
                }
                if (j + 1 < N) {
                    const Vec &q = m_points[(j + 1) * N + i].at;
                    most = std::max({most, std::abs(q.y - p.y) / ch, std::abs(q.x - p.x) / ch * s_shear});
                }
            }
        }
        return most;
    }

    /// The part of the shift that is drawn: all of it while it is small, and it nears the limit without a jolt.
    double shownPart() const
    {
        const double g = steepest() / limit;
        return 1 / std::pow(1 + g * g * g, 1.0 / 3);
    }

    // leaning is not stretching, it may go a little further
    static constexpr double s_shear = 0.8;

    std::array<Point, N * N> m_points;
    Feel m_feel;
    Box m_box;
    Vec m_grab{0.5, 0.5};
    double m_damping = 0.6;
    double m_shown = 1;
    bool m_calm = false;
};
}
