# Lock screen packages

Packages in this folder fill the `lockscreen` slot (`slot = "lockscreen"` in `kvarts.toml`, entry `Main.qml`).

They are loaded by the pure-QtQuick host (`shell/lockscreen`, `org.kvarts.lockscreen`) inside `kscreenlocker_greet` — so they must use **pure `QtQuick`** (no `Quickshell`, no `org.kde.plasma.*`).

## Contract (`required property var lock`)

| Member | Meaning |
|---|---|
| `lock.now` | Current `Date`, updated every second |
| `lock.user` | Current user display name |
| `lock.userImage` | Path/URL to the user avatar, if any |
| `lock.waiting` | `true` while PAM is verifying the password |
| `lock.failed` | `true` after a rejected password |
| `lock.info` | What the system said (kept over a refusal: show it instead of your own "wrong password"), or that the check is not answering |
| `lock.prompt` | Non-secret PAM prompt, if any |
| `lock.canSuspend` | `true` when suspend-to-RAM is supported |
| `lock.theme` | Resolved theme tokens (`well`, `sheet`, `paper`, `line`, `ink`, `inkBright`, `button`, `dim`, `accent`, `red`, `redBright` (text of an error), `fontUi`, `fontMono`, `radius`, `border`, `cut` (true: corners are cut, false: rounded)) |
| `lock.cfg(key, fallback)` | Read `lockscreen.<key>` from user settings |
| `lock.tr(text)` | Translate a UI string |
| `lock.ms(duration)` | A duration scaled by Settings → Animations; 0 while they are off |
| `lock.unlocked` | `true` for the last moment after the right password. The window's last frame is what KWin dissolves into the desktop (`kwin/unlock`), so nothing has to fade out by itself |
| `lock.submit(password)` | Submit a password once to PAM (clear your field right away) |
| `lock.layout` | The keyboard layout that is on. A package cannot switch it: show it as words, not as a button |
| `lock.clear()` | Clear `failed` and `info` |
| `lock.suspend()` | Suspend to RAM |

## The shared scene

`packages/greeter/kvarts/Scene.qml` draws both the Kvarts login and lock screen; a package only hands it a `face`
(see its first lines). It is pure QtQuick, so another package may use it too: `import "../../greeter/kvarts"`.
The clock and everything else one reads is ordinary type. Dots belong only to the answer to a key: a wave that runs over
the screen from the password line and is gone (`wave.frag`, its first lines say how to compile it).
With `field = "glass"` the password line lies on a plate that bends the picture of this very window (`glass.frag`): nothing
that lies under the lock screen can be seen through it.
