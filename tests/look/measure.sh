# sourced by scenes.sh when KVARTS_LOOK_MEASURE is set: memory of the shell's processes, then times to the first frame
{
  echo "memory, KiB (name RSS PSS), shell idle, nothing open:"
  for p in /proc/[0-9]*; do
    exe=$(basename "$(readlink "$p/exe" 2>/dev/null)")
    case $exe in
      quickshell) exe="quickshell:$(tr '\0' '\n' < "$p/environ" 2>/dev/null | sed -n 's/^KVARTS_SLOT=//p')" ;;
      kvarts-*) ;;
      *) continue ;;
    esac
    awk -v n="$exe" '/^Rss:/ { r = $2 } /^Pss:/ { s = $2 } END { printf "%s %d %d\n", n, r, s }' "$p/smaps_rollup"
  done | sort | awk '{ print; r += $2; s += $3 } END { printf "total %d %d\n", r, s }'
  echo "to first frame, ms (run; time of one screenshot, which is the resolution):"
  for i in 1 2 3 4 5; do
    echo "settings $("$LOOK_HERE/measure.py" kvarts-settings dock)"; sleep 1
  done
  for name in launcher session_menu; do
    for i in 1 2 3 4 5; do
      echo "$name $("$LOOK_HERE/measure.py" kvarts-ctl popup $name open)"
      kvarts-ctl popup $name close; sleep 1
    done
  done
} > "$LOOK_MEASURE"
