// Snowballs and the snowmen made of them: the physics. Like snow-sim.h it knows nothing of KWin or Qt (test.sh).
//
// A ball is in one of four states: resting on an edge (`on`), standing on another ball (`under`), held by the pointer
// (`held`), or in the air. Two or three balls on top of each other are a snowman.
#pragma once

#include "snow-sim.h"

namespace snow
{

struct Ball {
    int id = 0;
    float x = 0, y = 0, vx = 0, vy = 0, r = 5; // x, y: the middle
    float angle = 0; // how far it has rolled
    uint64_t on = 0; // the body it rests on, by itself or through the balls below it
    float at = 0; // from the left end of that edge
    float rise = 0; // the snow it lies on
    int under = 0; // the ball it stands on
    float lean = 0, leanV = 0; // how far it is off the middle of the ball below
    bool held = false;
    float wave = 0; // seconds the arms still wave
    float lookX = 0, lookY = 0; // where the face is turned, -1..1
    float blink = 3; // seconds to the next one; below 0 the eyes are shut
    bool tossed = false; // let go by hand and not landed yet
    bool broken = false; // gone at the end of this step
    bool fading = false; // it fell below its window and vanishes
    uint64_t from = 0; // the body it fell off or bounced off last
    bool veil = false; // recordings must not show it: World::veiled(), or it rests on a hidden window

    /// Rolled by hand it is not round: how far the outline is from the middle in the direction `a`, in parts of r.
    float outline(float a) const
    {
        const float t = a - angle, own = float(id % 61);
        return 1 + 0.05f * std::sin(2 * t + own * 1.7f) + 0.04f * std::sin(3 * t + own * 2.9f) + 0.018f * std::sin(5 * t + own * 4.3f);
    }

    /// from the middle down to what it lies on; it presses itself in a little
    float foot() const
    {
        float low = 0;
        for (int i = -4; i <= 4; ++i) {
            low = std::max(low, outline(1.5708f + i * 0.15f) * std::cos(i * 0.15f));
        }
        return r * (low - 0.06f);
    }
};

class Balls
{
public:
    static constexpr size_t MAX = 24;
    static constexpr int TALL = 3;

    std::vector<Ball> all; // a ball is always after the one it stands on

    float biggest(const World &w) const { return w.p.ballSize / 2; }

    void begin(int id) { m_last = id; }

    const Ball *find(int id) const
    {
        for (const Ball &b : all) {
            if (b.id == id) {
                return &b;
            }
        }
        return nullptr;
    }
    Ball *find(int id) { return const_cast<Ball *>(std::as_const(*this).find(id)); }

    const Ball *above(int id) const
    {
        for (const Ball &b : all) {
            if (b.under == id) {
                return &b;
            }
        }
        return nullptr;
    }
    Ball *above(int id) { return const_cast<Ball *>(std::as_const(*this).above(id)); }

    /// the balls of a figure, from the lowest one up
    std::vector<const Ball *> figure(int bottom) const
    {
        std::vector<const Ball *> out;
        for (const Ball *b = find(bottom); b && out.size() < size_t(TALL); b = above(b->id)) {
            out.push_back(b);
        }
        return out;
    }

    /// Something of what the user sees or records changed without a step.
    void refresh(const World &w) { settleFigures(w); }

    /// There is a snowman, and those follow the pointer.
    bool watching() const { return std::ranges::any_of(all, [](const Ball &b) { return b.under != 0; }); }

    bool holding() const { return m_hold != 0 || m_scoop; }
    bool dragging() const { return m_hold != 0 && m_moved; }

    /// Something moves by itself, so the next frame differs.
    bool busy() const
    {
        return holding() || m_turning || std::ranges::any_of(all, [](const Ball &b) {
            return (!b.on && !b.under) || std::abs(b.vx) > 1 || b.wave > 0 || std::abs(b.leanV) > 1 || b.fading;
        });
    }

    /// The pointer is over something that can be taken. `gap`: so close to the edge a window is resized.
    const Body *reach(const World &w, float x, float y, float gap(const Body &)) const
    {
        const Body *owner = nullptr;
        hit(w, x, y, gap, owner);
        return owner;
    }

