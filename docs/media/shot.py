#!/usr/bin/env python3
"""shot NAME: the whole screen of the session as /tmp/out/NAME.png, through KWin."""
import os, sys, gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib
from PIL import Image
r, w = os.pipe()
bus = Gio.bus_get_sync(Gio.BusType.SESSION)
fds = Gio.UnixFDList.new(); i = fds.append(w); os.close(w)
import threading
buf = []
t = threading.Thread(target=lambda: buf.append(os.fdopen(r, "rb").read())); t.start()
args = GLib.Variant("(a{sv}h)", ({"native-resolution": GLib.Variant("b", True)}, i))
res, _ = bus.call_with_unix_fd_list_sync("org.kde.KWin", "/org/kde/KWin/ScreenShot2", "org.kde.KWin.ScreenShot2", "CaptureWorkspace",
                                         args, None, 0, 10000, fds, None)
del fds
m = res.unpack()[0]; t.join(10)
raw = "RGBA" if m["format"] in (16, 17, 18) else "BGRA"      # QImage::Format
im = Image.frombytes("RGBA", (m["width"], m["height"]), buf[0], "raw", raw, m["stride"], 1)
im.convert("RGB").save(f"/tmp/out/{sys.argv[1]}.png")
