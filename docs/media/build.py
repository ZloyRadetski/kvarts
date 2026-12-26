#!/usr/bin/env python3
"""Draws the pictures of README.md and README.ru.md into docs/media/readme/ in the Facet look (docs/facet/look.md).

GitHub shows an SVG without our fonts, so every letter is written as an outline. Needs python-fonttools."""
import math
from pathlib import Path
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

HERE = Path(__file__).parent; FONTS = HERE.parents[1] / "fonts"; OUT = HERE / "readme"; OUT.mkdir(exist_ok=True)
C = dict(well="#080808", sheet="#0c0c0c", paper="#111111", raised="#242424", line="#303030", plate="#3a3a3a", bright="#f2f2f2",
         ink="#d8d8d8", dim="#a3a3a3", faint="#828282", red="#e2342a")
def onest(w): return instantiateVariableFont(TTFont(FONTS / "Onest.ttf"), {"wght": w})
F = {"bold": onest(700), "ui": onest(450), "mono": TTFont(FONTS / "IBMPlexMono-Regular.ttf"), "monob": TTFont(FONTS / "IBMPlexMono-Bold.ttf")}

def text(x, y, s, size, font="ui", fill="ink", gap=0.0, anchor="start"):
    f = F[font]; gs = f.getGlyphSet(); cmap = f.getBestCmap(); k = size / f["head"].unitsPerEm
    w = sum(gs[cmap[ord(c)]].width * k + gap for c in s) - gap
    x -= {"start": 0, "middle": w / 2, "end": w}[anchor]; pen = SVGPathPen(gs, ntos=lambda v: f"{v:.2f}".rstrip("0").rstrip("."))
    for c in s:
        g = gs[cmap[ord(c)]]; g.draw(TransformPen(pen, (k, 0, 0, -k, x, y))); x += g.width * k + gap
    return f'<path fill="{C[fill]}" d="{pen.getCommands()}"/>', w
def t(*a, **k): return text(*a, **k)[0]
def line(x1, y1, x2, y2, c="line", w=1): return f'<path d="M{x1:g} {y1:g}L{x2:g} {y2:g}" stroke="{C[c]}" stroke-width="{w}"/>'
def cut(x, y, w, h, c=10, fill="paper", stroke="line"):
    return (f'<path d="M{x+c} {y}H{x+w-c}L{x+w} {y+c}V{y+h-c}L{x+w-c} {y+h}H{x+c}L{x} {y+h-c}V{y+c}Z" fill="{C[fill]}" stroke="{C[stroke]}"/>')
