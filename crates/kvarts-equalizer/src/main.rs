//! Kvarts Equalizer: one equalizer for all the sound of the system.
//!
//!   kvarts-equalizer                    the window
//!   kvarts-equalizer run                the sound filter (what kvarts-equalizer.service starts)
//!   kvarts-equalizer on|off|toggle      for buttons and keys
//!   kvarts-equalizer preset <id>        put a ready curve on
//!   kvarts-equalizer status             {"on":…,"preset":…,"presets":[{"id":…,"name":…}]}

mod autoeq;
mod dsp;
mod engine;
mod model;
mod ui;

use model::{Doc, PRESETS};

/// save a changed curve and let it be heard; an open window reads it from the file
fn change(f: impl FnOnce(&mut Doc)) -> anyhow::Result<()> {
    let mut doc = Doc::load();
    f(&mut doc);
    doc.save()?;
    // dropped at once: that waits until the setting has arrived
    engine::Feed::new(|_| {}).send(&doc, None);
    Ok(())
}

fn status() -> String {
    use kvarts_config::{i18n, store::Store};
    i18n::set_lang(&i18n::ui_lang(Store::load().get("locale.lang").as_ref().and_then(|v| v.as_str())));
    let doc = Doc::load();
    let presets: Vec<_> = PRESETS.iter().map(|p| serde_json::json!({ "id": p.0, "name": i18n::tr(p.1) })).collect();
    serde_json::json!({ "on": doc.on, "preset": PRESETS[doc.preset()].0, "presets": presets }).to_string()
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => ui::run(),
        ["run"] => engine::run(),
        ["on"] => change(|d| d.on = true),
        ["off"] => change(|d| d.on = false),
        ["toggle"] => change(|d| d.on = !d.on),
        ["preset", id] => {
            let i = PRESETS.iter().position(|p| p.0 == *id).ok_or_else(|| anyhow::anyhow!("no preset named {id}"))?;
            change(|d| d.pick(i))
        }
        ["status"] => {
            println!("{}", status());
            Ok(())
        }
        _ => anyhow::bail!("usage: kvarts-equalizer [run|on|off|toggle|status|preset <id>]"),
    }
}
