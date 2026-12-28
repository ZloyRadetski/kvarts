# Run by kvarts-dev inside the hidden session (KVARTS_DEV_HOOK); not to be started by hand.
[ "${KVARTS_SANDBOXED:-}" = 1 ] && [[ "$WAYLAND_DISPLAY" == look* ]] || { echo "scenes.sh: only inside the test session" >&2; exit 1; }
OUTDIR=${LOOK_OUT:?}; WORK=${LOOK_W:?}
RES=$WORK/result.txt; : > "$RES"
ROOT=$WORK/root
pointer() { "$LOOK_HERE/pointer.py" "$@"; }
want() { [ -z "$LOOK_ONLY" ] || [[ " $LOOK_ONLY " == *" $1 "* ]]; }
shot() {   # name [identical frames wanted]
  local st=0
  "$LOOK_HERE/shot.py" "$OUTDIR/$1.png" --stable "${2:-4}" || st=$?
  case $st in
    0) echo "shot $1" >> "$RES" ;;
    3) echo "UNSTABLE $1 (still moving after 15 s)" >> "$RES" ;;
    *) echo "MISSING $1 (no picture)" >> "$RES" ;;
  esac
}
# a scene is real only when it changed the screen above the taskbar against the picture taken just before it
before() { "$LOOK_HERE/shot.py" "$WORK/before.png" --stable 2 2>>"$WORK/shot.log"; }
shot_new() {   # name [identical frames wanted]
  shot "$@"
  [ -f "$OUTDIR/$1.png" ] || return 0
  if "$LOOK_HERE/shot.py" --same-top "$WORK/before.png" "$OUTDIR/$1.png"; then
    mv -f "${OUTDIR:?}/${1:?}.png" "${WORK:?}/nothing-${1:?}.png"; sed -i "/^shot $1$/d;/^UNSTABLE $1 /d" "$RES"
    echo "MISSING $1 (nothing appeared)" >> "$RES"
  fi
}
# the shell's processes are to stay up through all scenes; a dead one is reported and started again
alive() {   # after which scene
  for s in panel launcher wallpaper osd session-menu; do
    [ -n "$(slot_pid $s)" ] || { echo "CRASH slot $s (noticed at $1)" >> "$RES"; slot $s; sleep 4; }
  done
}
slot() { KVARTS_SLOT=$1 quickshell -p "$ROOT/shell/kvarts" >"$WORK/slot-$1.log" 2>&1 & }
stop() { kill "$@" 2>/dev/null; wait "$@" 2>/dev/null; sleep 0.5; }
slot_pid() {   # slot name -> pid of its quickshell
  for p in $(pgrep -x quickshell); do
    tr '\0' '\n' < /proc/$p/environ 2>/dev/null | grep -qx "KVARTS_SLOT=$1" && { echo $p; return; }
  done
}

# the services the dev script does not start
for d in searchd clipd filed netd sessiond; do "kvarts-$d" >"$WORK/$d.log" 2>&1 & done
# there and back: a rice that was tried on is to leave nothing behind
[ -z "${KVARTS_LOOK_THROUGH:-}" ] || { sleep 1; kvarts-ctl rice use "$KVARTS_LOOK_THROUGH"; sleep 3; kvarts-ctl rice use kvarts; sleep 3; } >"$WORK/through.log" 2>&1
# what a session applies at login (colours of Qt programs, icons, the window frame): configd runs nothing here
# (KVARTS_NO_APPLY) but logs each command, so run those by hand, in this throwaway home only
sleep 1
sed -n 's/^.*not applied (KVARTS_NO_APPLY): \(\(kvarts-look\|kvarts-wmdeco\|kvarts-kwinfx\) .*\)$/\1/p' "$WORK/session.log" > "$WORK/apply.sh"
[ -s "$WORK/apply.sh" ] || echo "MISSING apply (no login commands in the log)" >> "$RES"
sh "$WORK/apply.sh" >"$WORK/apply.log" 2>&1
[ -z "${KVARTS_LOOK_GLASS:-}" ] || busctl --user call org.kde.KWin /Effects org.kde.kwin.Effects loadEffect s kvartsglass >>"$WORK/apply.log" 2>&1
# the GTK command is logged only once its own keys are set: the same values, from the colours command
val() { sed -n "s/^kvarts-look colors .* $1='\([^']*\)'.*/\1/p" "$WORK/apply.sh" | tail -n 1; }
kvarts-look gtk Default "$(val bg)" true "$(val accent)" "$(val cut)" "$(val radius)" "$(val style)" >>"$WORK/apply.log" 2>&1
# the fonts are set only after a choice; set them always, so that a run with a choice and one without look the same
kvarts-look fonts '' 10 '' "$LOOK_FONT" "$LOOK_MONO" >>"$WORK/apply.log" 2>&1
busctl --user call org.kde.KWin /KWin org.kde.KWin reconfigure >>"$WORK/apply.log" 2>&1
sleep 2
pointer move 1599 450
if [ -n "$LOOK_MEASURE" ]; then . "$LOOK_HERE/measure.sh"; fi

