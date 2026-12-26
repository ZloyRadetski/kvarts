# Security

## Report a problem

Please do not open a public issue. Use the **Security** tab of this repository → **Report a vulnerability**: only the
maintainers see the report. Say what you did, what happened, and which commit you run. Take personal data out of logs.

Only the current state of `main` gets fixes: there are no releases yet.

## What Kvarts protects, and what it does not

- The daemons talk over Unix sockets in a folder only you can open (`0700`, the sockets `0600`).
- The daemons refuse a slot some of the things its package did not declare. This is openness and consent, **not a sandbox**: QML code cannot
  be truly isolated, and a package that wants to will get around it. Install packages only from people you trust.
- `media`, `audio`, `power`, `exec` and `net.internet` are shown to you but not enforced.
- Passwords go to PAM and polkit through `kvarts-authd`, the lock screen and the greeter. Anything that lets someone past them, or lets
  another user read your sockets, clipboard history or recordings, is a serious problem: please report it.

More: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), the section on permissions (in Russian).
