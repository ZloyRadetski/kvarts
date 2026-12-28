// The shape of corners (`cornered` in liquid.h), run by test.sh. The few words of GLSL it uses are given here.
#include <algorithm>
#include <cmath>
#include <cstdio>

struct vec2 {
    float x, y;
    vec2(float a, float b) : x(a), y(b) {}
    vec2(float a) : x(a), y(a) {}
};
static vec2 operator+(vec2 a, float b) { return {a.x + b, a.y + b}; }
static vec2 operator/(vec2 a, float b) { return {a.x / b, a.y / b}; }
static float min(float a, float b) { return std::min(a, b); }
static float max(float a, float b) { return std::max(a, b); }
static vec2 max(vec2 a, float b) { return {max(a.x, b), max(a.y, b)}; }
static float length(vec2 a) { return std::hypot(a.x, a.y); }
static float clamp(float v, float a, float b) { return std::clamp(v, a, b); }
static float mix(float a, float b, float t) { return a + (b - a) * t; }
static vec2 pow(vec2 a, vec2 b) { return {std::pow(a.x, b.x), std::pow(a.y, b.y)}; }
using std::log;
using std::pow;

#include "cornered.inc"

static int failed = 0;
static void near(float got, float wanted, float by, const char *what, float at)
{
    if (!(std::abs(got - wanted) <= by)) {
        std::printf("FAIL %s at %g: %g, wanted %g\n", what, at, got, wanted);
        ++failed;
    }
}

/// where the edge of a corner lies: how far in from the side it is, `along` from the end of the box
static float in(float along, float r, float least, float ramp)
{
    float low = 0, high = r;
    for (int i = 0; i < 40; ++i) {
        const float mid = (low + high) / 2;
        (cornered(vec2(-along, -mid), r, least, ramp) > 0 ? low : high) = mid;
    }
    return low;
}

int main()
{
    const float r = 40, roomy = 200;
    for (float x = -90; x <= 12; x += 1.7f) {
        for (float y = -90; y <= 12; y += 1.3f) {
            const float arc = std::min(std::max(x, y) + r, 0.0f) + std::hypot(std::max(x + r, 0.0f), std::max(y + r, 0.0f)) - r;
            near(cornered(vec2(x, y), r, roomy, 0), arc, 0.001f, "without ramp it is the arc", x);
            // no room to curve in: a capsule or a circle
            near(cornered(vec2(x, y), r, r, 1), arc, 0.01f, "a capsule stays a capsule", x);
            // it never reaches outside the arc: blur regions and input stay arcs, and nothing is clipped by them
            if (arc > 0.02f && !(cornered(vec2(x, y), r, roomy, 1) > 0)) {
                std::printf("FAIL the continuous corner reaches outside the arc at %g %g\n", x, y);
                ++failed;
            }
        }
    }
    // at 45 degrees it passes where the arc did
    const float corner = r * (1 - 1 / std::sqrt(2.0f));
    near(cornered(vec2(-corner, -corner), r, roomy, 1), 0, 0.02f, "the same point at 45 degrees", corner);
    // it leaves the side earlier than the arc, and gently
    near(in(r, r, roomy, 0), 0, 0.01f, "the arc begins at r", r);
    near(in(r, r, roomy, 1), 0.49f, 0.05f, "the continuous corner has begun at r", r);
    near(in(1.4198f * r, r, roomy, 1), 0, 0.01f, "and begins at 1.42 r", r);
    near(in(1.3f * r, r, roomy, 1), 0, 0.1f, "almost flat near its beginning", 1.3f * r);
    // no jump between the arc and the full curve as the room grows
    for (float least = r; least < 2 * r; least += 0.5f) {
        near(in(r / 2, r, least + 0.5f, 1), in(r / 2, r, least, 1), 0.3f, "room changes the shape smoothly", least);
    }
    // a line of a pixel is a pixel wide at 45 degrees as well
    const float step = 0.5f / std::sqrt(2.0f);
    near(cornered(vec2(-corner + step, -corner + step), r, roomy, 1) - cornered(vec2(-corner - step, -corner - step), r, roomy, 1), 1, 0.03f,
         "distances are true at the edge", corner);
    std::printf(failed ? "%d checks failed\n" : "the corners are right\n", failed);
    return failed != 0;
}
