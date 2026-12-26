# Translating Kvarts

Kvarts is written in English, and every language — Russian included — is a translation catalog next
to the code. No language is built into the programs: adding one is adding a file.

## For translators

Catalogs are standard gettext `.po` files: `ru.po`, `de.po`, … Kvarts' own are in [`i18n/`](../i18n), and
every package has its own in `<package>/i18n/` (`packages/launchers/kvarts/i18n/ru.po`). Open one in
Poedit, Lokalize, GTranslator or any text editor.

```sh
kvarts-i18n new de          # start i18n/de.po with every string of Kvarts
kvarts-i18n stats -v        # what is translated, what is missing
kvarts-i18n update          # after the code changed: new strings in, gone ones kept as obsolete (#~)
```

Run these in the Kvarts source folder (or pass it: `kvarts-i18n stats ~/kvarts`): each command covers
Kvarts and all the packages inside it, so one `update` after a change is enough. A package that gets its
first strings receives a catalog for every language Kvarts has. With cargo:
`cargo run -p kvarts-i18n -- update`.

Things to know:

* `{name}`, `{n}` … are placeholders: keep them, move them where your language needs them.
* A `msgctxt` tells two meanings of the same English apart (`Connect` as a heading and as a
  button): translate each for its own place.
* Plurals have as many forms as your language (`msgstr[0]`, `msgstr[1]`, …, in gettext's usual
  order; the `Plural-Forms` header says which is which).
* An entry marked `#, fuzzy` is not used until you remove the mark.
* `#:` lines say where a string appears.

A changed language or catalog applies at once: the shell and an open Settings window reload it within
a few seconds. A change of language also restarts the panel and the launcher, because the names of
applications (and the language of programs started from there) are fixed when a process starts. Programs
already running keep their language.

### Fixing one string for yourself

Put just that entry in `~/.local/share/kvarts/i18n/<lang>.po`; it wins over Kvarts' own catalog:

```po
msgid "App Launcher"
msgstr "Меню приложений"
```

## Which language is shown

Settings → Language & region → System language (`locale.lang`); left empty, the session's
`LANGUAGE` / `LC_ALL` / `LC_MESSAGES` / `LANG`. `pt_BR` uses `pt_BR.po`, then `pt.po`, then English.

## For package and code authors

Write English, mark it, and ship the translations with your package in `<package>/i18n/<lang>.po`. A
package is any folder with a `kvarts.toml`; its strings stay in its own catalogs, so it can be copied,
installed and translated on its own. Dates shown to people should use the shown language:
`date.toLocaleDateString(Qt.locale(I18n.lang), "ddd, d MMM")`.

| where | how |
|---|---|
| QML (`import Kvarts 1.0`) | `I18n.tr("Search apps")`, `I18n.tr("Install {name}?", { name: n })`, `I18n.trc("button", "Connect")`, `I18n.trn("{n} window", "{n} windows", count)` |
| manifests (`kvarts.toml`, settings, themes) | plain text: `title = "Window frame"`; with a context: `title = { text = "Connect", context = "section" }` |
| Rust (`kvarts_config::i18n`) | `tr("…")`, `trc("ctx", "…")`, `trn("one", "other", n)` + `fill(…, &[("n", &n)])`; `tr_noop("…")` marks text translated later |

`I18n.lang` is the language shown. Bindings that use `I18n` follow a language change by themselves.

```sh
kvarts-i18n new ru ~/.local/share/kvarts/panels/my-panel     # → my-panel/i18n/ru.po
kvarts-i18n update ~/.local/share/kvarts/panels/my-panel
```

Kvarts' own catalogs come first, then packages' (a package cannot change how Kvarts' own strings
read; use a context for your own meaning of a common word). The old inline form
`{ en = "…", ru = "…" }` is still read, so older packages keep working, but it is no longer used.

## How it works

`kvarts-configd` merges the catalogs of the current language (the user's, Kvarts', packages') into
`$XDG_RUNTIME_DIR/kvarts/i18n.json`, with the language's plural table; `I18n` in QML watches that
file. Rust programs read the catalogs themselves (`crates/kvarts-config/src/i18n.rs`). A test
(`kvarts-i18n`, `russian_is_complete`) fails when Kvarts or a built-in package gets a string its
`ru.po` does not translate.
