# Password window packages (slot `polkit`)

The window shown when a program asks to do something as administrator. A package is a `Main.qml` with its
own window that draws what `Auth` (`import Kvarts 1.0`) says and answers with `Auth.submit(text)` or
`Auth.cancel()`; `kvarts/` is the example. The package sees the password that is typed, so install one only
from an author you trust. Registering as the session's polkit agent is the platform's, so a package needs no
permissions. `Fx { event: "polkit" }` plays the chosen animation.

Say who asks. `Auth.request` carries what `kvarts-authd` found out about the process polkit names, never what the
request says about itself: `program` (the application's name, the file name, or the whole path of a program that is not
installed system-wide; "" = not known), `program_path`, `program_icon`, `program_installed`, and `detail`, the
technical side of `Auth.info`. The name tells which program file asks, not that it can be trusted: a program of the
same user can start an installed one with its own code inside. Draw every string of a request as plain text.

The agent is Kvarts's own (`kvarts-authd`). Requests wait their turn (`Auth.waiting` says how many). The check
starts only when the window answers, so a fingerprint or security-key prompt appears after `submit`, which may be
empty. Show the keyboard layout (`Keyboard`), as `kvarts/` does: a password typed on the wrong one just fails.

While a request is open the platform switches to the English layout and takes Caps Lock off, and puts both back
afterwards (Settings → Password window); a package does nothing for it.

To try it: `pkexec true` in a terminal.