    /// a ball that flies past
    bool overAir(float x, float y) const
    {
        return std::ranges::any_of(all, [&](const Ball &b) { return !root(b).on && std::hypot(x - b.x, y - b.y) < b.r + 3; });
    }

    /// The left button went down. Returns whether it is ours.
    bool press(const World &w, float x, float y, float gap(const Body &))
    {
        const Body *owner = nullptr;
        const int ball = hit(w, x, y, gap, owner);
        if (!owner && !ball) {
            return false;
        }
        m_hold = ball;
        m_scoop = !ball;
        m_moved = false;
        m_downX = m_x = x;
        m_downY = m_y = y;
        const Ball *b = find(ball);
        m_offX = b ? b->x - x : 0; // a big ball does not jump to the pointer
        m_offY = b ? b->y - y : 0;
        m_vx = m_vy = 0;
        return true;
    }

    /// The pointer moves with the button down.
    void drag(World &w, float x, float y, float dt)
    {
        if (!holding()) {
            return;
        }
        if (!m_moved) {
            if (std::hypot(x - m_downX, y - m_downY) < 4) {
                return;
            }
            m_moved = true;
            if (m_scoop && !scoop(w)) {
                m_hold = NOTHING;
                return;
            }
            take();
        }
        Ball *b = find(m_hold);
        if (!b) {
            return;
        }
        dt = std::max(dt, 0.001f);
        const float k = 1 - std::exp(-dt / 0.03f); // the speed it is thrown with is the one of the last moments
        m_vx += ((x - m_x) / dt - m_vx) * k;
        m_vy += ((y - m_y) / dt - m_vy) * k;
        sway(b->id, (x - m_x) * 0.25f);
        const float was = b->x;
        m_x = x;
        m_y = y;
        x += m_offX;
        y += m_offY;
        b->x = x;
        b->y = y;
        for (const Body &body : w.bodies) {
            // it rolls along an edge and does not sink into the window
            if (body.pile && x > body.box.x && x < body.box.right() && y < body.box.y + b->r
                && y > body.box.y - std::max(b->r, high(body, x) + 4) && w.shows(body, x - body.box.x)) {
                b->y = std::min(y, body.box.y - b->foot());
                b->angle += (x - was) / b->r;
                gather(w, body, *b, std::abs(x - was));
                break;
            }
        }
        settleFigures(w);
    }

    /// The button went up.
    void release(World &w)
    {
        if (Ball *b = find(m_hold)) {
            if (m_moved) {
                b->held = false;
                b->tossed = true;
                // only a real swing throws: put down in passing it stays where it is put
                const bool swing = std::hypot(m_vx, m_vy) > 450;
                b->vx = swing ? std::clamp(m_vx, -1600.f, 1600.f) : 0;
                b->vy = swing ? std::clamp(m_vy, -1600.f, 1600.f) : 0;
                // let go in front of a window while the hand still moves: it is put there too, unless it is thrown up
                if (b->vy > -200 && putOn(w, *b)) {
                    b->vx *= 0.25f;
                    b->vy = 0;
                }
            } else {
                poke(w, *b, m_downX);
            }
        }
        m_hold = 0;
        m_scoop = m_moved = false;
    }

    /// The pointer stopped moving: what is let go now is not thrown.
    void rest() { m_vx = m_vy = 0; }

    /// The edge is gone (closed, minimised, maximised): what stood on it falls.
    void lose(uint64_t body, float vx = 0, float vy = 0)
    {
        for (Ball &b : all) {
            if (b.on == body) {
                b.on = 0;
                b.from = body;
                if (!b.under) {
                    b.vx += vx;
                    b.vy = vy;
                }
            }
        }
    }

    /// A window hidden from screen sharing is gone: what fell from it would show where it was.
    void hide(uint64_t body)
    {
        std::erase_if(all, [&](const Ball &b) { return b.on == body; });
        m_unordered = true;
    }