"$LOOK_HERE/shot.py" "$WORK/desktop.png" --stable 4
want taskbar && { cp "$WORK/desktop.png" "$OUTDIR/taskbar.png"; echo "shot taskbar" >> "$RES"; }

# ---- the shell's popups
popup() {   # scene  popup-name
  want "$1" || return 0
  before; kvarts-ctl popup "$2" open; shot_new "$1"; kvarts-ctl popup "$2" close; sleep 1; alive "$1"
}
popup launcher launcher
popup session-menu session_menu
# the clipboard history is left out: its window is mapped but does not show in a screenshot of this session
want clipboard && echo "SKIPPED clipboard (its window does not show in screenshots of the test session)" >> "$RES"
if want shelf; then
  slot shelf; sh_pid=$!; sleep 2
  before; kvarts-ctl shelf add "$HOME/Documents/Sample/notes.txt" "$HOME/Documents/Sample/orbits.jpg"
  kvarts-ctl shelf open; shot_new shelf
  kvarts-ctl shelf close; stop $sh_pid
fi
alive popups
if want panel-menu; then   # the menu of the first pinned program
  before; pointer click 592 867 right; pointer move 592 600; shot_new panel-menu
  pointer click 1500 300; pointer move 1599 450; sleep 1
fi
if want panel-clock; then
  before; pointer click 955 867; pointer move 955 700; shot_new panel-clock
  pointer click 1500 300; pointer move 1599 450; sleep 1
fi
if want osd; then
  before; quickshell ipc --pid "$(slot_pid osd)" call looktest volume >"$WORK/osd.log" 2>&1; shot_new osd 2
  sleep 4
fi

# ---- windows
window() {   # scene command…
  local name=$1; shift
  want "$name" || return 0
  before; "$@" >"$WORK/$name.log" 2>&1 & local pid=$!
  sleep 2; shot_new "$name"; stop $pid
}
for p in buttons rows shapes menus fonts; do
  window showcase-$p env KVARTS_SHOWCASE_PAGE=$p quickshell -p "$ROOT/shell/showcase/shell.qml"
done
window settings-dock kvarts-settings dock
window settings-colors kvarts-settings colors
window taskmgr kvarts-taskmgr
if want files; then
  slot file-manager; fm=$!; sleep 2; before
  kvarts-ctl files "$HOME/Documents/Sample" >"$WORK/files.log" 2>&1; sleep 2; shot_new files; stop $fm
fi
window qt-sample env QT_QPA_PLATFORMTHEME=qt6ct QT_STYLE_OVERRIDE=KvartsUI "$WORK/qtsample" "Qt sample"
window window-frame env QT_STYLE_OVERRIDE=Fusion "$WORK/qtsample" "A plain window with its frame"
window gtk-sample env GDK_BACKEND=wayland "$LOOK_HERE/gtksample.py"
# the card at the edge of the screen: shown by a script of KWin, as if a window were dragged there
if want snap-card; then
  kvarts-snap kvarts >>"$WORK/apply.log" 2>&1
  echo 'workspace.showOutline(0, 0, 800, 850)' > "$WORK/snap.js"; before
  id=$(busctl --user call org.kde.KWin /Scripting org.kde.kwin.Scripting loadScript s "$WORK/snap.js" | cut -d' ' -f2)
  busctl --user call org.kde.KWin "/Scripting/Script$id" org.kde.kwin.Script run >/dev/null; sleep 1.5
  shot_new snap-card
  echo 'workspace.hideOutline()' > "$WORK/snap-off.js"
  id=$(busctl --user call org.kde.KWin /Scripting org.kde.kwin.Scripting loadScript s "$WORK/snap-off.js" | cut -d' ' -f2)
  busctl --user call org.kde.KWin "/Scripting/Script$id" org.kde.kwin.Script run >/dev/null; sleep 0.5
fi
# last: the popup stays on the screen for a while
if want notification; then
  alive windows; before
  notify-send -a "Look test" -t 0 "A notification" "Two lines of text, to see how a popup looks."
  shot_new notification; alive notification
fi
echo "scenes: $(grep -c ^shot "$RES") taken" >> "$RES"
