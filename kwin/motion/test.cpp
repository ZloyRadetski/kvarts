// The checks of the wobbly windows' physics and of the lamp's shape: test.sh builds and runs them.
#include "backs.h"
#include "genie.h"
#include "share.h"
#include "jelly.h"

#include <cstdio>
#include <random>
#include <vector>

static int failed = 0;
#define CHECK(what, ...)                                                                                                                                       \
    do {                                                                                                                                                       \
        if (!(what)) {                                                                                                                                         \
            ++failed;                                                                                                                                          \
            std::printf("FAILED %s:%d %s ", __func__, __LINE__, #what);                                                                                        \
            std::printf(__VA_ARGS__);                                                                                                                          \
            std::puts("");                                                                                                                                     \
        }                                                                                                                                                      \
    } while (0)

using jelly::Box;
using jelly::Sheet;
using jelly::Vec;
static constexpr int N = Sheet::N;

static Vec drawn(const Sheet &s, int i, int j)
{
    const Vec h = Sheet::home(s.box(), i, j), d = s.shift(i, j);
    return {h.x + d.x, h.y + d.y};
}

/// the smallest signed area of a triangle of the grid, as a part of what it is at rest; 0 or less = folded
static double thinnest(const Sheet &s)
{
    const double rest = s.box().w * s.box().h / ((N - 1) * (N - 1));
    double least = 1e9;
    const auto area = [](Vec a, Vec b, Vec c) {
        return (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    };
    for (int j = 0; j + 1 < N; ++j) {
        for (int i = 0; i + 1 < N; ++i) {
            const Vec a = drawn(s, i, j), b = drawn(s, i + 1, j), c = drawn(s, i + 1, j + 1), d = drawn(s, i, j + 1);
            least = std::min({least, area(a, b, c) / rest, area(a, c, d) / rest, area(a, b, d) / rest, area(b, c, d) / rest});
        }
    }
    return least;
}

static void neverFolds()
{
    std::mt19937 rng(7);
    std::uniform_real_distribution<double> any(0, 1);
    double least = 1e9, widest = 0;
    for (int round = 0; round < 300; ++round) {
        Sheet s;
        s.setFeel({any(rng), any(rng)});
        Box b{500, 500, 1 + 1500 * std::pow(any(rng), 3), 1 + 1000 * std::pow(any(rng), 3)};
        s.grab(b, {b.x + b.w * any(rng), b.y + b.h * any(rng)});
        const bool resize = round % 2;
        for (int frame = 0; frame < 60; ++frame) {
            const double hard = 600 * std::pow(any(rng), 2);
            if (resize) {
                // the right and lower sides are pulled, also down to nothing
                b.w = std::max(1.0, b.w + (any(rng) - 0.55) * hard);
                b.h = std::max(1.0, b.h + (any(rng) - 0.55) * hard);
            } else {
                b.x += (any(rng) - 0.5) * hard;
                b.y += (any(rng) - 0.5) * hard;
            }
            s.place(b, true);
            s.step(any(rng) * 0.03);
            least = std::min(least, thinnest(s));
            for (int j = 0; j < N; ++j) {
                const double wide = drawn(s, N - 1, j).x - drawn(s, 0, j).x;
                CHECK(wide > 0, "the right side passed the left one: %g of %g", wide, b.w);
                widest = std::max(widest, wide / b.w);
            }
        }
    }
    CHECK(least > 0.02, "a cell folded: %g", least);
    CHECK(widest < 1.45, "stretched to %g of its width", widest);
}

/// The right side pulled to the left over the left one, in a window without a smallest size.
static void tinyResize()
{
    Sheet s;
    s.setFeel({1, 1});
    Box b{100, 100, 900, 600};
    s.grab(b, {1000, 400});
    for (int frame = 0; frame < 120; ++frame) {
        b.w = std::max(2.0, b.w - 40);
        s.place(b, true);
        s.step(1 / 144.0);
        for (int j = 0; j < N; ++j) {
            CHECK(drawn(s, 0, j).x <= drawn(s, N - 1, j).x, "frame %d width %g", frame, b.w);
            CHECK(std::abs(drawn(s, 0, j).x - 100) < 0.01, "the side that is not pulled moved: %g", drawn(s, 0, j).x);
        }
    }
}

/// The same hand at 60, 144 and 240 pictures in a second gives the same picture.
static void sameAtAnyRate()
{
    std::vector<Vec> ends;
    for (const double hz : {60.0, 144.0, 240.0}) {
        Sheet s;
        s.setFeel({0.5, 0.5});
        Box b{0, 0, 900, 600};
        s.grab(b, {450, 10});
        const double at = 0.4;
        for (double t = 1 / hz; t <= at + 1e-9; t += 1 / hz) {
            b.x = 900 * t;
            s.place(b, true);
            s.step(1 / hz);
        }
        ends.push_back(s.shift(N / 2, N - 1));
    }
    CHECK(std::abs(ends[0].x - ends[2].x) < 0.08 * std::abs(ends[2].x) + 1, "60: %g, 240: %g", ends[0].x, ends[2].x);
    CHECK(std::abs(ends[1].x - ends[2].x) < 0.04 * std::abs(ends[2].x) + 1, "144: %g, 240: %g", ends[1].x, ends[2].x);
    CHECK(ends[2].x < -10, "the far side is left behind: %g", ends[2].x);
}

static void settles()
{
    for (const double soft : {0.0, 0.5, 1.0}) {
        for (const double bounce : {0.0, 0.5, 1.0}) {
            Sheet s;
            s.setFeel({soft, bounce});
            Box b{0, 0, 900, 600};
            s.grab(b, {450, 10});
            CHECK(s.still(), "at the start");
            for (int i = 0; i < 40; ++i) {
                b.x += 20;
                s.place(b, true);
                s.step(1 / 144.0);
            }
            CHECK(!s.still(), "while it is moved");
            CHECK(std::abs(s.shift(N / 2, 0).x) < 3, "it stays in the hand: %g", s.shift(N / 2, 0).x);
            double time = 0;
            while (!s.still() && time < 20) {
                s.step(1 / 144.0);
                time += 1 / 144.0;
            }
            std::printf("softness %.1f bounce %.1f: settles in %.2f s\n", soft, bounce, time);
            CHECK(time < 3, "%g s", time);
        }
    }
}

/// "Wobble when moving" off: a move right after a resize goes with the window and calms down at once.
static void quietMove()
{
    Sheet s;
    s.setFeel({1, 1});
    Box b{0, 0, 900, 600};
    s.grab(b, {900, 300});
    for (int i = 0; i < 30; ++i) {
        b.w += 15;
        s.place(b, true);
        s.step(1 / 144.0);
    }
    s.calm(true);
    double before = 0, after = 0;
    for (int j = 0; j < N; ++j) {
        before = std::max(before, std::hypot(s.shift(N / 2, j).x, s.shift(N / 2, j).y));
    }
    for (int i = 0; i < 43; ++i) {
        b.x += 25;
        s.place(b, false);
        s.step(1 / 144.0);
    }
    for (int j = 0; j < N; ++j) {
        after = std::max(after, std::hypot(s.shift(N / 2, j).x, s.shift(N / 2, j).y));
    }
    CHECK(after < before * 0.05, "%g → %g after 0.3 s", before, after);
}

// a window that is maximised from a drag arrives flat, and one long picture is as good as many short ones
static void rests()
{
    Sheet s;
    const Box b{100, 100, 800, 600};
    s.grab(b, {500, 110});
    s.place({400, 0, 800, 600}, true);
    s.step(1.0 / 60);
    CHECK(!s.still(), "it swings after the move");
    s.rest();
    s.step(0);
    CHECK(s.still() && s.shift(N - 1, N - 1).x == 0 && s.shift(N - 1, N - 1).y == 0, "flat at once");
    s.grab(b, {500, 110});
    s.place({400, 0, 800, 600}, true);
    s.step(1.0 / 60);
    s.step(1.0);
    CHECK(s.still(), "settled after a picture a second long");
}

static void lamp()
{
    using namespace genie;
    const Rect screen{0, 0, 1920, 1080};
    struct Case {
        Rect window, icon;
        Side side;
    };
    for (const Case &c : {Case{{300, 100, 900, 600}, {940, 1036, 40, 40}, Side::Bottom}, Case{{300, 300, 900, 600}, {940, 4, 40, 40}, Side::Top},
                          Case{{300, 100, 900, 600}, {4, 500, 40, 40}, Side::Left}, Case{{300, 100, 900, 600}, {1876, 500, 40, 40}, Side::Right},
                          Case{{0, 0, 1920, 1080}, {940, 1036, 40, 40}, Side::Bottom}, Case{{1500, 1060, 300, 200}, {940, 1036, 40, 40}, Side::Bottom}}) {
        CHECK(sideOf(c.icon, screen) == c.side, "side");
        const Lamp start(c.window, c.icon, c.side, 0), end(c.window, c.icon, c.side, 1);
        for (const double u : {0.0, 0.3, 1.0}) {
            for (const double v : {0.0, 0.4, 1.0}) {
                const Spot a = start.at(u, v), z = end.at(u, v);
                CHECK(std::hypot(a.x - c.window.x - u * c.window.w, a.y - c.window.y - v * c.window.h) < 1e-6, "it starts as the window");
                CHECK(z.x > c.icon.x - 41 && z.x < c.icon.x + 81 && z.y > c.icon.y - 41 && z.y < c.icon.y + 81, "it ends in the icon: %g %g", z.x, z.y);
            }
        }
        // no jumps, and no cell turned over
        Spot last = start.at(0.5, 0.5);
        for (double t = 0; t <= 1; t += 1 / 200.0) {
            const Lamp l(c.window, c.icon, c.side, t);
            const Spot m = l.at(0.5, 0.5);
            CHECK(std::hypot(m.x - last.x, m.y - last.y) < 30, "a jump at %g", t);
            last = m;
            for (double u = 0; u < 1; u += 0.1) {
                for (double v = 0; v < 1; v += 0.1) {
                    if (t >= 0.3) {
                        const Spot p = l.at(u, v);
                        const double past = c.side == Side::Bottom ? p.y - c.icon.y : c.side == Side::Top ? c.icon.y + c.icon.h - p.y
                            : c.side == Side::Left ? c.icon.x + c.icon.w - p.x : p.x - c.icon.x;
                        CHECK(past < 1e-6, "%g behind the bar at %g", past, t);
                    }
                    const Spot a = l.at(u, v), b = l.at(u + 0.1, v), d = l.at(u, v + 0.1);
                    CHECK((b.x - a.x) * (d.y - a.y) - (b.y - a.y) * (d.x - a.x) > -1e-6, "turned over at %g", t);
                }
            }
        }
    }
}

static void bend()
{
    motion::Bend b;
    b.n = 3;
    for (int i = 0; i < 9; ++i) {
        b.d.push_back(i % 3); // x: 0 1 2 along a row
        b.d.push_back(i / 3 * 10); // y: 0 10 20 down
    }
    const motion::Bend c = motion::Bend::unpack(reinterpret_cast<const char *>(b.d.data()), b.d.size() * sizeof(double));
    CHECK(c && c.n == 3, "n = %d", c.n);
    for (const auto &[u, v] : {std::pair{0.0, 0.0}, {0.25, 0.75}, {1.0, 1.0}, {1.2, -0.3}}) {
        double x, y;
        c.at(u, v, x, y);
        CHECK(std::abs(x - 2 * std::clamp(u, 0.0, 1.0)) < 1e-9 && std::abs(y - 20 * std::clamp(v, 0.0, 1.0)) < 1e-9, "%g %g → %g %g", u, v, x, y);
    }
    CHECK(!motion::Bend::unpack(nullptr, 0), "nothing is no bend");
    CHECK(!motion::Bend::unpack(reinterpret_cast<const char *>(b.d.data()), 3 * sizeof(double)), "truncated payload is rejected");
    CHECK(!motion::Bend::unpack(reinterpret_cast<const char *>(b.d.data()), 10 * sizeof(double)), "non-square payload is rejected");
    CHECK(c == b, "round-trip equality");
    const motion::Bend::Extent e = c.extent(100, 200, 300, 400);
    CHECK(std::abs(e.minX - 100) < 1e-9 && std::abs(e.minY - 200) < 1e-9, "min extent: %g %g", e.minX, e.minY);
    CHECK(std::abs(e.maxX - 402) < 1e-9 && std::abs(e.maxY - 620) < 1e-9, "max extent: %g %g", e.maxX, e.maxY);
    motion::Bend neg = b;
    neg.d[0] = -15;
    neg.d[1] = -25;
    const motion::Bend::Extent en = neg.extent(100, 200, 300, 400);
    CHECK(std::abs(en.minX - 85) < 1e-9 && std::abs(en.minY - 175) < 1e-9, "negative shift extent: %g %g", en.minX, en.minY);
}

static void backgrounds()
{
    std::vector<uint8_t> p;
    const auto put = [&](int n, int r, int g, int b, int a = 255) {
        for (int i = 0; i < n; ++i) {
            for (int v : {r, g, b, a}) {
                p.push_back(v);
            }
        }
    };
    CHECK(backs::find(nullptr, 0).empty(), "nothing has no background");
    put(600, 20, 20, 24);
    put(250, 250, 250, 250);
    put(100, 23, 21, 24); // the same dark for the eye
    put(30, 200, 0, 0); // a button
    put(500, 0, 0, 0, 0); // outside
    const auto found = backs::find(p.data(), p.size() / 4);
    CHECK(found.size() == 2 && found[0][0] < 0.1f && found[1][0] > 0.9f, "%zu colours", found.size());
    p.clear();
    put(100, 60, 60, 60, 128);
    const auto half = backs::find(p.data(), p.size() / 4);
    CHECK(half.size() == 1 && std::abs(half[0][0] - 60 / 128.f) < 0.01f, "a see-through one counts as its own colour");
    p.clear();
    std::mt19937 rng(3);
    for (int i = 0; i < 20000; ++i) {
        put(1, rng() % 256, rng() % 256, rng() % 256);
    }
    CHECK(backs::find(p.data(), p.size() / 4).empty(), "a photo has none");
}

int main()
{
    backgrounds();
    neverFolds();
    tinyResize();
    sameAtAnyRate();
    settles();
    rests();
    quietMove();
    lamp();
    bend();
    std::puts(failed ? "NOT all right" : "all right");
    return failed ? 1 : 0;
}