    /// No hidden window is left whose part the veiled balls could be. The one in the hand is where the pointer is anyway.
    void unveil()
    {
        std::erase_if(all, [&](const Ball &b) { return b.veil && !b.on && !root(b).held; });
        m_unordered = true;
    }

    /// The left end of an edge moved by `left`, the window by hand with the speed vx, vy that changed by `jerk`.
    void resized(uint64_t body, float left)
    {
        for (Ball &b : all) {
            if (b.on == body) {
                b.at -= left;
            }
        }
    }

    void carried(World &w, uint64_t body, float jerk, float vx, float vy)
    {
        if (std::abs(vx) > 2600 || std::abs(vy) > 2600) {
            lose(body, std::clamp(vx * 0.3f, -900.f, 900.f), std::clamp(vy * 0.2f, -500.f, 300.f));
            return;
        }
        for (Ball &b : all) {
            if (b.on == body && b.under) {
                b.leanV -= std::clamp(jerk * 0.2f, -150.f, 150.f);
            }
        }
        settleFigures(w);
    }

    /// Faces turn to the pointer.
    void step(World &w, float dt, float px, float py)
    {
        const float ease = 1 - std::exp(-dt * 9), most = biggest(w);
        m_turning = false;
        for (Ball &b : all) {
            if (b.broken) {
                continue;
            }
            const float dx = px - b.x, dy = py - b.y, d = std::hypot(dx, dy) + 60;
            m_turning |= b.under && std::abs(dx / d - b.lookX) + std::abs(dy / d - b.lookY) > 0.04f;
            b.lookX += (dx / d - b.lookX) * ease;
            b.lookY += (dy / d - b.lookY) * ease;
            b.wave = std::max(0.f, b.wave - dt);
            b.blink -= dt;
            if (b.blink < -0.13f) {
                b.blink = w.random.in(2, 7);
            }
            if (b.fading) {
                b.r *= std::exp(-dt * 14);
            } else {
                b.r = std::min(b.r, most);
            }
            if (b.under) {
                b.leanV += (-b.lean * 190 - b.leanV * 7) * dt;
                b.lean += b.leanV * dt;
            } else if (!b.held) {
                b.on ? roll(w, b, dt) : fly(w, b, dt);
            }
        }
        strike(w, dt);
        bump(w);
        // too far over: the upper ones come down
        for (Ball &b : all) {
            const Ball *below = b.under ? find(b.under) : nullptr;
            if (b.under && (!below || std::abs(b.lean) > below->r * 0.6f)) {
                part(b, b.leanV, -60);
            }
        }
        std::erase_if(all, [](const Ball &b) { return b.broken || (b.fading && b.r < 2); });
        settleFigures(w);
        std::erase_if(all, [&](const Ball &b) { return !b.on && !b.under && !b.held && away(w, b); });
    }

    /// Returns whether anything is left.
    bool melt(float by)
    {
        for (Ball &b : all) {
            b.r -= by;
        }
        std::erase_if(all, [](const Ball &b) { return b.r < 2; });
        return !all.empty();
    }

private:
    // px per second between two of them, the lighter one feels more of it
    static constexpr float SMASH = 320; // so hard a ball falls to pieces
    static constexpr float CHIP = 170; // ...loses a part
    static constexpr float TOPPLE = 90; // ...a figure comes apart
    static constexpr float HARD = 420; // falling slower than that a ball is put on another one
    static constexpr float SWING = 800; // the hand often brings a ball at 500 and more: only a real swing hits
    // the same for landing on an edge; 620 is a fall of about 150 px
    static constexpr float FALL_SMASH = 620, FALL_CHIP = 430, FALL_TOPPLE = 330;
    static constexpr float PACKED = 0.25f; // so much of the snow it rolls over makes it bigger
    static constexpr float STEP = 0.8f; // a ball presses itself into the one below

    /// the highest snow about there
    static float high(const Body &body, float x)
    {
        float out = 0;
        for (float d = -14; d <= 14; d += CELL) {
            out = std::max(out, body.pile->at(x + d - body.box.x));
        }
        return out;
    }

