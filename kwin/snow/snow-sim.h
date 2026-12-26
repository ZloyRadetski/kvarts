// The physics of the snow: flakes, piles and crumbs. Knows nothing of KWin or Qt, so it is tested on its own (test.sh).
// Logical pixels, counted from the corner of the whole desktop; y grows downwards; heights are measured up from an edge.
#pragma once

#include <algorithm>
#include <cmath>
#include <cstdint>
#include <utility>
#include <vector>

namespace snow
{

struct Box {
    float x = 0, y = 0, w = 0, h = 0;
    float right() const { return x + w; }
    float bottom() const { return y + h; }
    bool contains(float px, float py) const { return px >= x && px < right() && py >= y && py < bottom(); }
};

struct Params {
    bool falling = true, piles = true;
    float amount = 1, speed = 1, wind = 0, size = 1, growth = 1;
    float pileHeight = 24;
    float ballSize = 56; // the widest a snowball gets
    // of the package
    float sizeMin = 3, sizeMax = 9, fallMin = 30, fallMax = 80, sway = 14, weight = 1, stick = 1, slope = 0.7f;
    int sprites = 1;
};

struct Random {
    uint32_t s = 0x9E3779B9u;
    float next() // 0..1
    {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        return float(s >> 8) / float(1u << 24);
    }
    float in(float a, float b) { return a + (b - a) * next(); }
};

struct Flake {
    float x, y, vx, vy; // vx, vy: what the pointer gave it, on top of its own fall
    float size, fall, phase;
    int sprite;
};

/// a lump that fell off a pile
struct Crumb {
    float x, y, vx, vy, size;
    bool veil = false; // screen sharing must not see it, see World::veiled()
};

constexpr float CELL = 2; // one column of a pile
constexpr size_t MAX_CRUMBS = 500;
constexpr int MAX_FLAKES = 1200;

/// The snow on one edge. Columns run from the left end of the edge.
class Pile
{
public:
    std::vector<float> h;
    float width = 0;
    float radius = 0; // of the corners of the window: no snow holds there
    float seed = 0;
    bool moving = false; // slides have to be worked out
    bool changed = false; // has to be drawn again
    bool urgent = false; // ...now: something moved it; mere growth can wait

    void begin(float w, float r, float s)
    {
        width = w;
        radius = r;
        seed = s;
        h.assign(count(w), 0.f);
    }

    static size_t count(float w) { return size_t(std::max(0.f, std::floor(w / CELL))); }

    float at(float x) const
    {
        const int i = int(std::floor(x / CELL));
        return i >= 0 && i < int(h.size()) ? h[i] : 0;
    }

    float highest() const { return h.empty() ? 0 : *std::max_element(h.begin(), h.end()); }
    float area() const
    {
        float a = 0;
        for (float v : h) {
            a += v * CELL;
        }
        return a;
    }

    /// how high the snow may get in a column: lower to the ends, with gentle hills between
    float cap(int i, float max) const
    {
        const float x = (i + 0.5f) * CELL;
        const float e = std::clamp((std::min(x, width - x) - radius * 0.35f) / std::max(12.f, max * 1.3f), 0.f, 1.f);
        const float hills = 0.80f + 0.12f * std::sin(x / 61.f + seed) + 0.08f * std::sin(x / 23.f + seed * 2.7f);
        return max * hills * std::sqrt(e * (2 - e));
    }

    /// `area` px² of snow lands around x
    void add(float x, float area, float spread, float max)
    {
        const int c = int(std::floor(x / CELL)), r = std::max(1, int(spread / CELL));
        float weight = 0;
        for (int d = -r; d <= r; ++d) {
            weight += 1 - std::abs(d) / float(r + 1);
        }
        for (int d = -r; d <= r; ++d) {
            const int i = c + d;
            if (i < 0 || i >= int(h.size())) {
                continue;
            }
            const float top = cap(i, max);
            if (h[i] < top) {
                h[i] = std::min(top, h[i] + area * (1 - std::abs(d) / float(r + 1)) / weight / CELL);
                moving = changed = true;
            }
        }
    }

