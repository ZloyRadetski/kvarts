#!/usr/bin/env python3
"""Draws the built-in wallpapers: python3 build.py [WIDTH HEIGHT]   (needs numpy and Pillow)

They follow the look of the system (docs/facet/look.md): near-black paper, thin light lines, one red mark at most.
Every picture is computed here, so nobody else's work is in it.
"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image

W, H = (int(sys.argv[1]), int(sys.argv[2])) if len(sys.argv) > 2 else (3840, 2160)
U = H / 1080                                    # one pixel of a 1080p screen
PAPER, INK, RED = 11.0, np.array([235.0, 235, 235]), np.array([226.0, 52, 42])
HERE = Path(__file__).parent
Y, X = np.mgrid[0:H, 0:W].astype(np.float32)


def noise(rng, cells, octaves=4, w=W, h=H):
    """Smooth noise, about -1..1: small random grids enlarged and added up."""
    out, amp, total = np.zeros((h, w), np.float32), 1.0, 0.0
    for o in range(octaves):
        n = cells * 2 ** o
        g = rng.uniform(-1, 1, (max(2, n * h // w) + 3, n + 3)).astype(np.float32)
        out += amp * np.asarray(Image.fromarray(g).resize((w, h), Image.BICUBIC))
        total += amp; amp *= .45
    return out / total


def line(dist, width):
    """Coverage of a line `width` px wide at the distance `dist` (px)."""
    return np.clip(width / 2 + .5 - np.abs(dist), 0, 1)


def save(name, light, red=None):
    a = np.clip(light, 0, 1)[..., None]
    img = PAPER * (1 - a) + INK * a
    if red is not None:
        r = np.clip(red, 0, 1)[..., None]; img = img * (1 - r) + RED * r
    Image.fromarray(np.clip(img + .5, 0, 255).astype(np.uint8)).save(HERE / name, quality=88, optimize=True)
    print(name, (HERE / name).stat().st_size // 1024, "KB")


def crosses(step=120, arm=4, alpha=.16):
    dx, dy = (X + step * U / 2) % (step * U) - step * U / 2, (Y + step * U / 2) % (step * U) - step * U / 2
    return alpha * np.maximum(line(dx, U) * (np.abs(dy) < arm * U), line(dy, U) * (np.abs(dx) < arm * U))


def halftone_moon():
    rng, cx, cy, r, cell = np.random.default_rng(7), W * .66, H * .52, H * .36, 7.5 * U
    # turned by 45 degrees, as a printer's screen
    a, b = (X + Y) / 2 ** .5, (X - Y) / 2 ** .5
    ga, gb = (np.floor(a / cell) + .5) * cell, (np.floor(b / cell) + .5) * cell
    px, py = (ga + gb) / 2 ** .5, (ga - gb) / 2 ** .5         # the centre of the dot this pixel belongs to
    nx, ny = (px - cx) / r, (py - cy) / r
    z = np.sqrt(np.clip(1 - nx * nx - ny * ny, 0, 1))
    seas = noise(rng, 9, 5)
    sample = seas[np.clip(py, 0, H - 1).astype(int), np.clip(px, 0, W - 1).astype(int)]
    lit = np.clip(-.62 * nx - .42 * ny + .62 * z, 0, 1) * np.clip(.86 + .95 * sample, .12, 1.15)
    lit *= nx * nx + ny * ny < 1
    rad = cell * .62 * np.sqrt(np.clip(lit, 0, 1))
    dots = np.clip(rad - np.hypot(X - px, Y - py) + .5, 0, 1) * (rad > .3)
    d = np.hypot(X - cx, Y - cy)
    ring = .30 * line(d - r * 1.12, U)
    ang = np.degrees(np.arctan2(Y - cy, X - cx)) % 360
    tick = np.abs((ang + 1.5) % 3 - 1.5) * np.pi / 180 * d
    long = np.abs((ang + 15) % 30 - 15) < 1
    ring = np.maximum(ring, .38 * line(tick, U) * (d > r * 1.12) * (d < r * np.where(long, 1.165, 1.14)))
    red = line((ang - 318 + 180) % 360 * np.pi / 180 * d - np.pi * d, 3 * U) * (d > r * 1.10) * (d < r * 1.19)
    save("Halftone Moon.jpg", np.maximum(dots * .92, ring), red)


def isolines():
    rng = np.random.default_rng(23)
    f = noise(rng, 3, 3) * 15
    gy, gx = np.gradient(f)
    g = np.hypot(gx, gy) + 1e-6
    near = np.abs(f - np.round(f)) / g
    main = np.round(f) % 5 == 0
    save("Isolines.jpg", np.where(main, .50 * line(near, 1.6 * U), .21 * line(near, U)))


def ridges():
    rng, img, red = np.random.default_rng(5), np.zeros((H, W), np.float32), np.zeros((H, W), np.float32)
    x, rows = np.arange(W), 46
    field = noise(rng, 26, 3, W, rows)
    env = np.exp(-((x / W - .5) / .17) ** 2)
    ys = np.arange(H)[:, None]
    for i in range(rows):
        base = H * (.30 + .52 * i / (rows - 1))
        lift = np.clip(field[i] + .42, 0, None) ** 1.4 * env * H * .125 + np.abs(field[(i * 7) % rows]) * 3 * U
        y = base - lift
        slope = np.sqrt(1 + np.gradient(y) ** 2)
        inside = (x > W * .2) & (x < W * .8)
        img *= np.where((ys > y) & inside, 0, 1); red *= np.where((ys > y) & inside, 0, 1)
        c = line((ys - y) / slope, 1.5 * U) * inside
        if i == 30: red = np.maximum(red, c)
        else: img = np.maximum(img, c * (.35 + .5 * i / rows))
    save("Ridges.jpg", img, red)


def orbits():
    rng, img, red = np.random.default_rng(11), crosses(), np.zeros((H, W), np.float32)
    cx, cy, tilt = W * .5, H * .5, np.radians(-18)
    u, v = (X - cx) * np.cos(tilt) + (Y - cy) * np.sin(tilt), -(X - cx) * np.sin(tilt) + (Y - cy) * np.cos(tilt)
    v = v / .42
    d, ang = np.hypot(u, v), np.degrees(np.arctan2(v, u)) % 360
    grad = np.maximum(np.hypot(u, v / .42) / np.maximum(d, 1), 1e-3)            # an ellipse's line keeps its width all the way round
    for k, r in enumerate([110, 175, 262, 372, 500, 655, 840]):
        r *= U
        dash = 1 if k % 2 == 0 else ((ang * r / U / 57.3) % 12 < 7)
        img = np.maximum(img, (.5 - .045 * k) * line((d - r) / grad, 1.2 * U) * dash)
        t = rng.uniform(0, 2 * np.pi)
        pu, pv = r * np.cos(t), r * np.sin(t) * .42
        px, py = cx + pu * np.cos(tilt) - pv * np.sin(tilt), cy + pu * np.sin(tilt) + pv * np.cos(tilt)
        q, size = np.hypot(X - px, Y - py), (5 + 1.6 * k) * U
        img *= q > size + 5 * U; red *= q > size + 5 * U
        dot = np.clip(size - q + .5, 0, 1)
        if k == 3: red = np.maximum(red, dot)
        else: img = np.maximum(img, dot * .9 if k % 2 == 0 else line(q - size, 1.4 * U) * .8)
    q = np.hypot(X - cx, Y - cy)
    img = np.maximum(img, np.clip(34 * U - q + .5, 0, 1) * .95)
    save("Orbits.jpg", img, red)


def sheet():
    img = crosses(120, 5, .30)
    for along, across, size in ((X, Y, H), (Y, X, W)):
        t = along / U
        near = np.abs((t + 6) % 12 - 6) * U
        n = np.round(t / 12)
        far = np.where(n % 10 == 0, 18, np.where(n % 5 == 0, 12, 7)) * U
        edge = np.minimum(across, size - 1 - across)
        img = np.maximum(img, .34 * line(near, U) * (edge < far))
    save("Sheet.jpg", img, line(X - W * .625, 2 * U) * (Y < 26 * U))


for draw in (halftone_moon, isolines, ridges, orbits, sheet): draw()