    int hit(const World &w, float x, float y, float gap(const Body &), const Body *&owner) const
    {
        for (const Ball &b : all) { // in the air, over everything
            if (!root(b).on && std::hypot(x - b.x, y - b.y) < b.r + 3) {
                return b.id;
            }
        }
        for (const Body &body : w.bodies) {
            const bool free = body.pile && y < body.box.y - gap(body);
            if (free) {
                for (auto b = all.rbegin(); b != all.rend(); ++b) {
                    if (b->on == body.id && std::hypot(x - b->x, y - b->y) < b->r + 2) {
                        owner = &body;
                        return b->id;
                    }
                }
                if (x >= body.box.x && x < body.box.right()) {
                    const float up = high(body, x);
                    if (up > 2 && y > body.box.y - std::max(up, 7.f) - 4 && w.seen(body, x - body.box.x)) {
                        owner = &body;
                        return 0;
                    }
                }
            }
            if (body.box.contains(x, y)) {
                break;
            }
        }
        return 0;
    }

    const Ball &root(const Ball &b) const
    {
        const Ball *r = &b;
        for (int i = 0; i < TALL && r->under; ++i) {
            const Ball *next = find(r->under);
            if (!next) {
                break;
            }
            r = next;
        }
        return *r;
    }

    /// makes the ball the pointer rolls out of the snow
    bool scoop(World &w)
    {
        m_scoop = false;
        if (all.size() >= MAX) { // the smallest one makes room
            Ball *least = nullptr;
            for (Ball &b : all) {
                if (!b.broken && !above(b.id) && (!least || b.r < least->r)) {
                    least = &b;
                }
            }
            if (least) {
                smash(w, *least, 0, 0);
            }
        }
        Ball b;
        b.id = m_hold = ++m_last;
        b.x = m_downX;
        b.y = m_downY;
        b.blink = w.random.in(1, 5);
        all.push_back(b);
        return true;
    }

    /// the held ball leaves what it was on; the ones above come along
    void take()
    {
        Ball *b = find(m_hold);
        if (!b) {
            return;
        }
        b->under = 0;
        b->on = 0;
        b->lean = b->leanV = b->vx = b->vy = b->rise = 0;
        b->held = true;
        b->fading = false;
        b->from = 0;
        b->tossed = false;
        m_sweptX = b->x;
        m_sweptY = b->y;
        for (Ball *up = above(b->id); up; up = above(up->id)) {
            up->on = 0;
        }
        order();
    }

    /// rolled over snow it grows
    void gather(World &w, const Body &body, Ball &b, float way)
    {
        const float most = above(b.id) ? b.r : biggest(w);
        if (b.r >= most || way <= 0) {
            return;
        }
        const float reach = std::max(8.f, b.r);
        const float got = body.pile->dig(b.x - body.box.x, reach * 0.9f, reach);
        // the snow in a ball is pressed together
        b.r = std::min(most, std::sqrt(b.r * b.r + got * PACKED / 3.1416f));
    }

    void poke(World &w, Ball &b, float x)
    {
        Ball *top = &b;
        while (Ball *next = above(top->id)) {
            top = next;
        }
        if (b.under || above(b.id)) {
            top->wave = 1.6f;
            top->blink = std::max(top->blink, 1.6f);
            sway(root(b).id, (b.x - x) * 3 + w.random.in(-20, 20));
        } else if (b.on) {
            b.vx += std::copysign(40 + 120 * std::min(1.f, std::abs(b.x - x) / b.r), b.x - x);
        }
    }

    /// gives the balls above a push
    void sway(int id, float by)
    {
        for (Ball *up = above(id); up; up = above(up->id)) {
            up->leanV -= std::clamp(by, -60.f, 60.f);
        }
    }

    /// Let go in front of a window, near its upper edge: it is meant to stand there, not to fall past.
    bool putOn(const World &w, Ball &b)
    {
        const Body *on = w.bodyAt(b.x, b.y);
        if (on && on->pile && b.y - on->box.y < std::max(120.f, b.r * 3) && w.seen(*on, b.x - on->box.x)) {
            b.y = on->box.y - b.foot() - 1;
            return true;
        }
        return false;
    }

