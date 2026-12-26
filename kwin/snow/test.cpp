// The checks of the snow physics: test.sh builds and runs them.
#include "snow-balls.h"

#include <cstdio>

using namespace snow;

static int failed = 0;
#define CHECK(x) do { if (!(x)) { std::printf("FAILED line %d: %s\n", __LINE__, #x); ++failed; } } while (0)

struct Scene {
    World w;
    std::vector<Pile> piles;
    Scene(std::vector<Box> boxes)
    {
        w.skies.push_back({{0, 0, 1600, 900}, true, {}});
        piles.resize(boxes.size());
        for (size_t i = 0; i < boxes.size(); ++i) {
            piles[i].begin(boxes[i].w, 10, float(i));
            w.bodies.push_back({i + 1, boxes[i], &piles[i]});
        }
    }
    void run(float seconds) { for (float t = 0; t < seconds; t += 1 / 30.f) { w.step(1 / 30.f); w.drift(1 / 30.f); } }
    void fill(size_t i) { for (int k = 0; k < 4000; ++k) piles[i].add(w.random.next() * piles[i].width, 20, 10, w.p.pileHeight); while (piles[i].moving) piles[i].settle(0.7f); w.crumbs.clear(); }
};

int main()
{
    { // piles grow, stay under the limit, are low at the ends
        Scene s({{200, 300, 600, 400}});
        s.run(120);
        CHECK(s.piles[0].area() > 200);
        s.fill(0);
        CHECK(s.piles[0].highest() <= 24.01f && s.piles[0].highest() > 15);
        CHECK(s.piles[0].h.front() < 6 && s.piles[0].h.back() < 6);
        for (const Flake &f : s.w.skies[0].flakes) {
            CHECK(!s.w.bodies[0].box.contains(f.x, f.y)); // none is hidden behind the window
        }
        CHECK(int(s.w.skies[0].flakes.size()) == s.w.wanted(s.w.skies[0]));
    }
    { // a covered window gets nothing under the one above
        Scene s({{0, 100, 1600, 300}, {200, 300, 600, 400}});
        s.run(200);
        CHECK(s.piles[0].area() > 200);
        CHECK(s.piles[1].area() == 0);
    }
    { // narrower: the snow of the lost end falls, the rest stays where it was
        Scene s({{200, 300, 600, 400}});
        s.fill(0);
        const float before = s.piles[0].at(100), all = s.piles[0].area();
        auto cut = s.piles[0].resize(400, 0);
        float lost = 0;
        for (auto &c : cut) { lost += c.area; CHECK(c.x >= 400); }
        CHECK(std::abs(all - lost - s.piles[0].area()) < 60);
        CHECK(s.piles[0].at(100) == before);
        s.w.drop({200, 300, 600, 400}, cut);
        CHECK(!s.w.crumbs.empty() && s.w.crumbs.size() <= MAX_CRUMBS);
        s.w.p.falling = false; s.w.skies[0].flakes.clear(); s.w.p.piles = false;
        s.run(4);
        CHECK(s.w.crumbs.empty());
    }
    { // the left end moves in small steps: the snow stays in its place on the screen
        Scene s({{200, 300, 600, 400}});
        s.fill(0);
        const float before = s.piles[0].at(300);
        for (int k = 0; k < 100; ++k) s.piles[0].resize(600 - (k + 1) * 0.5f, 0.5f);
        CHECK(std::abs(s.piles[0].at(250) - before) < 0.01f);
        auto cut = s.piles[0].resize(600, -50); // and back: the new end is bare
        CHECK(cut.empty() && s.piles[0].at(20) == 0);
        CHECK(std::abs(s.piles[0].at(300) - before) < 0.01f);
        CHECK(s.piles[0].h.size() == 300);
        s.piles[0].resize(0, 0); s.piles[0].settle(0.7f); s.piles[0].resize(3, -3); // a window of no size
        CHECK(s.piles[0].h.size() == 1);
    }
    { // a window hidden from screen sharing leaves no trace outside itself
        Scene s({{0, 300, 1600, 400}});
        s.w.bodies[0].secret = true;
        s.run(60);
        CHECK(s.piles[0].area() > 200);
        bool under = false;
        for (const Flake &f : s.w.skies[0].flakes) under |= f.y > 320 && f.y < 680;
        CHECK(under);
        CHECK(s.w.crumbs.empty());
    }
    { // only piles; and the end: everything goes away
        Scene s({{200, 300, 600, 400}});
        s.w.p.falling = false;
        s.run(120);
        CHECK(s.w.skies[0].flakes.empty() && s.piles[0].area() > 200);
        s.w.p.falling = true; s.run(5);
        s.w.ending = true;
        while (s.piles[0].melt(0.5f)) { }
        s.run(60);
        CHECK(s.w.skies[0].flakes.empty() && s.piles[0].area() == 0);
    }
    { // extreme values stay finite
        Scene s({{0, 850, 1600, 50}});
        s.w.p.wind = -1; s.w.p.speed = 5; s.w.p.amount = 3; s.w.p.size = 3; s.w.p.growth = 10; s.w.p.sizeMin = s.w.p.sizeMax = 9;
        s.run(30);
        for (float v : s.piles[0].h) CHECK(std::isfinite(v) && v >= 0 && v < 100);
        for (const Flake &f : s.w.skies[0].flakes) CHECK(std::isfinite(f.x) && std::isfinite(f.y));
    }
    const auto none = +[](const Body &) { return 0.f; };
    const auto frames = [](Scene &s, Balls &b, float seconds) {
        for (float t = 0; t < seconds; t += 1 / 30.f) { s.w.step(1 / 30.f); b.step(s.w, 1 / 30.f, 800, 100); }
    };
    // rolls a ball along the snow from x to `to` and puts it down at (dropX, dropY)
    const auto make = [&](Scene &s, Balls &b, float x, float to, float dropX, float dropY) {
        const float y = s.w.bodies[0].box.y - 8;
        CHECK(b.press(s.w, x, y, none));
        for (float at = x; std::abs(to - at) > 5; at += to > at ? 5 : -5) b.drag(s.w, at, y, 0.01f);
        b.drag(s.w, dropX, dropY, 0.01f);
        b.rest();
        b.release(s.w);
        frames(s, b, 3);
    };
    const auto calm = [](Scene &s) { s.w.p.falling = false; s.w.skies[0].flakes.clear(); };
    { // a ball grows as it rolls, takes the snow with it, and lies where it was put
        Scene s({{200, 300, 1000, 400}}); s.fill(0); calm(s);
        Balls b;
        CHECK(!b.press(s.w, 600, 500, none) && !b.press(s.w, 600, 100, none)); // the window, the air
        const float before = s.piles[0].area();
        make(s, b, 300, 700, 800, 240);
        CHECK(b.all.size() == 1 && b.all[0].on == 1);
        CHECK(b.all[0].r > 15 && b.all[0].r <= b.biggest(s.w) && s.piles[0].area() < before - 400);
        CHECK(std::abs(b.all[0].x - 800) < 30 && b.all[0].y < 300 && b.all[0].y > 300 - 2 * b.all[0].r);
        CHECK(!b.busy());
        // a click pushes a single ball
        const float x = b.all[0].x;
        CHECK(b.press(s.w, x - 8, b.all[0].y, none)); b.release(s.w);
        frames(s, b, 3);
        CHECK(b.all[0].x > x + 5);
        // a click on the snow is not a ball
        const float left = s.piles[0].area();
        CHECK(b.press(s.w, 1100, 292, none)); b.release(s.w);
        CHECK(b.all.size() == 1 && s.piles[0].area() == left);
    }
    { // the farther it rolls the bigger it gets; one that lies there is rolled on, and does not jump to the pointer
        float r[3];
        const float to[] = {260, 450, 1100};
        for (int n = 0; n < 3; ++n) {
            Scene s({{200, 300, 1000, 400}}); s.fill(0); calm(s);
            Balls b;
            make(s, b, 230, to[n], to[n], 292);
            CHECK(b.all.size() == 1);
            r[n] = b.all[0].r;
            if (n == 1) {
                const float x = b.all[0].x, y = b.all[0].y, up = r[1] * 0.7f;
                CHECK(b.press(s.w, x, y - up, none));
                b.drag(s.w, x + 5, y - up, 0.01f);
                CHECK(std::abs(b.all[0].x - x - 5) < 0.01f && std::abs(b.all[0].y - y) < 2);
                for (float at = 5; at < 300; at += 5) b.drag(s.w, x + at, y - up, 0.01f);
                CHECK(b.all[0].r > r[1] * 1.2f);
                b.release(s.w);
            }
        }
        std::printf("balls: %.0f %.0f %.0f px\n", r[0], r[1], r[2]);
        CHECK(r[0] > 8 && r[1] > r[0] * 1.5f && r[2] > r[1] * 1.3f);
    }
    const auto snowman = [&](Scene &s, Balls &b) {
        calm(s);
        make(s, b, 300, 700, 800, 240);
        s.fill(0);
        make(s, b, 300, 330, b.all[0].x, 215);
    };
    { // two balls are a snowman: it stands, looks at the pointer, waves, comes along with its lowest ball
        Scene s({{200, 300, 1000, 400}}); s.fill(0);
        Balls b;
        snowman(s, b);
        CHECK(b.all.size() == 2 && b.all[1].under == b.all[0].id && b.all[1].on == 1 && std::abs(b.all[1].lean) < 2);
        CHECK(b.all[1].y < b.all[0].y - 10);
        for (int k = 0; k < 60; ++k) b.step(s.w, 1 / 30.f, 1500, b.all[1].y);
        CHECK(b.all[1].lookX > 0.7f);
        for (int k = 0; k < 60; ++k) b.step(s.w, 1 / 30.f, 0, b.all[1].y);
        CHECK(b.all[1].lookX < -0.7f);
        CHECK(b.press(s.w, b.all[1].x, b.all[1].y, none)); b.release(s.w); CHECK(b.all[1].wave > 0);
        frames(s, b, 3);
        CHECK(b.all[1].under);
        // the window goes, the figure with it
        s.w.bodies[0].box.x += 50;
        b.carried(s.w, 1, 100, 300, 0);
        frames(s, b, 2);
        CHECK(std::abs(b.all[0].x - s.w.bodies[0].box.x - b.all[0].at) < 0.01f && b.all[1].under);
        // taken by the lowest ball and put down softly it stays whole
        const float hx = b.all[0].x, hy = b.all[0].y;
        CHECK(b.press(s.w, hx, hy, none));
        for (int k = 0; k < 30; ++k) { b.drag(s.w, hx - k * 5, hy - 20, 0.03f); b.step(s.w, 0.03f, 0, 0); }
        CHECK(b.all[1].under == b.all[0].id && !b.all[0].on && !b.all[1].on);
        CHECK(std::abs(b.all[1].x - b.all[0].x) < 20);
        b.rest(); b.release(s.w);
        frames(s, b, 3);
        CHECK(b.all[1].under == b.all[0].id && b.all[1].on == 1);
        // its head can be taken off
        CHECK(b.press(s.w, b.all[1].x, b.all[1].y, none));
        b.drag(s.w, 1000, 250, 0.03f); b.rest(); b.release(s.w);
        frames(s, b, 3);
        CHECK(b.all.size() == 2 && !b.all[0].under && !b.all[1].under && b.all[1].on == 1);
    }
    { // the window closes: all of it falls off the screen; another desktop: it waits; hidden from sharing: it goes
        Scene s({{200, 300, 1000, 400}}); s.fill(0);
        Balls b;
        snowman(s, b);
        Balls c = b, d = b;
        auto bodies = std::exchange(s.w.bodies, {});
        frames(s, c, 2);
        CHECK(c.all.size() == 2);
        d.hide(1);
        CHECK(d.all.empty());
        b.lose(1);
        frames(s, b, 3);
        CHECK(b.all.empty());
        s.w.bodies = bodies;
        // a jerk throws it off, a narrower window lets it fall
        Balls e = c;
        c.carried(s.w, 1, 0, 3000, 0);
        CHECK(!c.all[0].on);
        s.w.bodies[0].box.w = 300;
        frames(s, e, 3);
        CHECK(e.all.empty());
    }
    { // hidden from screen sharing: balls can be made there, and nothing of them or their lumps is for a recording
        Scene s({{200, 300, 500, 200}, {600, 420, 900, 300}});
        s.fill(0); s.fill(1); calm(s);
        s.w.bodies[0].secret = true;
        Balls b;
        const float other = s.piles[1].area();
        const auto unseen = [&] {
            for (const Ball &c : b.all) CHECK(c.veil || c.on == 2);
            for (const Crumb &c : s.w.crumbs) CHECK(c.veil);
        };
        CHECK(b.press(s.w, 300, 292, none));
        for (float at = 300; at < 600; at += 5) { b.drag(s.w, at, 292, 0.01f); b.step(s.w, 0.01f, 0, 0); unseen(); }
        b.rest(); b.release(s.w); frames(s, b, 1);
        CHECK(b.all.size() == 1 && b.all[0].on == 1 && b.all[0].veil);
        // it rolls off by itself: it does not lie down on the other window, close to the hidden edge
        b.all[0].vx = 600;
        for (int k = 0; k < 90; ++k) { frames(s, b, 0.03f); unseen(); for (const Ball &c : b.all) CHECK(c.on != 2); }
        CHECK(b.all.empty());
        // put on the other one by hand it stays, and is seen
        s.fill(0);
        CHECK(b.press(s.w, 300, 292, none));
        for (float at = 300; at < 1000; at += 5) { b.drag(s.w, at, 292, 0.01f); b.step(s.w, 0.01f, 0, 0); unseen(); }
        b.drag(s.w, 1000, 380, 0.01f); b.rest(); b.release(s.w); frames(s, b, 2);
        CHECK(b.all.size() == 1 && b.all[0].on == 2 && !b.all[0].veil);
        // smashed on the hidden one: the lumps are hidden and leave no snow on the other
        s.w.drop({200, 300, 500, 200}, s.piles[0].shed(1), 300, 0, true);
        CHECK(!s.w.crumbs.empty()); unseen();
        frames(s, b, 3);
        CHECK(std::abs(s.piles[1].area() - other) < 1);
        // the window is gone: nothing is left in the open
        CHECK(b.press(s.w, 300, 296, none) || true); b.release(s.w);
        s.w.bodies.erase(s.w.bodies.begin());
        s.w.throwUp(300, 200, 300, 0, 0, true);
        CHECK(s.w.crumbs.empty());
    }
    { // in front of a window above the hidden one a ball is seen, and does not vanish at the hidden lower end
        Scene s({{300, 100, 600, 700}, {200, 300, 500, 200}});
        calm(s); s.w.bodies[1].secret = true;
        Balls b;
        Ball c; c.id = 1; c.r = 20; c.x = 500; c.y = 480; c.from = 2;
        b.all.push_back(c);
        frames(s, b, 0.15f);
        CHECK(b.all.size() == 1 && !b.all[0].veil && !b.all[0].fading && b.all[0].y > 500);
    }
    { // below the lower end of its window a ball is gone; one that is let go in front of a window too
        for (const float x : {690.f, 450.f}) {
            Scene s({{200, 300, 500, 200}, {0, 850, 1600, 50}});
            calm(s);
            Balls b;
            Ball c; c.id = 1; c.r = 20; c.x = x; c.y = x > 600 ? 270 : 440;
            if (x > 600) { c.on = 1; c.at = 490; c.vx = 200; }
            b.all.push_back(c);
            float low = 0;
            for (int k = 0; k < 60; ++k) { frames(s, b, 0.03f); for (const Ball &y : b.all) low = std::max(low, y.y); }
            CHECK(b.all.empty() && low > 480 && low < 700);
        }
    }
    { // more than MAX: the smallest makes room, a press on snow always gives a ball
        Scene s({{0, 500, 1600, 300}}); calm(s);
        Balls b;
        for (int k = 0; k < int(Balls::MAX) + 5; ++k) { s.fill(0); make(s, b, 20 + k * 50, 20 + k * 50 + 25, 20 + k * 50 + 25, 460); }
        CHECK(b.all.size() <= Balls::MAX && b.all.size() > Balls::MAX / 2);
    }
    { // a taskbar gets shorter while its snow stays where it is
        Pile q; q.begin(1000, 0, 1);
        for (int k = 0; k < 2000; ++k) q.add(k % 1000, 20, 10, 24);
        const float mid = q.at(500);
        CHECK(!q.trim(200, 800).empty() && q.at(100) == 0 && q.at(900) == 0 && q.at(500) == mid);
        CHECK(q.resize(600, 200).empty() && q.at(300) == mid);
    }
    { // a hard landing breaks a figure
        Scene s({{200, 700, 1000, 100}}); s.fill(0); calm(s);
        Balls b;
        make(s, b, 300, 700, 800, 640); s.fill(0); make(s, b, 300, 330, b.all[0].x, 615);
        CHECK(b.all.size() == 2 && b.all[1].under);
        b.press(s.w, b.all[0].x, b.all[0].y, none); b.drag(s.w, 700, 100, 0.03f); b.rest(); b.release(s.w);
        frames(s, b, 4);
        CHECK(b.all.size() < 2 || !b.all[1].under);
    }
    { // carried to another window: let go above its edge or in front of it, even in passing, it stands there
        for (const float y : {200.f, 270.f, 330.f, 400.f}) {
            for (const float speed : {0.f, 300.f, 1500.f}) {
                if (speed > 1000 && y < 300) continue; // that is a throw
                Scene s({{100, 300, 500, 300}, {800, 300, 600, 400}}); s.fill(0); calm(s);
                Balls b;
                CHECK(b.press(s.w, 150, 292, none));
                for (float at = 150; at < 400; at += 5) b.drag(s.w, at, 292, 0.01f);
                for (float at = 400; at < 1100; at += 10) { b.drag(s.w, at, y, speed > 0 ? 10 / speed : 0.1f); b.step(s.w, 0.02f, 0, 0); }
                b.release(s.w);
                frames(s, b, 3);
                CHECK(b.all.size() == 1 && b.all[0].on == 2);
            }
        }
    }
    { // a thrown ball breaks a snowman, both balls of the same size break, a gentle touch does nothing
        const auto thrown = [&](float speed, float size) {
            Scene s({{0, 500, 1600, 400}}); s.fill(0); calm(s);
            Balls b;
            make(s, b, 300, 700, 800, 440);
            s.fill(0);
            make(s, b, 300, 400, b.all[0].x, b.all[0].y - b.all[0].r - 25);
            CHECK(b.all.size() == 2 && b.all[1].under);
            Ball c;
            c.id = 1000; c.r = size; c.x = b.all[1].x - 200; c.y = b.all[1].y - (speed > 800 ? 10 : 40); c.vx = speed;
            b.all.push_back(c);
            frames(s, b, 3);
            int whole = 0;
            for (const Ball &x : b.all) whole += x.under != 0;
            std::printf("thrown %.0f px/s, %.0f px: %zu balls left, %d on another\n", speed, size, b.all.size(), whole);
            return std::pair(b.all.size(), whole);
        };
        CHECK(thrown(1400, 24).first < 3);
        CHECK(thrown(1400, 24).second == 0);
        CHECK(thrown(1500, 12).second == 0);
        CHECK(thrown(20, 12).second >= 1);
    }
    { // swung by the pointer it breaks one too; the button stays ours until it goes up
        Scene s({{0, 500, 1600, 400}}); s.fill(0); calm(s);
        Balls b;
        make(s, b, 300, 700, 800, 440); s.fill(0); make(s, b, 300, 400, b.all[0].x, b.all[0].y - b.all[0].r - 25);
        CHECK(b.all.size() == 2 && b.all[1].under);
        s.fill(0);
        CHECK(b.press(s.w, 300, 492, none));
        for (float at = 300; at < 420; at += 5) b.drag(s.w, at, 492, 0.01f);
        const float y = b.all[1].y;
        for (float at = 420; at < 1100; at += 30) { b.drag(s.w, at, y, 0.02f); b.step(s.w, 0.02f, 0, 0); CHECK(b.holding()); }
        b.release(s.w);
        CHECK(!b.holding());
        frames(s, b, 3);
        for (const Ball &x : b.all) CHECK(!x.under);
    }
    { // a long fall breaks a ball into snow, a short one does not
        for (const float up : {150.f, 600.f}) {
            Scene s({{0, 800, 1600, 100}}); calm(s);
            Balls b;
            Ball c;
            c.id = 1; c.r = 25; c.x = 800; c.y = 800 - up;
            b.all.push_back(c);
            frames(s, b, 4);
            CHECK(b.all.size() == (up < 300 ? 1u : 0u));
            CHECK(up < 300 || s.piles[0].area() > 300);
        }
    }
    { // chaos: anything may happen in any order
        Scene s({{200, 300, 700, 300}, {100, 600, 1300, 200}});
        Balls b;
        Random q;
        bool down = false;
        for (int k = 0; k < 60000; ++k) {
            const float x = q.in(0, 1600), y = q.in(200, 640);
            const int what = int(q.next() * 40);
            if (what == 0) s.fill(int(q.next() * 2));
            if (what < 6 && !down) down = b.press(s.w, x, s.w.bodies[k % 2].box.y - q.in(0, 50), none);
            else if (what < 20 && down) b.drag(s.w, x, y, q.in(0, 0.05f));
            else if (what < 24 && down) { b.release(s.w); down = false; }
            if (what == 30) b.carried(s.w, 1 + k % 2, q.in(-2000, 2000), q.in(-3000, 3000), q.in(-3000, 3000));
            if (what == 31) b.lose(1 + k % 2);
            if (what == 32) b.resized(1 + k % 2, q.in(-40, 40));
            s.w.step(1 / 30.f);
            b.step(s.w, 1 / 30.f, x, y);
            CHECK(b.all.size() <= Balls::MAX);
            for (size_t i = 0; i < b.all.size(); ++i) {
                const Ball &c = b.all[i];
                CHECK(std::isfinite(c.x + c.y + c.r + c.lean + c.angle) && c.r <= b.biggest(s.w) + 0.01f);
                CHECK(c.under != c.id);
                if (c.under) CHECK(b.find(c.under) && b.find(c.under)->on == c.on);
                if (!c.under) CHECK(b.figure(c.id).size() <= size_t(Balls::TALL));
                for (const Ball &o : b.all) CHECK(o.id == c.id || !c.under || o.under != c.under);
            }
            if (failed > 5) break;
        }
        while (b.melt(1)) {}
        CHECK(b.all.empty());
    }
    std::puts(failed ? "snow: FAILED" : "snow: ok");
    return failed != 0;
}
