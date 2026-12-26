#!/usr/bin/env python3
"""Draws the Kvarts mark (shell/kvarts/assets/kvarts-logo.svg) as block characters for fastfetch.
Each of the three shards gets its own colour slot ($1..$3), so the logo can shade from bright to dim.
Usage: gen-logo.py [columns] > kvarts.txt"""
import re, subprocess, sys, io
from PIL import Image

cols = int(sys.argv[1]) if len(sys.argv) > 1 else 38
import os
root = os.path.dirname(os.path.abspath(__file__))
svg = open(os.path.join(root, "../../shell/kvarts/assets/kvarts-logo.svg")).read()
paths = re.findall(r'<path d="([^"]+)"', svg)
W = cols
masks = []
for i, d in enumerate(paths):
    one = f'<svg xmlns="http://www.w3.org/2000/svg" width="512" height="512" viewBox="0 0 512 512"><path d="{d}" fill="#fff"/></svg>'
    png = subprocess.run(["rsvg-convert", "-w", str(W * 4), "-h", str(W * 4 // 2 * 1)], input=one.encode(), capture_output=True, check=True).stdout
    # square viewBox squashed to half height: a terminal cell is about twice as tall as wide, one cell holds 2 pixel rows
    im = Image.open(io.BytesIO(png)).convert("RGBA").resize((W, W // 2 * 2 // 1), Image.BOX)
    masks.append(im.getchannel("A"))
H = masks[0].size[1]
def label(x, y):
    best, v = 0, 100
    for i, m in enumerate(masks):
        a = m.getpixel((x, y))
        if a > v: best, v = i + 1, a
    return best
rows = []
for y in range(0, H, 2):
    line, last = "", 0
    for x in range(W):
        t, b = label(x, y), label(x, y + 1) if y + 1 < H else 0
        if t and b: ch, c = "█", t if t == b else b
        elif t: ch, c = "▀", t
        elif b: ch, c = "▄", b
        else: ch, c = " ", last
        if ch != " " and c != last:
            line += f"${c}"; last = c
        line += ch
    rows.append(line.rstrip())
while rows and not rows[0].strip(): rows.pop(0)
while rows and not rows[-1].strip(): rows.pop()
# every row starts with a colour so a row never inherits one from the row above
print("\n".join(r if r.startswith("$") or not r.strip() else "$1" + r for r in rows))