    /// It falls to pieces: lumps that lie down as snow.
    void smash(World &w, Ball &b, float vx, float vy)
    {
        if (b.broken) {
            return;
        }
        b.broken = true;
        if (Ball *up = above(b.id)) {
            part(*up, vx * 0.3f + w.random.in(-60, 60), std::min(0.f, vy * 0.2f) - 40);
            m_unordered = true;
        }
        b.under = 0;
        b.on = 0;
        if (b.held) {
            b.held = false;
            m_hold = NOTHING;
        }
        const int lumps = std::clamp(int(b.r / 3), 3, 14);
        for (int i = 0; i < lumps; ++i) {
            const float a = w.random.in(0, 6.283f), far = b.r * w.random.in(0.1f, 0.8f);
            const float px = std::cos(a) * far, py = std::sin(a) * far;
            w.throwUp(b.x + px, b.y + py, b.r * b.r * 3.1416f / PACKED / float(lumps) * 0.6f, vx * 0.35f + px / b.r * 260, vy * 0.25f + py / b.r * 200 - 110, b.veil);
        }
    }

    /// A part of it breaks off.
    void chip(World &w, Ball &b, float vx, float vy)
    {
        if (b.broken) {
            return;
        }
        if (b.r < 9) {
            smash(w, b, vx, vy);
            return;
        }
        w.throwUp(b.x, b.y - b.r * 0.4f, b.r * b.r * 0.9f, vx * 0.4f, vy * 0.2f - 120, b.veil);
        b.r *= 0.84f;
    }

    /// `a` runs into `t` with the speed vx, vy between them. The lighter one feels it more. Returns whether it did harm.
    bool crash(World &w, Ball &a, Ball &t, float vx, float vy)
    {
        if (!a.held && !a.on) {
            touched(w, a, root(t).on);
        }
        const float v = std::hypot(vx, vy), ma = a.r * a.r, mt = t.r * t.r;
        const float onA = 2 * v * mt / (ma + mt) * (a.held ? 0.4f : 1.f), onT = 2 * v * ma / (ma + mt);
        const bool figure = t.under || above(t.id);
        if (onT < SMASH && onA < SMASH && !(figure && onT > TOPPLE)) {
            if (onT < CHIP && onA < CHIP) {
                return false;
            }
            if (onT >= CHIP) {
                chip(w, t, vx, vy);
            }
            if (onA >= CHIP) {
                chip(w, a, -vx, -vy);
            }
            if (!a.held && !a.on) { // it bounces off
                a.vx *= -0.3f;
                a.vy *= -0.3f;
            }
            return true;
        }
        if (onT >= SMASH) {
            smash(w, t, vx, vy);
        } else if (figure && onT > TOPPLE) {
            // from the ball that was hit upwards it comes apart; hit at the bottom, it stays without the rest
            Ball *first = t.under ? &t : above(t.id);
            for (Ball *up = first; up;) {
                Ball *next = above(up->id);
                part(*up, vx * w.random.in(0.35f, 0.6f), std::min(0.f, vy * 0.3f) - w.random.in(60, 180));
                up = next;
            }
            m_unordered = true;
            w.throwUp((a.x + t.x) / 2, (a.y + t.y) / 2, 60, vx * 0.2f, -120, a.veil || t.veil);
        }
        if (onA >= SMASH) {
            smash(w, a, vx * 0.5f, vy * 0.5f);
        } else if (!a.held && !a.on) {
            const float keep = (ma - mt * 0.4f) / (ma + mt);
            a.vx *= keep;
            a.vy *= keep;
        }
        return true;
    }

