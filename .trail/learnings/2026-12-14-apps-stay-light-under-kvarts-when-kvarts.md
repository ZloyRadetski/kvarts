---
title: "Apps stay light under Kvarts when their own config has an empty colour scheme, and the proxy check must not use IP-checker sites"
author: Kvarts
date: 2026-12-14
branch: architecture
cost: { minutes: 3, tokens: 87891 }
id: l-81031695
scope: repo
status: active
src: agent
touches:
  - settings/72-proxy.toml
  - crates/kvarts-netd/src/model.rs
---

## Decided
- Kvarts removes empty colour-scheme entries from each app's own config when it applies colours: they hide the shared fallback, and the app paints toolbar and scrollbar light.
- The proxy check opens a plain connectivity address by default. The user's proxy blocks all IP-checker sites, so a working proxy was reported as broken.

## Watch out
- The widget style and the shared colour files looked correct while Konsole was still light; look at the app's own config first.
- GTK 3 apps still do not take Kvarts colours (no theme that reads them is installed).

In the code: scripts/kvarts-look (others), ~/.config/*rc [UiSettings] ColorScheme=, proxy.check_url default in settings/72-proxy.toml and crates/kvarts-netd/src/model.rs.
