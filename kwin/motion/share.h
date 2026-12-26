// What the effects of kwin/motion tell each other about a window. Both draw it through a texture of their own, and two
// such effects at once lose it: the inner one's window bends out of the outer one's texture. So only one has a window
// at a time, and it hands its shape over. Without KWin, so that test.cpp can check it.
#pragma once
#include <algorithm>
#include <cmath>
#include <vector>

namespace motion
{
// roles of EffectWindow::setData, far from KWin's own
constexpr int BendRole = 0x6b760001; // QByteArray, Bend::pack: how the jelly was bent when the lamp took the window
constexpr int LampRole = 0x6b760002; // bool: the lamp has this window

/// How far each point of a window is from its place: n × n points over its frame, in pixels.
struct Bend {
    int n = 0;
    std::vector<double> d; // x, y, x, y … row by row

    explicit operator bool() const
    {
        return n > 1 && d.size() == size_t(n) * n * 2;
    }

    static Bend unpack(const char *bytes, size_t size)
    {
        Bend b;
        b.d.assign(reinterpret_cast<const double *>(bytes), reinterpret_cast<const double *>(bytes) + size / sizeof(double));
        b.n = int(std::lround(std::sqrt(b.d.size() / 2.0)));
        return b;
    }

    /// between the points it is straight; outside (the shadow) it goes with the edge
    void at(double u, double v, double &x, double &y) const
    {
        const double a = std::clamp(u, 0.0, 1.0) * (n - 1), b = std::clamp(v, 0.0, 1.0) * (n - 1);
        const int i = std::min(int(a), n - 2), j = std::min(int(b), n - 2);
        const auto of = [&](int k) {
            const auto p = [&](int di, int dj) {
                return d[((j + dj) * n + i + di) * 2 + k];
            };
            const double s = a - i, t = b - j;
            return (p(0, 0) * (1 - s) + p(1, 0) * s) * (1 - t) + (p(0, 1) * (1 - s) + p(1, 1) * s) * t;
        };
        x = of(0);
        y = of(1);
    }
};
}
