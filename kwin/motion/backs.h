// Which colours a window's background is made of: a program does not say it, so they are read from its picture. Flat
// colours that fill a fair part of it are background; a photo or a film has none. Without KWin, so that test.cpp can
// check it.
#pragma once
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <unordered_map>
#include <vector>

namespace backs
{
using Colour = std::array<float, 3>; // 0…1
constexpr size_t most = 4; // the shader has room for as many
constexpr double least = 0.05; // the part of the picture a colour has to fill
constexpr float apart = 0.03f; // nearer ones are one colour for the shader anyway

/// `rgba`: premultiplied, 8 bits each, `count` pixels; the commonest colour comes first
inline std::vector<Colour> find(const uint8_t *rgba, size_t count)
{
    struct Bin {
        uint32_t n = 0;
        std::array<double, 3> sum{};
    };
    // 5 bits per channel = 32,768 bins; reused thread-locally with O(touched) reset -> 0 heap allocs per drag
    thread_local std::vector<Bin> bins(32768);
    thread_local std::vector<uint16_t> touched;
    touched.clear();
    size_t seen = 0;
    for (size_t i = 0; i < count; ++i) {
        const uint8_t *p = rgba + i * 4;
        if (p[3] < 32) {
            continue; // the corners
        }
        ++seen;
        std::array<double, 3> c;
        uint32_t key = 0;
        for (int k = 0; k < 3; ++k) {
            c[k] = std::min(1.0, double(p[k]) / p[3]);
            key = key << 5 | uint32_t(c[k] * 31.99);
        }
        Bin &b = bins[key];
        if (b.n == 0) {
            touched.push_back(uint16_t(key));
        }
        ++b.n;
        for (int k = 0; k < 3; ++k) {
            b.sum[k] += c[k];
        }
    }
    std::vector<const Bin *> large;
    for (uint16_t key : touched) {
        const Bin &b = bins[key];
        if (b.n >= seen * least) {
            large.push_back(&b);
        }
    }
    std::ranges::sort(large, [](const Bin *a, const Bin *b) { return a->n > b->n; });
    std::vector<Colour> out;
    for (const Bin *b : large) {
        const Colour c{float(b->sum[0] / b->n), float(b->sum[1] / b->n), float(b->sum[2] / b->n)};
        const bool known = std::ranges::any_of(out, [&](const Colour &o) {
            return std::max({std::abs(o[0] - c[0]), std::abs(o[1] - c[1]), std::abs(o[2] - c[2])}) < apart;
        });
        if (!known && out.size() < most) {
            out.push_back(c);
        }
    }
    for (uint16_t key : touched) {
        bins[key] = Bin{};
    }
    return out;
}
}
