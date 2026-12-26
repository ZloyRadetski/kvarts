# Contributing

Three principles decide every question: **customization, security, speed**.

1. **Talk first** about anything larger than a fix: open an issue and say what it is for.
2. **No second copy.** If a part needs something that does not exist yet (a picker, a control), propose it as a shared one.
3. **Before drawing anything**, read [look](docs/facet/look.md) and [behaviour](docs/facet/behavior.md). Use the parts of
   `Kvarts.Controls` and `kit.slint`; no colours, radii or font sizes by hand.
4. **Settings are data**: a new option is a few lines in `settings/*.toml`, not new interface code.
5. **Check it**: `cargo test --workspace`, and `scripts/kvarts-dev` to see it in a window of its own.

Words shown to people are in English in the code and translated in `i18n/` ([how](docs/LOCALIZATION.md)).

**Screenshots:** `docs/media/demo.sh` takes them in a session with an invented user, so nothing of yours gets into the picture.

By sending a change you agree to publish it under [GPL-3.0-or-later](LICENSE) and to follow the [code of conduct](CODE_OF_CONDUCT.md).
