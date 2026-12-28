#!/usr/bin/env python3
"""Draws the wallpapers of the rice Tone: a few large calm shapes in tones of one colour. Own drawing, nothing is taken
from anywhere. Usage: python3 docs/media/tone-wallpapers.py [WIDTH HEIGHT]"""
import sys
from pathlib import Path
import numpy as np
from PIL import Image

OUT = Path(__file__).resolve().parents[2] / "rices/tone/wallpapers"
W, H = (int(a) for a in sys.argv[1:3]) if len(sys.argv) > 2 else (3840, 2160)


def draw(name, sky, disc, hills):
    """disc: (x, y, radius, colour); hills: (height, swing, waves, phase, colour), from the farthest to the nearest"""
    y, x = np.mgrid[0:H, 0:W].astype(np.float32); x /= H; y /= H
    img = np.empty((H, W, 3), np.float32)
    rgb = lambda h: np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32)
    img[:] = rgb(sky)

    def lay(d, colour):                          # d > 0 is inside, in parts of the height; the edge is one pixel soft
        a = np.clip(d * H + 0.5, 0, 1)[..., None]
        img[:] = img * (1 - a) + rgb(colour) * a

    cx, cy, r, colour = disc
    lay(r - np.hypot(x - cx, y - cy), colour)
    for at, swing, waves, phase, colour in hills:
        lay(y - at - swing * np.sin(waves * x + phase), colour)
    Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).quantize(64, dither=Image.Dither.NONE).save(OUT / name, optimize=True)


def petals(name, ground, colours):
    """Three large rounds that lie over one another, from the back to the front: (x, y, radius, bumps, colour)"""
    y, x = np.mgrid[0:H, 0:W].astype(np.float32); x /= H; y /= H
    img = np.empty((H, W, 3), np.float32)
    rgb = lambda h: np.array([int(h[i:i + 2], 16) for i in (1, 3, 5)], np.float32)
    img[:] = rgb(ground)
    for cx, cy, r, bumps, colour in colours:
        a = np.arctan2(y - cy, x - cx)
        d = r * (1 + 0.07 * np.cos(bumps * a)) - np.hypot(x - cx, y - cy)
        m = np.clip(d * H + 0.5, 0, 1)[..., None]
        img = img * (1 - m) + rgb(colour) * m
    Image.fromarray(np.clip(img, 0, 255).astype(np.uint8)).quantize(64, dither=Image.Dither.NONE).save(OUT / name, optimize=True)


OUT.mkdir(parents=True, exist_ok=True)
draw("Hills.png", "#a9c6a4", (1.22, 0.40, 0.20, "#dcebcf"), [
    (0.56, 0.060, 2.6, 0.4, "#86ab84"), (0.68, 0.075, 2.1, 2.3, "#5f8a63"), (0.80, 0.060, 2.9, 4.4, "#3f6847"), (0.93, 0.055, 2.3, 0.9, "#28492f")])
draw("Dunes.png", "#e3b79a", (0.52, 0.36, 0.17, "#f7e0c8"), [
    (0.55, 0.050, 2.2, 1.6, "#cf9474"), (0.67, 0.080, 1.9, 3.6, "#ac6b50"), (0.81, 0.060, 2.6, 0.2, "#814a3a"), (0.94, 0.050, 2.1, 2.6, "#553028")])
petals("Petals.png", "#aab4dd", [
    (1.50, 0.18, 0.46, 12, "#8f9bd0"), (0.30, 0.86, 0.52, 9, "#6f7cb8"), (1.42, 0.94, 0.38, 8, "#4c5790"), (0.36, 0.20, 0.17, 12, "#dfe3f7")])
