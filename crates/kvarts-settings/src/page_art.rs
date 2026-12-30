//! What decorates a page besides its settings: a short Latin word and the credit of the picture. The words are not in
//! the manifests, so a page of a package simply has none.

/// The word of a sidebar group.
pub fn group_word(group: &str) -> &'static str {
    match group {
        "network" => "NEXVS",
        "hardware" => "MACHINA",
        "look" => "FORMA",
        "desktop" => "MENSA",
        "security" => "CVSTODIA",
        "apps" => "OPERA",
        "tools" => "ARMA",
        "system" => "ORDO",
        _ => "",
    }
}

/// The word beside the picture of a page; the group's when the page has no own.
pub fn page_word(page: &str, group: &str) -> &'static str {
    match page {
        "displays" => "SPECVLVM",
        "sound" => "SONVS",
        "keyboard" => "LITTERAE",
        "power" => "VIS",
        "colors" => "COLOR",
        "appearance" => "IMAGO",
        "windows" => "FENESTRA",
        "animations" => "MOTVS",
        "weather" => "CAELVM",
        "notifications" => "NVNTIVS",
        "privacy" => "SECRETVM",
        "datetime" => "TEMPVS",
        "locale" => "LINGVA",
        "about" => "NOSCE TE IPSVM",
        _ => group_word(group),
    }
}

/// Whom the picture shows, in English for `tr` (ui/heroes/README.md has the museum numbers).
pub fn hero_name(hero: &str) -> &'static str {
    use kvarts_config::i18n::tr_noop;
    match hero {
        "herodotos" => tr_noop("Herodotos"),
        "antoninus" => tr_noop("Antoninus Pius"),
        "orator" => tr_noop("Portrait of a man"),
        "matron" => tr_noop("Portrait of a woman"),
        "youth" => tr_noop("Portrait of a youth"),
        _ => "",
    }
}
