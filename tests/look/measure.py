#!/usr/bin/env python3
"""measure.py COMMAND…: milliseconds from starting COMMAND to the first screenshot that differs above the taskbar.
Prints "<ms> <ms of one screenshot>". Only inside the test session. A command that keeps running is terminated."""
import subprocess, sys, time
sys.dont_write_bytecode = True
from shot import capture

def top():
    return capture().crop((0, 0, 1600, 830)).tobytes()

before = top()
grab = time.monotonic(); top(); grab = time.monotonic() - grab
start = time.monotonic()
child = subprocess.Popen(sys.argv[1:], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
while top() == before:
    if time.monotonic() - start > 15:
        print("timeout", round(grab * 1000))
        break
else:
    print(round((time.monotonic() - start) * 1000), round(grab * 1000))
time.sleep(0.5)
if child.poll() is None:
    child.terminate()
    child.wait()
