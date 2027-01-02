// What the effects of kwin/motion tell each other about a window. Both draw it through a texture of their own, and two
// such effects at once lose it: the inner one's window bends out of the outer one's texture. So only one has a window
// at a time, and it hands its shape over. Without KWin, so that test.cpp can check it.
// Also read by kwin/veil so a hidden window's black or blurred shape bends with the jelly on screen shares.
#pragma once
#include <algorithm>
#include <cmath>
#include <cstddef>
#include <cstring>
#include <vector>

namespace motion
{
// roles of EffectWindow::setData, far from KWin's own
constexpr int BendRole = 0x6b760001;  // QByteArray, packed doubles: how the jelly was bent when the lamp took the window
constexpr int LampRole = 0x6b760002;  // bool: the lamp has this window
constexpr int JellyRole = 0x6b760003; // QByteArray, packed doubles: live wobble shift grid while a hidden window bends

/// How far each point of a window is from its place: n × n points over its frame, in pixels.
struct Bend {
    struct Extent {
        double minX = 0, minY = 0, maxX = 0, maxY = 0;
    };

    int n = 0;
    std::vector<double> d; // x, y, x, y … row by row

    bool operator==(const Bend &) const = default;

    explicit operator bool() const
    {
        return n > 1 && d.size() == size_t(n) * n * 2;
    }

    static Bend unpack(const char *bytes, size_t size)
    {
        Bend b;
        if (!bytes || size < 8 * sizeof(double) || size % (2 * sizeof(double)) != 0) {
            return b;
        }
        const size_t count = size / sizeof(double);
        const int side = int(std::lround(std::sqrt(double(count / 2))));
        if (side < 2 || size_t(side) * side * 2 != count) {
            return b;
        }
        b.d.resize(count);
        std::memcpy(b.d.data(), bytes, size);
        b.n = side;
        return b;
    }

    /// Bounding box covering both the unbent rectangle (x, y, w, h) and every bent grid vertex.
    Extent extent(double x, double y, double w, double h) const
    {
        Extent e{x, y, x + w, y + h};
        if (!*this) {
            return e;
        }
        for (int j = 0; j < n; ++j) {
            const double py = y + h * j / (n - 1);
            for (int i = 0; i < n; ++i) {
                const double px = x + w * i / (n - 1);
                const size_t k = (size_t(j) * n + i) * 2;
                e.minX = std::min(e.minX, px + d[k]);
                e.minY = std::min(e.minY, py + d[k + 1]);
                e.maxX = std::max(e.maxX, px + d[k]);
                e.maxY = std::max(e.maxY, py + d[k + 1]);
            }
        }
        return e;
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