    /// Balls in the air, and the one that is swung by the pointer, hit others.
    void strike(World &w, float dt)
    {
        for (size_t i = 0; i < all.size(); ++i) {
            Ball &a = all[i];
            if (a.broken || a.on || a.under) {
                continue;
            }
            float vx = a.vx, vy = a.vy, fromX = a.x - a.vx * dt, fromY = a.y - a.vy * dt;
            if (a.held) {
                fromX = std::exchange(m_sweptX, a.x);
                fromY = std::exchange(m_sweptY, a.y);
                if (std::hypot(a.x - fromX, a.y - fromY) < 1) {
                    continue; // the speed is from the last move, it stands still now
                }
                vx = m_vx;
                vy = m_vy;
            }
            if (std::hypot(vx, vy) < (a.held ? SWING : 160)) {
                continue; // so gently a ball is put on another one
            }
            if (!a.held && vy > std::abs(vx) * 1.5f && vy < HARD) {
                continue; // it comes from above, fly() puts it there
            }
            const float wx = a.x - fromX, wy = a.y - fromY, way = std::max(0.01f, wx * wx + wy * wy);
            for (size_t j = 0; j < all.size() && !a.broken; ++j) {
                Ball &t = all[j];
                if (i == j || t.broken || t.held || root(t).id == a.id) {
                    continue;
                }
                if (const Body *on = body(w, root(t).on); on && !w.seen(*on, t.x - on->box.x)) {
                    continue; // behind another window
                }
                const float k = std::clamp(((t.x - fromX) * wx + (t.y - fromY) * wy) / way, 0.f, 1.f);
                const float dx = t.x - fromX - wx * k, dy = t.y - fromY - wy * k;
                const float rx = vx - t.vx, ry = vy - t.vy;
                if (std::hypot(dx, dy) < (a.r + t.r) * 0.92f && rx * (t.x - fromX) + ry * (t.y - fromY) > 0) {
                    crash(w, a, t, rx, ry);
                }
            }
        }
    }

    void part(Ball &b, float vx, float vy)
    {
        b.from = b.on ? b.on : b.from;
        b.under = 0;
        b.on = 0;
        b.lean = b.leanV = 0;
        b.vx = vx;
        b.vy = vy;
        for (Ball *up = above(b.id); up; up = above(up->id)) {
            up->on = 0;
        }
    }

    const Body *body(const World &w, uint64_t id) const
    {
        for (const Body &b : w.bodies) {
            if (b.id == id) {
                return &b;
            }
        }
        return nullptr;
    }

    /// What fell off a hidden window does not come to rest where a recording shows it: that would be close to its edge.
    bool mayLie(const World &w, const Ball &b, uint64_t on) const
    {
        const Body *to = body(w, on), *from = body(w, b.from);
        return b.tossed || !from || !from->secret || (to && to->secret);
    }

    void touched(const World &w, Ball &b, uint64_t on) const
    {
        if (const Body *to = body(w, on)) {
            b.from = on;
            b.tossed &= !to->secret;
        }
    }

    void roll(World &w, Ball &b, float dt)
    {
        const Body *on = body(w, b.on);
        if (!on || !on->pile) {
            return; // on another desktop: it waits there with its window
        }
        b.rise += (std::min(on->pile->at(b.at), b.r) * 0.4f - b.rise) * (1 - std::exp(-dt * 6));
        b.at += b.vx * dt;
        b.angle += b.vx * dt / b.r;
        if (std::abs(b.vx) > 20) {
            const float was = b.x;
            b.x = on->box.x + b.at;
            gather(w, *on, b, std::abs(b.x - was));
        }
        b.vx *= std::exp(-dt * 3);
        if (std::abs(b.vx) < 4) {
            b.vx = 0;
        }
        if (b.at < b.r * 0.2f || b.at > on->box.w - b.r * 0.2f) {
            const float side = b.at < on->box.w / 2 ? -1.f : 1.f;
            b.from = b.on;
            b.on = 0;
            b.vx = side * std::max(40.f, std::abs(b.vx));
            b.vy = 0;
            for (Ball *up = above(b.id); up; up = above(up->id)) {
                up->on = 0;
            }
        }
    }