def ruler(x, y, w, step=8, up=5, big=10, every=10, red=None):
    d = "".join(f"M{x+i*step+.5:g} {y}v{big if i % every == 0 else up}" for i in range(int(w // step) + 1))
    s = f'<path d="{d}" stroke="{C["plate"]}"/>'
    return s + (line(x + red * step + .5, y, x + red * step + .5, y + 16, "red", 2) if red is not None else "")
def cross(x, y): return f'<path d="M{x-5} {y}h10M{x} {y-5}v10" stroke="{C["faint"]}"/>'
def save(name, w, h, body, title):
    (OUT / name).write_text(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" fill="none" role="img" '
                            f'aria-label="{title}"><title>{title}</title>{body}</svg>\n')

MARK = ["M132.27 136.52L90.66 208.59L128.70 242.62L128.70 251.95L198.84 268.36L198.84 223.00L256.00 190.00L256.09 190.05L307.31 135.45L297.61 89.11L214.39 89.11L203.94 139.07L180.76 152.45Z",
        "M90.66 303.41L132.27 375.48L180.76 359.55L203.94 372.93L214.39 422.89L297.61 422.89L308.06 372.93L316.14 368.27L295.28 299.32L256.00 322.00L198.84 289.00L198.84 288.90L125.95 271.84Z",
        "M379.73 375.48L421.34 303.41L383.30 269.38L383.30 242.62L421.34 208.59L379.73 136.52L331.24 152.45L323.16 147.78L273.88 200.32L313.16 223.00L313.16 289.00L313.07 289.05L334.75 360.71Z"]
def mark(x, y, size): return f'<g transform="translate({x} {y}) scale({size/332:.4f}) translate(-90 -89)" fill="{C["bright"]}">' + "".join(f'<path d="{d}"/>' for d in MARK) + "</g>"

def halftone(cx, cy, r, step=11):
    """a lit ball of dots"""
    d = []; n = int(r / step) + 1; lx, ly, lz = -.55, -.5, .67
    for j in range(-n, n + 1):
        for i in range(-n - 1, n + 1):
            x, y = (i + (j % 2) / 2) * step, j * step * .87; q = (x * x + y * y) / (r * r)
            if q >= 1: continue
            v = max(0, (x * lx + y * ly) / r + math.sqrt(1 - q) * lz); a = (v ** .8) * step * .56
            if a > .5: d.append(f"M{cx+x-a:.1f} {cy+y:.1f}a{a:.1f} {a:.1f} 0 1 0 {2*a:.1f} 0a{a:.1f} {a:.1f} 0 1 0-{2*a:.1f} 0")
    return f'<path fill="{C["ink"]}" d="{"".join(d)}"/>'

def banner(name, lead, fields, title):
    W, H = 1280, 520; b = cut(.5, .5, W - 1, H - 1, 18, "sheet"); b += ruler(40, 24, 1200, red=97)
    b += "".join(cross(x, y) for x in (40, 1240) for y in (76, 444))
    b += halftone(992, 262, 158); R = 190
    b += "".join(line(992 + math.cos(a) * R, 262 + math.sin(a) * R, 992 + math.cos(a) * (R + (12 if i % 15 == 0 else 5)), 262 + math.sin(a) * (R + (12 if i % 15 == 0 else 5)), "plate")
                 for i in range(180) for a in [math.radians(i * 2)])
    b += f'<circle cx="992" cy="262" r="{R}" stroke="{C["line"]}"/>'; a = math.radians(-42)
    b += line(992 + math.cos(a) * (R - 6), 262 + math.sin(a) * (R - 6), 992 + math.cos(a) * (R + 16), 262 + math.sin(a) * (R + 16), "red", 2)
    b += mark(80, 96, 58) + t(74, 268, "Kvarts", 128, "bold", "bright", -3)
    for i, s in enumerate(lead): b += t(80, 322 + i * 34, s, 24, "ui", "dim")
    x = 80; b += line(80, 408, 700, 408)
    for k, v in fields:
        b += t(x, 432, k, 12, "mono", "faint", 1.4) + t(x, 454, v, 14, "monob", "ink", .4); x += 620 / len(fields)
    save(name, W, H, b + line(40, 490, 1240, 490), title)

def head(name, num, title, latin):
    W, H = 1280, 72; s, w = text(76, 45, title, 30, "bold", "bright", -.3); e, lw = text(1240, 41, latin, 13, "mono", "faint", 1.8, "end")
    b = cut(.5, .5, W - 1, H - 1, 10, "sheet") + t(28, 42, num, 14, "monob", "faint", 1.4) + s + e
    save(name, W, H, b + line(76 + w + 24, 36.5, 1240 - lw - 24, 36.5) + line(76 + w + 24, 30, 76 + w + 24, 43, "red", 2), title)

def layers(name, rows, title):
    """who talks to whom: programs, sockets, daemons, the compositor"""
    W, rh = 1280, 104; H = 40 + len(rows) * rh; b = cut(.5, .5, W - 1, H - 1, 18, "sheet")
    for i, (label, note, items) in enumerate(rows):
        y = 28 + i * rh; b += t(36, y + 32, label, 20, "bold", "bright") + t(36, y + 56, note, 13, "ui", "faint")
        cw = (W - 300 - 36 - 10 * (len(items) - 1)) / len(items)
        for j, s in enumerate(items):
            x = 300 + j * (cw + 10); b += cut(round(x) + .5, y + 8.5, round(cw), 62, 6, "paper") + t(x + cw / 2, y + 44, s, 14, "mono", "ink", 0, "middle")
        if i + 1 < len(rows) and rows[i + 1][0]: b += line(300, y + 88.5, W - 36, y + 88.5)
    save(name, W, H, b, title)

def foot(name, left, right):
    b = cut(.5, .5, 1279, 87, 10, "sheet") + ruler(40, 10, 1200, red=149) + mark(40, 40, 26) + t(82, 59, left, 13, "mono", "dim", 1.2) + t(1240, 59, right, 13, "mono", "faint", 1.2, "end")
    save(name, 1280, 88, b, "Kvarts")

banner("banner.svg", ["A Wayland desktop drawn like a technical sheet.", "Every part of it can be swapped for your own."],
       [("COMPOSITOR", "KWin"), ("SHELL", "Quickshell"), ("DAEMONS", "Rust"), ("LICENCE", "GPL-3.0+")], "Kvarts: a Wayland desktop on KWin, Quickshell and Rust")
banner("banner.ru.svg", ["Рабочий стол Wayland, начерченный как лист.", "Любую его часть можно заменить своей."],
       [("КОМПОЗИТОР", "KWin"), ("ОБОЛОЧКА", "Quickshell"), ("СЛУЖБЫ", "Rust"), ("ЛИЦЕНЗИЯ", "GPL-3.0+")], "Kvarts: рабочий стол Wayland на KWin, Quickshell и Rust")
for key, num, en, ru, latin in [("principles", "I", "Principles", "Принципы", "PRINCIPIA"), ("tour", "II", "A look around", "Что внутри", "FORMA"),
        ("parts", "III", "Swap any part", "Замени любую часть", "PARTES"), ("build", "IV", "How it is built", "Как устроено", "STRUCTURA"),
        ("install", "V", "Install", "Установка", "INITIUM"), ("develop", "VI", "Develop", "Разработка", "FABRICA"), ("docs", "VII", "Documents and licence", "Документы и лицензия", "ORDO")]:
    head(f"{key}.svg", num, en, latin); head(f"{key}.ru.svg", num, ru, latin)
D1, D2 = ["configd", "wmd", "shelld", "notifyd", "filed", "netd"], ["searchd", "clipd", "recordd", "sessiond", "authd"]
layers("layers.svg", [("What you see", "QML packages, one process per slot", ["panel", "launcher", "widgets", "notifications", "lock screen"]),
    ("Programs", "Slint windows and a command", ["Settings", "Task manager", "kvarts-ctl"]), ("Daemons", "Rust, Unix sockets", D1), ("", "", D2),
    ("Compositor", "with our plugins", ["KWin", "window frame", "cut corners", "curtain", "Wayland"])], "The layers of Kvarts")
layers("layers.ru.svg", [("Что видно", "Пакеты QML, процесс на слот", ["панель", "лаунчер", "виджеты", "уведомления", "экран блокировки"]),
    ("Программы", "Окна на Slint и команда", ["Настройки", "Диспетчер задач", "kvarts-ctl"]), ("Службы", "Rust, сокеты Unix", D1), ("", "", D2),
    ("Композитор", "с нашими плагинами", ["KWin", "рамка окна", "срез углов", "занавес", "Wayland"])], "Слои Kvarts")
foot("foot.svg", "KVARTS", "FINIS")
