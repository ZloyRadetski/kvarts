#!/usr/bin/env python3
"""compare.py A B [MASKS]: every scene of two shoot.sh folders, pixel by pixel. Writes <B>/diff/<scene>.png
(changed pixels red over the dimmed picture). Exit status 1 when anything differs or a scene is missing."""
import os, sys
from PIL import Image, ImageChops, ImageDraw

a_dir, b_dir = sys.argv[1:3]
# the graphics card rounds some soft edges one level apart from run to run (at most about 200 pixels seen). A colour
# that really changed by one level covers far more than this.
NOISE = 500
masks = {}
with open(sys.argv[3] if len(sys.argv) > 3 else os.path.join(os.path.dirname(__file__), "masks.txt")) as f:
    for line in f:
        p = line.split("#")[0].split()
        if p:
            masks.setdefault(p[0], []).append(tuple(map(int, p[1:5])))

def scenes(d):
    return {f[:-4] for f in os.listdir(d) if f.endswith(".png")}

left, right = scenes(a_dir), scenes(b_dir)
if not left | right:
    sys.exit("compare: no pictures in either folder")
bad = 0
for name in sorted(left | right):
    if name not in left or name not in right:
        print(f"{name}: missing in {a_dir if name not in left else b_dir}")
        bad += 1
        continue
    a, b = (Image.open(os.path.join(d, name + ".png")).convert("RGB") for d in (a_dir, b_dir))
    out = os.path.join(b_dir, "diff", name + ".png")
    if os.path.exists(out):
        os.remove(out)
    if a.size != b.size:
        print(f"{name}: size {a.size} -> {b.size}")
        bad += 1
        continue
    for img in (a, b):
        for x, y, w, h in masks.get(name, []):
            ImageDraw.Draw(img).rectangle((x, y, x + w - 1, y + h - 1), fill=(255, 0, 255))
    r, g, bl = ImageChops.difference(a, b).split()
    worst = ImageChops.lighter(ImageChops.lighter(r, g), bl)
    changed = worst.point(lambda v: 255 if v else 0)
    box = changed.getbbox()
    note = " (with a mask)" if name in masks else ""
    if box is None:
        print(f"{name}: identical{note}")
        continue
    rounding = changed.histogram()[255]
    if worst.getextrema()[1] <= 1 and rounding <= NOISE:
        print(f"{name}: identical{note}, {rounding} pixels one level apart (rounding)")
        continue
    bad += 1
    count = changed.histogram()[255]
    print(f"{name}: {count} pixels differ in x={box[0]} y={box[1]} w={box[2] - box[0]} h={box[3] - box[1]}{note}")
    os.makedirs(os.path.dirname(out), exist_ok=True)
    pic = b.point(lambda v: v // 3)
    pic.paste((255, 0, 0), mask=changed)
    pic.save(out)
print(f"compare: {len(left | right) - bad} of {len(left | right)} scenes identical")
sys.exit(1 if bad else 0)