    void fly(World &w, Ball &b, float dt)
    {
        const float was = b.y;
        b.vy = std::min(1500.f, b.vy + 1300 * dt);
        b.vx *= std::exp(-dt * 0.4f);
        b.x += b.vx * dt;
        b.y += b.vy * dt;
        b.angle += b.vx * dt / (b.r * 2);
        if (b.fading || b.vy < 0 || w.ending) {
            return;
        }
        for (const Body &body : w.bodies) {
            // below the window it fell from, or in front of which it fell, it is gone
            const float end = body.box.bottom();
            if (b.y > end && body.pile && (!body.secret || b.veil) && (b.from == body.id || (was <= end && w.bodyAt(b.x, end - 1) == &body))) {
                for (Ball *c = &b; c; c = above(c->id)) {
                    c->fading = true;
                }
                return;
            }
        }
        // onto another ball
        for (Ball &t : all) {
            if (t.id == b.id || t.held || t.broken || t.fading || above(t.id) || root(t).id == b.id || (!t.on && !t.under)) {
                continue;
            }
            const float dx = b.x - t.x, near = (b.r + t.r) * 0.9f;
            if (!mayLie(w, b, root(t).on) || std::hypot(dx, b.y - t.y) > near || was > t.y || std::hypot(b.vx, b.vy) > HARD) {
                continue; // so fast it is not put on it but hits it: strike()
            }
            const Body *on = body(w, root(t).on);
            if (!on || !w.seen(*on, t.x - on->box.x)) {
                continue;
            }
            const int tall = int(figure(root(t).id).size() + figure(b.id).size());
            if (b.r < t.r * 0.3f && !above(b.id)) { // a crumb of a ball sticks to it
                t.r = std::min(biggest(w), std::cbrt(t.r * t.r * t.r + b.r * b.r * b.r));
                b.y = 1e9f;
                return;
            }
            if (b.vy < 800 && std::abs(dx) < t.r * 0.75f && b.r <= t.r * 1.3f && tall <= TALL) {
                b.under = t.id;
                b.on = t.on;
                b.tossed = false;
                b.lean = dx;
                b.leanV = std::clamp(b.vx * 0.2f, -60.f, 60.f);
                b.vx = b.vy = 0;
                t.leanV += b.leanV * 0.5f;
                for (Ball *up = above(b.id); up; up = above(up->id)) {
                    up->on = t.on;
                }
                m_unordered = true;
                return;
            }
            const float side = dx < 0 ? -1.f : 1.f;
            touched(w, b, root(t).on);
            if (!t.under) {
                t.vx -= side * std::min(200.f, b.vy * 0.2f);
            }
            b.vx = side * std::max(90.f, std::abs(b.vx) * 0.5f);
            b.vy *= -0.25f;
            return;
        }
        for (const Body &on : w.bodies) {
            if (!on.pile || b.x < on.box.x || b.x >= on.box.right()) {
                continue;
            }
            const float top = on.box.y;
            if (was > top || b.y + b.foot() < top || !w.seen(on, b.x - on.box.x)) {
                continue;
            }
            if (!mayLie(w, b, on.id)) {
                continue;
            }
            b.y = top - b.foot();
            touched(w, b, on.id);
            const float hard = b.vy;
            if (hard > 260) {
                w.throwUp(b.x, top - 3, std::min(160.f, hard * 0.12f), b.vx * 0.2f, -hard * 0.18f, on.secret);
            }
            if (hard > FALL_SMASH) {
                smash(w, b, b.vx, -hard * 0.3f);
                return;
            }
            if (hard > FALL_CHIP) {
                chip(w, b, b.vx, 0);
                if (b.broken) {
                    return;
                }
                b.y = top - b.foot();
            }
            if (hard > FALL_TOPPLE) { // a figure does not bear that
                float side = w.random.next() < 0.5f ? -1.f : 1.f;
                for (Ball *up = above(b.id); up;) {
                    Ball *next = above(up->id);
                    part(*up, side * w.random.in(70, 200), -w.random.in(80, 220));
                    side = -side;
                    up = next;
                }
            }
            if (hard > 320) {
                b.vy = -hard * 0.22f;
                return;
            }
            b.on = on.id;
            b.tossed = false;
            b.at = b.x - on.box.x;
            b.rise = 0;
            b.vy = 0;
            b.vx *= 0.8f;
            for (Ball *up = above(b.id); up; up = above(up->id)) {
                up->on = on.id;
            }
            return;
        }
    }

