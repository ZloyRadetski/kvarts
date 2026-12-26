---
title: "Session must not depend on Plasma; test on clean VM, not the host"
author: Kvarts
date: 2026-12-09
standing: true
id: l-9cbe7a2b
scope: repo
status: active
src: init-sessions
---

## Decided
- The first session launched through the Plasma start script, which hid six dependencies that only showed on a clean Arch VM. The user insisted on testing in the VM because things worked on the host and then failed for them.
- In the code: Kvarts session uses its own kvarts-session script, kvarts-session.target and kvarts-kwin.service, no startplasma-wayland. Verify changes in the VM (deploy to /home/kv/kvarts/shell/kvarts, binaries to ~/.local/bin), not only the nested KWin on the host.

_From past Claude sessions here, Dec 9._
