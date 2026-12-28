#!/usr/bin/env python3
"""pointer.py move X Y | click X Y [right] | hold X Y [seconds] | drag X Y X2 Y2 [seconds]: a fake pointer for the nested test KWin, never for any other.
Speaks the Wayland wire protocol itself: org_kde_kwin_fake_input, which that KWin allows with
KWIN_WAYLAND_NO_PERMISSION_CHECKS=1."""
import os, socket, struct, sys, time

name = os.environ.get("WAYLAND_DISPLAY", "")
if not name.startswith("look") or os.environ.get("KVARTS_SANDBOXED") != "1":
    sys.exit("pointer.py: only inside the hidden test session")
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(os.path.join(os.environ["XDG_RUNTIME_DIR"], name))

def send(obj, op, payload=b""):
    s.sendall(struct.pack("<II", obj, ((8 + len(payload)) << 16) | op) + payload)

def string(t):
    b = t.encode() + b"\0"
    return struct.pack("<I", len(b)) + b + b"\0" * (-len(b) % 4)

buf = b""
def events(until):
    """events until wl_callback `until` is done"""
    global buf
    while True:
        while len(buf) >= 8:
            obj, so = struct.unpack_from("<II", buf)
            size = so >> 16
            if len(buf) < size:
                break
            body, buf = buf[8:size], buf[size:]
            if obj == 1 and so & 0xffff == 0:
                sys.exit(f"pointer.py: protocol error {body!r}")
            if obj == until:
                return
            yield obj, so & 0xffff, body
        chunk = s.recv(4096)
        if not chunk:
            sys.exit("pointer.py: the compositor hung up")
        buf += chunk

send(1, 1, struct.pack("<I", 2))          # get_registry -> 2
send(1, 0, struct.pack("<I", 3))          # sync -> 3
found = None
for obj, op, body in events(3):
    if obj == 2 and op == 0:
        num, n = struct.unpack_from("<II", body)
        iface = body[8:8 + n - 1].decode()
        if iface == "org_kde_kwin_fake_input":
            found = (num, struct.unpack_from("<I", body, len(body) - 4)[0])
if not found:
    sys.exit("pointer.py: no fake input in this compositor")
send(2, 0, struct.pack("<I", found[0]) + string("org_kde_kwin_fake_input") + struct.pack("<II", min(found[1], 4), 4))
send(4, 0, string("kvarts-look") + string("screenshots of the test session"))

def move(x, y):
    send(4, 9, struct.pack("<ii", int(x * 256), int(y * 256)))

cmd, x, y = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
move(x, y)
if cmd == "click":
    button = 0x111 if sys.argv[4:] == ["right"] else 0x110
    time.sleep(0.3)
    send(4, 2, struct.pack("<II", button, 1))
    time.sleep(0.05)
    send(4, 2, struct.pack("<II", button, 0))
if cmd == "hold":
    time.sleep(0.3)
    send(4, 2, struct.pack("<II", 0x110, 1))
    time.sleep(float(sys.argv[4]) if sys.argv[4:] else 1)
    send(4, 2, struct.pack("<II", 0x110, 0))
if cmd == "drag":                         # there within half a second, then held still for the given time
    x2, y2 = float(sys.argv[4]), float(sys.argv[5])
    time.sleep(0.3)
    send(4, 2, struct.pack("<II", 0x110, 1))
    for i in range(1, 31):
        time.sleep(0.016)
        move(x + (x2 - x) * i / 30, y + (y2 - y) * i / 30)
    time.sleep(float(sys.argv[6]) if sys.argv[6:] else 1)
    send(4, 2, struct.pack("<II", 0x110, 0))
send(1, 0, struct.pack("<I", 5))
list(events(5))
