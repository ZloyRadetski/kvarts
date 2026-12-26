"""Fills an invented home folder for the pictures: demo_files.py HOME REPO"""
import os, shutil, sys, zipfile
from pathlib import Path
home, repo = Path(sys.argv[1]), Path(sys.argv[2])
for d in ("Desktop", "Documents/Project", "Documents/Notes", "Downloads", "Music", "Pictures/Wallpapers", "Pictures/Sketches", "Videos"):
    (home / d).mkdir(parents=True, exist_ok=True)
for p in sorted((repo / "packages/wallpapers").glob("*.jpg")):
    shutil.copy(p, home / "Pictures/Wallpapers" / p.name)
shutil.copy(repo / "shell/showcase/sphere.png", home / "Pictures/Sketches/Sphere.png")
text = {"Documents/Project/Readme.md": "# Project\n\nA short plan.\n", "Documents/Project/plan.txt": "First, second, third.\n",
        "Documents/Notes/Ideas.md": "# Ideas\n\n- a quieter panel\n", "Documents/Notes/Reading list.md": "# Reading list\n",
        "Documents/Project/main.rs": 'fn main() {\n    println!("Hello, Kvarts");\n}\n', "Downloads/table.csv": "name,value\none,1\ntwo,2\n"}
for n, t in text.items(): (home / n).write_text(t)
with zipfile.ZipFile(home / "Downloads/Archive.zip", "w") as z: z.writestr("inside.txt", "inside")
(home / ".config/user-dirs.dirs").write_text("".join(f'XDG_{k}_DIR="$HOME/{v}"\n' for k, v in dict(DESKTOP="Desktop", DOCUMENTS="Documents",
    DOWNLOAD="Downloads", MUSIC="Music", PICTURES="Pictures", VIDEOS="Videos").items()))
wall = "/home/kvarts/.local/share/kvarts/builtin/wallpapers/" + os.environ.get("KVARTS_DEMO_WALL", "Halftone Moon.jpg")
prof = home / ".config/kvarts/profiles/default"; prof.mkdir(parents=True)
# a desktop with a few widgets: kind, side, offset and size in cells of 24 px
import json, time
W = [("clock", "left", "top", 3, 3, 18, 7), ("week", "left", "top", 3, 11, 18, 6), ("todo", "left", "top", 3, 18, 18, 11),
     ("quote", "left", "top", 3, 30, 18, 7)]
wall_widgets = [] if os.environ.get("KVARTS_DEMO_PLAIN") else [dict(uid=k, kind=k, ax=ax, ay=ay, cx=x, cy=y, cw=w, ch=h, behind=False) for k, ax, ay, x, y, w, h in W]
data = home / ".local/share/kvarts/widget-data"; data.mkdir(parents=True)
(data / "todo.json").write_text(json.dumps({"tasks": [{"t": t, "done": d} for t, d in
    (("Draw the sheet", True), ("Cut the corners", True), ("Rule the hairlines", False), ("Ship it", False))]}))
(prof / "widgets").mkdir()
(prof / "widgets/quote.json").write_text(json.dumps({"lines": ["One light, one white action — Facet"]}))
(prof / "config.toml").write_text(f'[wallpaper]\npath = "{wall}"\n\n[desktop]\nwidgets = {json.dumps(json.dumps(wall_widgets))}\n'
    + '\n[locale]\nlang = "en"\n\n[file_picker]\nview = "grid"\n' + os.environ.get("KVARTS_DEMO_CONFIG", ""))
