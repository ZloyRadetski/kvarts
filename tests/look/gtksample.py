#!/usr/bin/env python3
"""A plain GTK 4 window with the common controls, to see the look Kvarts gives GTK programs."""
import gi
gi.require_version("Gtk", "4.0")
from gi.repository import Gtk, GLib

def build(app):
    win = Gtk.ApplicationWindow(application=app, title="GTK sample")
    win.set_default_size(520, 420)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=10, margin_top=16, margin_bottom=16,
                  margin_start=16, margin_end=16)
    entry = Gtk.Entry(text="Some text")
    check = Gtk.CheckButton(label="Checked", active=True)
    switch = Gtk.Switch(active=True, halign=Gtk.Align.START)
    scale = Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 100, 1)
    scale.set_value(40)
    bar = Gtk.ProgressBar(fraction=0.65)
    drop = Gtk.DropDown.new_from_strings(["First", "Second"])
    buttons = Gtk.Box(spacing=8, halign=Gtk.Align.END)
    cancel = Gtk.Button(label="Cancel")
    ok = Gtk.Button(label="OK")
    ok.add_css_class("suggested-action")
    buttons.append(cancel)
    buttons.append(ok)
    for w in (entry, check, switch, scale, bar, drop, buttons):
        box.append(w)
    win.set_child(box)
    win.present()
    ok.grab_focus()

GLib.set_prgname("kvarts-look-gtk")
app = Gtk.Application(application_id="org.kvarts.looksample")
app.connect("activate", build)
app.run()