    /// Steep slopes slide. Returns the area that went over the left and the right end.
    std::pair<float, float> settle(float slope)
    {
        const float firm = std::max(0.1f, slope) * 1.6f * CELL;
        std::pair<float, float> over{0, 0};
        float moved = 0;
        const int n = int(h.size());
        const auto slide = [&](int a, int b) { // from a to its neighbour b (-1, n: over the end)
            const bool end = b < 0 || b >= n;
            const float more = h[a] - (end ? 0 : h[b]) - firm;
            if (more <= 0.01f) {
                return;
            }
            const float part = more * 0.5f;
            h[a] -= part;
            moved = std::max(moved, part);
            if (b < 0) {
                over.first += part * CELL;
            } else if (b >= n) {
                over.second += part * CELL;
            } else {
                h[b] += part;
            }
        };
        // most of the edge lies still: one look finds the stretch that slides, with room for what it pushes on
        int from = n, to = -1;
        for (int i = 0; i < n; ++i) {
            const float l = i ? h[i - 1] : 0, r = i + 1 < n ? h[i + 1] : 0;
            if (h[i] - std::min(l, r) - firm > 0.01f) {
                from = std::min(from, i);
                to = i;
            }
        }
        from = std::max(0, from - 4);
        to = std::min(n - 1, to + 4);
        for (int pass = 0; pass < 3 && to >= 0; ++pass) {
            for (int i = from; i <= to; ++i) {
                slide(i, i - 1);
                slide(i, i + 1);
            }
            for (int i = to; i >= from; --i) {
                slide(i, i + 1);
                slide(i, i - 1);
            }
        }
        moving = moved > 0.02f;
        // snow that slides as it grows can wait, what the user moves cannot
        urgent |= moved > 0.3f && m_lively > 0;
        m_lively = std::max(0, m_lively - 1);
        changed |= moved > 0;
        return over;
    }

    struct Cut {
        float x, area, height; // x from the old left end
    };

    /// The edge has a new length; `left`: how far its left end moved to the right. Returns what lost its hold.
    std::vector<Cut> resize(float w, float left)
    {
        std::vector<Cut> cut;
        m_left += left;
        int drop = int(std::trunc(m_left / CELL));
        m_left -= drop * CELL;
        const auto lose = [&](size_t from, size_t to, float shift) {
            for (size_t i = from; i < to; ++i) {
                if (h[i] > 0.3f) {
                    cut.push_back({i * CELL + shift, h[i] * CELL, h[i]});
                }
            }
        };
        if (drop > 0) {
            const size_t k = std::min<size_t>(drop, h.size());
            lose(0, k, 0);
            h.erase(h.begin(), h.begin() + k);
        } else if (drop < 0) {
            h.insert(h.begin(), std::min<size_t>(-drop, count(w)), 0.f);
        }
        const size_t n = count(w);
        if (h.size() > n) {
            lose(n, h.size(), std::max(0, drop) * CELL);
        }
        h.resize(n, 0.f);
        width = w;
        moving = changed = urgent = true;
        m_lively = 45;
        return cut;
    }

    /// The edge now ends at `a` and `b` (from the left end), but goes on as one of the same length: see Bar in kvarts-snow.cpp
    std::vector<Cut> trim(float a, float b)
    {
        std::vector<Cut> cut;
        for (size_t i = 0; i < h.size(); ++i) {
            const float x = (i + 0.5f) * CELL;
            if (h[i] > 0 && (x < a || x > b)) {
                cut.push_back({i * CELL, h[i] * CELL, h[i]});
                h[i] = 0;
                moving = changed = urgent = true;
                m_lively = 45;
            }
        }
        return cut;
    }

    /// Snow lags behind a jerk: everything shifts by `d` pixels, what leaves the end is returned.
    std::vector<Cut> shift(float d)
    {
        std::vector<Cut> cut;
        const int n = int(h.size()), k = int(d / CELL);
        if (!k || !n) {
            return cut;
        }
        std::vector<float> to(n, 0.f);
        for (int i = 0; i < n; ++i) {
            if (i + k >= 0 && i + k < n) {
                to[i + k] = h[i];
            } else if (h[i] > 0.3f) {
                cut.push_back({i * CELL, h[i] * CELL, h[i]});
            }
        }
        h.swap(to);
        moving = changed = urgent = true;
        m_lively = 45;
        return cut;
    }

