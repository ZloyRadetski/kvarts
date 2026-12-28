#!/usr/bin/env python3
"""Draws the wallpapers of the rice Liquid Glass: folded sheets of colour with light and dark places and clear edges, so
that glass over them has something to bend. Own drawing, nothing is taken from anywhere.
Usage: python3 docs/media/liquid-glass-wallpapers.py [WIDTH HEIGHT]"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "rices/liquid-glass/wallpapers"
W, H = (int(a) for a in sys.argv[1:3]) if len(sys.argv) > 2 else (3840, 2160)


def rgb(h): return np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255
def smooth(t): t = np.clip(t, 0, 1); return t * t * (3 - 2 * t)


def ramp(t, colours):
    """colours spread evenly over 0..1, mixed in linear light"""
    c = np.stack([rgb(x) ** 2.2 for x in colours]); t = np.clip(t, 0, 1) * (len(c) - 1)
    i = np.minimum(t.astype(int), len(c) - 2); f = smooth(t - i)[..., None]
    return c[i] * (1 - f) + c[i + 1] * f


def folds(name, back, sheets, light, seed):
    """sheets: (height of the edge, slope, swing, colours), from the farthest to the nearest"""
    rng = np.random.default_rng(seed)
    y, x = np.mgrid[0:H, 0:W].astype(np.float32); x /= H; y /= H
    img = ramp(0.75 * y + 0.2 * x, back)
    for at, slope, swing, colours in sheets:
        p = rng.uniform(0, 6.28, 4)
        edge = at + slope * (x - W / H / 2) + swing * (np.sin(1.9 * x + p[0]) + 0.45 * np.sin(3.7 * x + p[1]))
        d = y - edge                                                      # below the edge lies the sheet
        inside = np.clip(d * H / 1.5 + 0.5, 0, 1)[..., None]
        shadow = 1 - 0.55 * np.exp(-np.maximum(-d, 0) / 0.07)[..., None]     # it throws a shadow on what is behind
        turn = 0.5 + 0.5 * np.sin(4.2 * d + 1.3 * np.sin(1.4 * x + p[2]) + p[3])
        body = ramp(0.65 * np.clip(d / 0.75, 0, 1) + 0.35 * turn, colours)
        body = body + rgb(light) ** 2.2 * (0.55 * np.exp(-np.maximum(d, 0) / 0.012) + 0.16 * np.exp(-np.maximum(d, 0) / 0.09))[..., None]
        img = img * shadow * (1 - inside) + body * inside
    img = np.clip(img, 0, 1) ** (1 / 2.2) + rng.normal(0, 0.006, (H, W, 1))   # a little grain: no bands in the slopes
    Image.fromarray((np.clip(img, 0, 1) * 255 + 0.5).astype(np.uint8)).save(OUT / f"{name}.jpg", quality=90, subsampling=0)


OUT.mkdir(parents=True, exist_ok=True)
folds("Currents", ["#0a1030", "#16337a", "#4f8fe0"], [
    (0.30, -0.16, 0.07, ["#5fb4ff", "#2456c8", "#0c1c5c"]),
    (0.50, 0.12, 0.08, ["#8a6bff", "#4327a8", "#130c48"]),
    (0.68, -0.10, 0.06, ["#3fe0d8", "#0f6f9c", "#06213f"]),
    (0.88, 0.08, 0.05, ["#ff9e8a", "#a83a78", "#2a0f3e"])], "#dcefff", 4)
folds("Embers", ["#1a0b12", "#6d2030", "#f0915a"], [
    (0.28, 0.14, 0.07, ["#ffc27a", "#d8552f", "#4a1220"]),
    (0.52, -0.12, 0.08, ["#ff7d6b", "#96264a", "#2a0a22"]),
    (0.74, 0.10, 0.06, ["#ffdf9e", "#c9762c", "#3d1a12"])], "#fff0d8", 11)
folds("Shore", ["#f4f7fb", "#cfe2f2", "#8fbfe0"], [
    (0.36, -0.12, 0.06, ["#ffffff", "#bfe3ea", "#5fa9c0"]),
    (0.58, 0.10, 0.07, ["#fff4e4", "#efcfae", "#b98a68"]),
    (0.80, -0.08, 0.05, ["#d9f3ec", "#74bdb4", "#1f6470"])], "#ffffff", 23)
