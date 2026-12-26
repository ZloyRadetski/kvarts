---
title: Taskbar froze because the window-list script kept unloading from the window manager
author: Kvarts
date: 2026-12-09
standing: true
id: l-1cd74b77
scope: repo
status: active
src: init-sessions
---

## Watch out
- KWin unloaded the script that feeds the window list, so new windows stopped appearing. An over-eager watchdog then reloaded it too often, and click commands went to a dead script and were lost.
- In the code: kvarts-wmd polls isScriptLoaded and reloads; reload only when truly gone, and loadScript needs a timeout with retry. After KWin restart wmd can hang on loadScript, so check it first when the dock shows no apps.

_From past Claude sessions here, Dec 9._
