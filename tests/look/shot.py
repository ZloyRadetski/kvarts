#!/usr/bin/env python3
"""shot.py OUT.png [--stable N] [--timeout S]: a picture of the whole screen of the KWin on this session bus.
With --stable it waits until N pictures in a row are the same; exit status 3 if that never happens."""
import argparse, os, sys, threading, time
import gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib
from PIL import Image, ImageChops

bus = Gio.bus_get_sync(Gio.BusType.SESSION)

def capture():
    r, w = os.pipe()
    data = []
    def drain():
        with os.fdopen(r, "rb") as f:
            data.append(f.read())
    t = threading.Thread(target=drain)
    t.start()
    fds = Gio.UnixFDList.new()
    fds.append(w)
    try:
        res, _ = bus.call_with_unix_fd_list_sync(
            "org.kde.KWin", "/org/kde/KWin/ScreenShot2", "org.kde.KWin.ScreenShot2", "CaptureWorkspace",
            GLib.Variant("(a{sv}h)", ({"include-cursor": GLib.Variant("b", False)}, 0)),
            GLib.VariantType("(a{sv})"), Gio.DBusCallFlags.NONE, 10000, fds, None)
    finally:
        os.close(w)
        del fds
    t.join()
    m = res.unpack()[0]
    size, stride, fmt = (m["width"], m["height"]), m["stride"], m["format"]
    # QImage::Format: 4..6 are (A)RGB32, which lies in memory as B G R A; 16..18 are RGB(A)8888
    raw = "BGRX" if fmt in (4, 5, 6) else "RGBX" if fmt in (16, 17, 18) else None
    if raw is None:
        sys.exit(f"shot.py: unknown picture format {fmt}")
    return Image.frombytes("RGB", size, data[0], "raw", raw, stride, 1)

def masked(img, scene):
    """the picture without what masks.txt says cannot be frozen: stillness is judged without it"""
    img = img.copy()
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "masks.txt")) as f:
        for line in f:
            p = line.split("#")[0].split()
            if p and p[0] == scene:
                x, y, w, h = map(int, p[1:5])
                img.paste((0, 0, 0), (x, y, x + w, y + h))
    return img

if __name__ == "__main__":
    if sys.argv[1:2] == ["--same-top"]:   # are two pictures the same above the taskbar?
        a, b = (Image.open(f).crop((0, 0, 1600, 830)) for f in sys.argv[2:4])
        d = ImageChops.difference(a.convert("RGB"), b.convert("RGB"))
        sys.exit(0 if max(high for _, high in d.getextrema()) <= 1 else 1)
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--stable", type=int, default=0)
    ap.add_argument("--timeout", type=float, default=15)
    a = ap.parse_args()
    scene = os.path.splitext(os.path.basename(a.out))[0]
    img = prev = capture()
    same, end, status = 1, time.monotonic() + a.timeout, 0
    while same < a.stable:
        if time.monotonic() > end:
            status = 3
            print(f"shot.py: {a.out} still moves in {ImageChops.difference(masked(img, scene), masked(prev, scene)).getbbox()}", file=sys.stderr)
            break
        time.sleep(0.5)
        prev, new = img, capture()
        same = same + 1 if masked(new, scene).tobytes() == masked(img, scene).tobytes() else 1
        img = new
    img.save(a.out)
    sys.exit(status)