    /// takes a part of every column (0..1)
    std::vector<Cut> shed(float part)
    {
        std::vector<Cut> cut;
        for (size_t i = 0; i < h.size(); ++i) {
            const float lost = h[i] * part;
            if (lost > 0.05f) {
                cut.push_back({i * CELL, lost * CELL, h[i]});
                h[i] -= lost;
                changed = urgent = true;
            }
        }
        return cut;
    }

    /// Returns false once nothing is left.
    bool melt(float by)
    {
        bool left = false;
        for (float &v : h) {
            if (v > 0) {
                v = std::max(0.f, v - by);
                changed = true;
                left |= v > 0;
            }
        }
        return left;
    }

    /// A ball of radius r at (x, up) — `up` above the edge — takes away what it touches. Returns the area of that.
    float dig(float x, float up, float r)
    {
        float got = 0;
        const int a = std::max(0, int((x - r) / CELL)), b = std::min(int(h.size()) - 1, int((x + r) / CELL));
        for (int i = a; i <= b; ++i) {
            const float dx = (i + 0.5f) * CELL - x;
            if (std::abs(dx) >= r) {
                continue;
            }
            const float floor = std::max(0.f, up - std::sqrt(r * r - dx * dx));
            const float lost = h[i] - floor;
            if (lost > 0.05f) {
                h[i] = floor;
                got += lost * CELL;
            }
        }
        if (got > 0) {
            changed = moving = urgent = true;
            m_lively = 45;
        }
        return got;
    }

private:
    float m_left = 0; // of a column, still to be cut
    int m_lively = 0; // for so many steps what the user moved is still sliding
};

/// Something on the screen that stops snow. Ordered from the top of the stack.
struct Body {
    uint64_t id = 0;
    Box box;
    Pile *pile = nullptr; // nullptr: snow does not hold (maximised, no edge)
    /// Hidden from screen sharing. Nothing a recording shows may tell its outline: flakes fall as if it were not there
    /// and its snow (a part of the window, hidden with it) grows by itself. What moves near it: World::veiled().
    bool secret = false;
};

/// The piece of the desktop one monitor shows.
struct Sky {
    Box box;
    bool open = true; // something of the desktop can be seen
    std::vector<Flake> flakes;
};

class World
{
public:
    Params p;
    Random random;
    std::vector<Body> bodies;
    std::vector<Sky> skies;
    std::vector<Crumb> crumbs;
    bool ending = false; // no new flakes

    const Body *bodyAt(float x, float y) const
    {
        for (const Body &b : bodies) {
            if (b.box.contains(x, y)) {
                return &b;
            }
        }
        return nullptr;
    }

    /// The highest window that is hidden from screen sharing; what must not be recorded is drawn as a part of it.
    const Body *cloak() const
    {
        const auto it = std::ranges::find_if(bodies, &Body::secret);
        return it == bodies.end() ? nullptr : &*it;
    }

    /// Whether what flies there must stay out of recordings: it could bounce off a hidden window or lie down on it and so
    /// show where that is. In front of a window above all the hidden ones there is nothing to give away.
    bool veiled(float x, float y) const
    {
        for (const Body &b : bodies) {
            if (b.secret) {
                return true;
            }
            if (b.box.contains(x, y)) {
                return false;
            }
        }
        return false;
    }

    int wanted(const Sky &s) const
    {
        if (!p.falling || ending || !s.open) {
            return 0;
        }
        return std::min(MAX_FLAKES, int(p.amount * 160 * s.box.w * s.box.h / (2560.f * 1440.f)));
    }

    void step(float dt)
    {
        for (Sky &s : skies) {
            stepFlakes(s, dt);
        }
        stepCrumbs(dt);
        for (Body &b : bodies) {
            if (b.pile && b.pile->moving) {
                const auto over = b.pile->settle(p.slope);
                spill(b, over.first, b.box.x - 2);
                spill(b, over.second, b.box.right() + 2);
            }
        }
    }