    /// balls on the same edge push each other
    void bump(World &w)
    {
        for (size_t i = 0; i < all.size(); ++i) {
            for (size_t j = i + 1; j < all.size(); ++j) {
                Ball &a = all[i], &b = all[j];
                if (a.broken || b.broken || !a.on || a.on != b.on || a.under || b.under) {
                    continue;
                }
                const float dx = b.at - a.at, over = (a.r + b.r) * 0.92f - std::abs(dx);
                if (over <= 0) {
                    continue;
                }
                const float side = dx < 0 ? -1.f : 1.f, ma = a.r * a.r, mb = b.r * b.r;
                a.at -= side * over * mb / (ma + mb);
                b.at += side * over * ma / (ma + mb);
                if ((a.vx - b.vx) * side > 0) {
                    const bool first = std::abs(a.vx) > std::abs(b.vx);
                    if (first ? crash(w, a, b, a.vx - b.vx, 0) : crash(w, b, a, b.vx - a.vx, 0)) {
                        a.vx *= 0.4f;
                        b.vx *= 0.4f;
                        continue;
                    }
                    const float both = (a.vx * ma + b.vx * mb) / (ma + mb);
                    sway(a.id, a.vx - both);
                    sway(b.id, b.vx - both);
                    a.vx = b.vx = both;
                }
            }
        }
    }

    void order()
    {
        // at most TALL levels: the lowest first
        const auto level = [&](const Ball &b) {
            int n = 0;
            for (const Ball *c = &b; c->under && n < TALL; ++n) {
                const Ball *next = find(c->under);
                if (!next) {
                    break;
                }
                c = next;
            }
            return n;
        };
        std::vector<std::pair<int, Ball>> to;
        for (const Ball &b : all) {
            to.push_back({level(b), b});
        }
        std::ranges::stable_sort(to, {}, [](const auto &e) { return e.first; });
        for (size_t i = 0; i < to.size(); ++i) {
            all[i] = to[i].second;
        }
        m_unordered = false;
    }

    /// puts every ball where what carries it is
    void settleFigures(const World &w)
    {
        if (m_unordered) {
            order();
        }
        for (Ball &b : all) {
            if (b.under) {
                if (const Ball *below = find(b.under)) {
                    b.on = below->on;
                    b.x = below->x + b.lean;
                    const float d = (below->r + b.r) * STEP;
                    b.y = below->y - std::sqrt(std::max(d * d * 0.3f, d * d - b.lean * b.lean));
                }
            } else if (b.on) {
                if (const Body *on = body(w, b.on)) {
                    b.x = on->box.x + b.at;
                    b.y = on->box.y - b.foot() - b.rise;
                }
            }
        }
        for (Ball &b : all) {
            const Body *on = b.on ? body(w, b.on) : nullptr;
            const Ball &low = root(b);
            b.veil = on ? on->secret : b.on ? b.veil : w.veiled(low.x, low.y);
        }
    }

    bool away(const World &w, const Ball &b) const
    {
        for (const Sky &s : w.skies) {
            // thrown up it comes down again
            if (b.x > s.box.x - b.r && b.x < s.box.right() + b.r && b.y < s.box.bottom() + b.r) {
                return !s.open && !b.tossed; // over a maximised window it may be on its way to the taskbar
            }
        }
        return true;
    }

    static constexpr int NOTHING = -1;
    int m_last = 0;
    int m_hold = 0; // the ball the button is down on; NOTHING: it broke, the button is still down
    bool m_scoop = false; // the button is down on a pile
    bool m_moved = false;
    bool m_unordered = false;
    bool m_turning = false; // a face is not yet where the pointer is
    float m_downX = 0, m_downY = 0, m_x = 0, m_y = 0, m_vx = 0, m_vy = 0;
    float m_offX = 0, m_offY = 0; // from the pointer to the middle of the held ball
    float m_sweptX = 0, m_sweptY = 0; // where the held ball was a step ago
};

} // namespace snow
