# Baseline numbers

Taken 2026-12-27 on the development machine, in the hidden test session (1600x900, virtual output, one screen):

    KVARTS_LOOK_MEASURE=/tmp/numbers.txt tests/look/shoot.sh /tmp/out

The sources were the working tree of that night, the binaries a release build from the same night. Other builds and
tests were running at the same time, so the times are rough. One measurement run.

## Memory, shell idle, nothing open

RSS and PSS from `/proc/<pid>/smaps_rollup`, in MiB. PSS counts shared pages once, so it is the one to add up.
Animations are off and there is no sound server.

| process | RSS | PSS |
| --- | ---: | ---: |
| kvarts-clipd | 4.5 | 2.1 |
| kvarts-configd | 13.9 | 11.4 |
| kvarts-filed | 7.7 | 5.2 |
| kvarts-netd | 7.3 | 4.8 |
| kvarts-notifyd | 7.1 | 4.8 |
| kvarts-searchd | 5.8 | 3.4 |
| kvarts-sessiond | 6.9 | 4.3 |
| kvarts-shelld | 6.8 | 4.4 |
| kvarts-wmd | 14.4 | 11.9 |
| quickshell:launcher | 277.9 | 139.6 |
| quickshell:osd | 229.9 | 92.8 |
| quickshell:panel | 368.3 | 215.8 |
| quickshell:session-menu | 221.9 | 84.5 |
| quickshell:wallpaper | 389.0 | 242.2 |
| total | 1561.3 | 827.1 |

## Time to the first frame

From starting the command to the first screenshot that differs. A screenshot takes 7 to 10 ms, which is the
resolution. Five runs each; the first one is the cold one.

| what | first, ms | median of five, ms | all, ms |
| --- | ---: | ---: | --- |
| Kvarts Settings, page Dock | 609 | 252 | 609 176 252 199 361 |
| launcher opens | 204 | 98 | 204 74 134 66 98 |
| session menu opens | 159 | 64 | 159 76 64 56 61 |

## After the rices

2026-12-27, the same session and release binaries, other builds running beside it. Liquid Glass with the real glass effect.

| what | before | Kvarts | Liquid Glass |
| --- | ---: | ---: | ---: |
| shell idle, PSS, MiB | 827 | 814 | 798 |
| Kvarts Settings, median, ms | 252 | 233 | 203 |
| launcher opens, median, ms | 98 | 94 | 82 |
| session menu opens, median, ms | 64 | 66 | 73 |

## Not measured

- Frame times during an animation and missed frames: animations are off here, and a virtual output has no refresh
  to miss.
- Video memory and graphics load.
- KWin itself and its effects (blur, snow, glass): not part of the shell's processes, and not loaded here.
- A start after a reboot, with nothing in the disk cache.
- The clipboard, shelf, file manager and notification processes: they are not running while the shell is idle here.