    /// The snow also grows where no flakes are seen: with the falling ones off, over a maximised window, on a secret one.
    void drift(float dt)
    {
        if (ending || !p.piles) {
            return;
        }
        for (Body &b : bodies) {
            if (b.pile && p.falling && !b.secret && open(b)) {
                continue;
            }
            // as many as would have fallen on it
            if (b.pile && random.next() < dt * p.amount * b.box.w / 420.f) {
                const float x = random.next() * b.box.w;
                if (shows(b, x)) {
                    land(b, x, random.in(p.sizeMin, p.sizeMax) * p.size);
                }
            }
        }
    }

    void drop(const Box &edge, const std::vector<Pile::Cut> &cut, float vx = 0, float vy = 0, bool hidden = false)
    {
        // neighbouring columns fall as one lump
        float area = 0, x = 0, height = 0;
        int n = 0;
        const auto let = [&] {
            if (n && area > 1) {
                throwUp(edge.x + x / n, edge.y - height / n * random.in(0.2f, 0.9f), area, vx + random.in(-25, 25), vy + random.in(-20, 10), hidden);
            }
            area = x = height = 0;
            n = 0;
        };
        for (const Pile::Cut &c : cut) {
            if (n && (area > 60 || c.x > x / n + 14)) {
                let();
            }
            area += c.area;
            x += c.x;
            height += c.height;
            ++n;
        }
        let();
    }

    /// whether nothing lies over this point of the edge
    bool seen(const Body &b, float x) const
    {
        const Body *top = bodyAt(b.box.x + x, b.box.y - 1);
        for (const Body &other : bodies) {
            if (&other == &b) {
                return true;
            }
            if (&other == top) {
                return false;
            }
        }
        return true;
    }

    /// The same for what a recording shows of an edge: there the hidden windows do not cover it.
    bool shows(const Body &b, float x) const
    {
        if (b.secret) {
            return seen(b, x);
        }
        for (const Body &other : bodies) {
            if (&other == &b) {
                return true;
            }
            if (!other.secret && other.box.contains(b.box.x + x, b.box.y - 1)) {
                return false;
            }
        }
        return true;
    }

    /// Lets `area` px² of snow fly as lumps. `hidden`: it comes off something that is hidden from screen sharing.
    void throwUp(float x, float y, float area, float vx, float vy, bool hidden = false)
    {
        const bool veil = hidden || veiled(x, y);
        if (veil && !cloak()) {
            return;
        }
        while (area > 1 && crumbs.size() < MAX_CRUMBS) {
            const float size = std::min(random.in(3, 8), std::sqrt(area) + 1);
            crumbs.push_back({x + random.in(-3, 3), y + random.in(-3, 3), vx * random.in(0.7f, 1.2f), vy * random.in(0.6f, 1.2f), size, veil});
            area -= size * size;
        }
    }

private:
    bool open(const Body &b) const
    {
        for (const Sky &s : skies) {
            if (s.box.contains(b.box.x + b.box.w / 2, std::max(b.box.y - 1, s.box.y))) {
                return s.open;
            }
        }
        return true;
    }

    void land(Body &b, float x, float size)
    {
        if (p.piles && !ending) {
            // a real flake would need hours: each stands for more snow than it shows
            b.pile->add(x, size * size * 0.55f * p.growth * p.stick, size * 1.6f, p.pileHeight);
        }
    }

    void born(const Sky &s, Flake &f, float above)
    {
        f.size = p.size * (p.sizeMin + (p.sizeMax - p.sizeMin) * std::pow(random.next(), 1.8f));
        const float big = p.sizeMax > p.sizeMin ? (f.size / p.size - p.sizeMin) / (p.sizeMax - p.sizeMin) : 1;
        f.fall = p.speed * (p.fallMin + (p.fallMax - p.fallMin) * std::clamp(big * 0.7f + random.next() * 0.3f, 0.f, 1.f));
        // with wind they come in from the side as well
        const float drift = p.wind * 90 * s.box.h / std::max(10.f, f.fall);
        const float reach = std::clamp(-drift, -s.box.w, s.box.w);
        f.x = random.in(s.box.x + std::min(0.f, reach), s.box.right() + std::max(0.f, reach));
        f.y = s.box.y - f.size - above;
        f.vx = f.vy = 0;
        f.phase = random.in(0, 6.283f);
        f.sprite = std::min(p.sprites - 1, int(random.next() * p.sprites));
    }

    void stepFlakes(Sky &s, float dt)
    {
        const size_t want = size_t(wanted(s));
        while (s.flakes.size() < want) {
            s.flakes.push_back({});
            born(s, s.flakes.back(), random.next() * s.box.h);
        }
        if (!s.open) {
            s.flakes.clear();
            return;
        }
        // only what can stop a flake here
        m_near.clear();
        for (Body &b : bodies) {
            if (!b.secret && b.box.x < s.box.right() && b.box.right() > s.box.x && b.box.y < s.box.bottom() && b.box.bottom() > s.box.y) {
                m_near.push_back(&b);
            }
        }
        const float calm = std::exp(-dt * 2.f);
        for (size_t i = 0; i < s.flakes.size();) {
            Flake &f = s.flakes[i];
            const float was = f.y;
            f.vx *= calm;
            f.vy *= calm;
            f.phase += dt * 1.1f;
            f.x += (f.vx + p.wind * 90 + std::cos(f.phase) * p.sway) * dt;
            f.y += (f.vy + f.fall) * dt;
            bool gone = f.y > s.box.bottom() + f.size;
            if (!gone && f.y >= s.box.y) {
                for (Body *near : m_near) {
                    Body &b = *near;
                    if (f.x < b.box.x || f.x >= b.box.right() || f.y >= b.box.bottom()) {
                        continue;
                    }
                    const float top = b.box.y - (b.pile ? b.pile->at(f.x - b.box.x) : 0);
                    if (f.y < top) {
                        continue;
                    }
                    gone = true;
                    if (b.pile && was <= top + 3) {
                        land(b, f.x - b.box.x, f.size);
                    }
                    break;
                }
            }
            if (gone) {
                if (s.flakes.size() > want) {
                    f = s.flakes.back();
                    s.flakes.pop_back();
                    continue;
                }
                born(s, f, random.in(0, 40));
            }
            ++i;
        }
    }

    void stepCrumbs(float dt)
    {
        for (size_t i = 0; i < crumbs.size();) {
            Crumb &c = crumbs[i];
            const float was = c.y;
            c.vy = std::min(900.f, c.vy + 1100 * dt);
            c.vx *= std::exp(-dt * 1.2f);
            c.x += c.vx * dt;
            c.y += c.vy * dt;
            bool gone = true;
            for (const Sky &s : skies) {
                gone &= !(c.x > s.box.x - 20 && c.x < s.box.right() + 20 && c.y < s.box.bottom() + c.size);
            }
            if (!gone && c.vy > 0) {
                for (Body &b : bodies) {
                    if ((b.secret && !c.veil) || c.x < b.box.x || c.x >= b.box.right()) {
                        continue;
                    }
                    const float top = b.box.y - (b.pile ? b.pile->at(c.x - b.box.x) : 0);
                    // only over the edge from above: it falls in front of what it started before
                    if (was <= top && c.y >= top && (c.veil ? seen(b, c.x - b.box.x) : shows(b, c.x - b.box.x))) {
                        // a hidden lump leaves no snow where a recording shows it
                        if (b.pile && p.piles && !ending && (b.secret || !c.veil)) {
                            b.pile->add(c.x - b.box.x, c.size * c.size * 0.7f, c.size * 1.5f, p.pileHeight);
                        }
                        gone = true;
                        break;
                    }
                }
            }
            if (gone) {
                c = crumbs.back();
                crumbs.pop_back();
            } else {
                ++i;
            }
        }
    }

    void spill(const Body &b, float area, float x)
    {
        // little by little it is only dust; it adds up until it is a lump
        m_dust += area;
        if (m_dust > 12) {
            throwUp(x, b.box.y - 2, std::min(m_dust, 200.f), x < b.box.x ? -20.f : 20.f, 0, b.secret);
            m_dust = 0;
        }
    }

    std::vector<Body *> m_near;
    float m_dust = 0;
};

} // namespace snow
