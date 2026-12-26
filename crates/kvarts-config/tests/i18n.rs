//! Translations: PO files, plural rules, catalogs.
mod common;
use common::Tmp;
use kvarts_config::i18n::*;
use serde_json::json;

fn e(id: &str, strs: &[&str]) -> Entry {
    Entry { id: id.into(), strs: strs.iter().map(|s| s.to_string()).collect(), ..Default::default() }
}

// ---- keys, entries ----

#[test]
fn catalog_key_joins_context_with_eot() {
    assert_eq!(key(None, "Open"), "Open");
    assert_eq!(key(Some(""), "Open"), "Open", "an empty context is none");
    assert_eq!(key(Some("menu"), "Open"), "menu\u{4}Open");
    assert_ne!(key(Some("menu"), "Open"), key(Some("verb"), "Open"));
    let mut x = e("Open", &["Открыть"]);
    x.ctx = Some("menu".into());
    assert_eq!(x.key(), "menu\u{4}Open");
}

#[test]
fn translated_needs_every_form_filled_and_no_fuzzy() {
    assert!(e("a", &["A"]).translated());
    assert!(!e("a", &[]).translated());
    assert!(!e("a", &[""]).translated());
    assert!(!e("a", &["x", ""]).translated(), "one empty plural form");
    assert!(e("a", &["x", "y", "z"]).translated());
    let mut f = e("a", &["A"]);
    f.fuzzy = true;
    assert!(!f.translated());
}

// ---- parse ----

#[test]
fn parse_basic_entries_and_header() {
    let po = "msgid \"\"\nmsgstr \"\"\n\"Language: ru\\n\"\n\"Plural-Forms: nplurals=3;\\n\"\n\nmsgid \"Hello\"\nmsgstr \"Привет\"\n\nmsgid \"Bye\"\nmsgstr \"\"\n";
    let es = parse_po(po);
    assert_eq!(es.len(), 3);
    assert_eq!(es[0].id, "");
    assert!(es[0].strs[0].contains("Language: ru\n"), "continuation lines are joined");
    assert_eq!(es[1].strs, ["Привет"]);
    assert!(es[1].translated() && !es[2].translated());
    let h = header_of(&es);
    assert!(h.iter().any(|(k, v)| k == "Language" && v == "ru"));
    assert!(h.iter().any(|(k, v)| k == "Plural-Forms" && v.starts_with("nplurals=3")));
}

#[test]
fn parse_context_plural_notes_refs_fuzzy_obsolete() {
    let po = "#. Shown in the menu\n#: src/a.rs:10 src/b.rs:2\n#, fuzzy\nmsgctxt \"menu\"\nmsgid \"One window\"\nmsgid_plural \"{n} windows\"\nmsgstr[0] \"Одно\"\nmsgstr[1] \"Два\"\nmsgstr[2] \"Много\"\n\n#~ msgid \"Old\"\n#~ msgstr \"Старое\"\n";
    let es = parse_po(po);
    assert_eq!(es.len(), 2);
    let a = &es[0];
    assert_eq!(a.ctx.as_deref(), Some("menu"));
    assert_eq!(a.plural.as_deref(), Some("{n} windows"));
    assert_eq!(a.strs, ["Одно", "Два", "Много"]);
    assert_eq!(a.notes, ["Shown in the menu"]);
    assert_eq!(a.refs, ["src/a.rs:10", "src/b.rs:2"]);
    assert!(a.fuzzy && !a.obsolete);
    let b = &es[1];
    assert!(b.obsolete);
    assert_eq!((b.id.as_str(), b.strs[0].as_str()), ("Old", "Старое"));
}

#[test]
fn parse_escapes_and_multiline_values() {
    let po = "msgid \"a\\tb\\\"c\\\\d\"\nmsgstr \"line1\\n\"\n\"line2\"\n";
    let es = parse_po(po);
    assert_eq!(es[0].id, "a\tb\"c\\d");
    assert_eq!(es[0].strs[0], "line1\nline2");
}

#[test]
fn parse_garbage_does_not_panic() {
    for bad in ["", "\n\n\n", "msgstr \"x\"", "msgid", "msgid \"a", "msgstr[x] \"y\"", "# only a comment", "\"orphan\"", "msgid \"a\"\nmsgid \"b\"\n", "msgid \"\\"] {
        let _ = parse_po(bad);
    }
    assert!(parse_po("").is_empty());
    assert!(parse_po("# nothing\n\n").is_empty());
}

#[test]
fn write_then_parse_round_trips() {
    let mut plural = e("One window", &["Окно", "Окна", "Окон"]);
    plural.plural = Some("{n} windows".into());
    plural.notes = vec!["a note".into()];
    plural.refs = vec!["x.rs:1".into()];
    let mut ctx = e("Open", &["Открыть"]);
    ctx.ctx = Some("menu".into());
    let mut fuzzy = e("Maybe", &["Возможно"]);
    fuzzy.fuzzy = true;
    let mut gone = e("Gone", &["Ушло"]);
    gone.obsolete = true;
    let tricky = e("quote \" back \\ tab \t nl \n end", &["\"\\\t\n"]);
    let untranslated = e("Nothing", &[""]);
    let entries = vec![plural, ctx, fuzzy, gone, tricky, untranslated];
    let header = vec![("Language".to_string(), "ru".to_string()), ("Content-Type".to_string(), "text/plain; charset=UTF-8".to_string())];
    let text = write_po(&header, &entries);
    let back = parse_po(&text);
    assert_eq!(back[0].id, "", "header first");
    assert_eq!(header_of(&back), header);
    assert_eq!(&back[1..], &entries[..]);
    // and writing again gives the same file
    assert_eq!(write_po(&header_of(&back), &back[1..]), text);
}

// ---- languages ----

#[test]
fn candidates_by_language_tag() {
    assert_eq!(candidates("ru"), ["ru"]);
    assert_eq!(candidates("ru_RU.UTF-8"), ["ru_RU", "ru"]);
    assert_eq!(candidates("pt_BR"), ["pt_BR", "pt"]);
    assert_eq!(candidates("pt-BR"), ["pt_BR", "pt"]);
    assert_eq!(candidates("de@euro"), ["de"]);
    for en in ["", "C", "POSIX", "en", "en.UTF-8", "C.UTF-8"] {
        let c = candidates(en);
        assert!(c.is_empty() || en == "C.UTF-8", "{en:?} -> {c:?}");
    }
    assert!(candidates("en_US").iter().all(|l| l != "en"), "English is never a catalog");
}

#[test]
fn plural_form_counts() {
    for (l, n) in [("ja", 1), ("zh", 1), ("ko", 1), ("ru", 3), ("uk", 3), ("pl", 3), ("cs", 3), ("lt", 3), ("ro", 3), ("sl", 4), ("ar", 6), ("en", 2), ("de", 2), ("fr", 2), ("xx", 2), ("ru_RU", 3), ("zh_CN", 1)] {
        assert_eq!(plural_forms(l), n, "{l}");
    }
}

#[test]
fn plural_index_is_always_below_the_form_count() {
    let langs = ["en", "de", "fr", "pt", "pt_BR", "pt_PT", "ja", "zh", "ko", "ru", "uk", "be", "sr", "hr", "bs", "pl", "cs", "sk", "lt", "ro", "sl", "ar", "xx", "", "zh_TW", "ru_RU"];
    for l in langs {
        let max = plural_forms(l);
        for n in (0..1100u64).chain([10_000, 99_999, u64::MAX, u64::MAX - 1]) {
            let i = plural_index(l, n);
            assert!(i < max, "{l:?} n={n}: index {i} of {max}");
        }
    }
}

#[test]
fn plural_index_values() {
    let table: &[(&str, &[(u64, usize)])] = &[
        ("en", &[(0, 1), (1, 0), (2, 1), (21, 1)]),
        ("ja", &[(0, 0), (1, 0), (5, 0)]),
        ("fr", &[(0, 0), (1, 0), (2, 1)]),
        ("pt_BR", &[(0, 0), (1, 0), (2, 1)]),
        ("pt_PT", &[(0, 1), (1, 0), (2, 1)]),
        ("ru", &[(0, 2), (1, 0), (2, 1), (4, 1), (5, 2), (11, 2), (12, 2), (14, 2), (21, 0), (22, 1), (25, 2), (101, 0), (111, 2), (112, 2)]),
        ("uk", &[(1, 0), (3, 1), (11, 2), (31, 0)]),
        ("pl", &[(0, 2), (1, 0), (2, 1), (5, 2), (12, 2), (22, 1), (21, 2), (101, 2), (102, 1)]),
        ("cs", &[(0, 2), (1, 0), (2, 1), (4, 1), (5, 2), (22, 2)]),
        ("lt", &[(1, 0), (2, 1), (9, 1), (10, 2), (11, 2), (21, 0), (12, 2), (22, 1)]),
        ("ro", &[(1, 0), (0, 1), (2, 1), (19, 1), (20, 2), (101, 1), (100, 2)]),
        ("sl", &[(1, 0), (101, 0), (2, 1), (3, 2), (4, 2), (5, 3), (0, 3), (100, 3)]),
        ("ar", &[(0, 0), (1, 1), (2, 2), (3, 3), (10, 3), (11, 4), (99, 4), (100, 5), (101, 5), (102, 5), (103, 3)]),
    ];
    for (l, cases) in table {
        for (n, want) in *cases {
            assert_eq!(plural_index(l, *n), *want, "{l} n={n}");
        }
    }
}

#[test]
fn plural_rules_only_depend_on_n_below_200_or_n_mod_100() {
    // the shell relies on this: n >= 200 uses entry 100 + n % 100
    for l in ["en", "ru", "pl", "cs", "lt", "ro", "sl", "ar", "fr", "ja", "uk"] {
        for n in 200..1200u64 {
            assert_eq!(plural_index(l, n), plural_index(l, 100 + n % 100), "{l} n={n}");
        }
    }
}

// ---- fill ----

#[test]
fn fill_replaces_every_occurrence() {
    assert_eq!(fill("{n} windows", &[("n", &3)]), "3 windows");
    assert_eq!(fill("{a}{a}-{b}", &[("a", &"x"), ("b", &2.5)]), "xx-2.5");
    assert_eq!(fill("no placeholders", &[("n", &1)]), "no placeholders");
    assert_eq!(fill("{missing}", &[("n", &1)]), "{missing}");
    assert_eq!(fill("{n}", &[]), "{n}");
    assert_eq!(fill("{ n }", &[("n", &1)]), "{ n }");
    assert_eq!(fill("{{n}}", &[("n", &1)]), "{1}");
    assert_eq!(fill("", &[("n", &1)]), "");
}

// ---- catalogs ----

fn po(lang: &str, body: &str) -> String {
    format!("msgid \"\"\nmsgstr \"\"\n\"Language: {lang}\\n\"\n\n{body}")
}

#[test]
fn english_catalog_is_empty_and_returns_the_ids() {
    let c = Catalog::english();
    assert!(c.is_empty() && c.len() == 0);
    assert_eq!(c.tr("Hello"), "Hello");
    assert_eq!(c.trc("menu", "Open"), "Open");
    assert_eq!(c.trn("{n} file", "{n} files", 1), "{n} file");
    assert_eq!(c.trn("{n} file", "{n} files", 2), "{n} files");
    assert_eq!(c.trn("{n} file", "{n} files", 0), "{n} files");
}

#[test]
fn load_reads_translations_and_skips_unusable_entries() {
    let t = Tmp::new("i18n-load");
    t.write(
        "ru.po",
        &po(
            "ru",
            "msgid \"Hello\"\nmsgstr \"Привет\"\n\nmsgctxt \"menu\"\nmsgid \"Open\"\nmsgstr \"Открыть\"\n\nmsgid \"Todo\"\nmsgstr \"\"\n\n#, fuzzy\nmsgid \"Fuzzy\"\nmsgstr \"Размыто\"\n\n#~ msgid \"Old\"\n#~ msgstr \"Старое\"\n",
        ),
    );
    let c = Catalog::load("ru", &[t.path().to_path_buf()]);
    assert_eq!(c.len(), 2);
    assert_eq!(c.tr("Hello"), "Привет");
    assert_eq!(c.trc("menu", "Open"), "Открыть");
    assert_eq!(c.tr("Open"), "Open", "the context matters");
    for id in ["Todo", "Fuzzy", "Old", ""] {
        assert_eq!(c.tr(id), id, "{id:?} falls back to the id");
        assert!(c.get(None, id).is_none());
    }
    assert_eq!(c.lang, "ru");
}

#[test]
fn load_prefers_the_exact_language_then_the_base_and_the_first_dir() {
    let t = Tmp::new("i18n-prio");
    t.write("a/pt_BR.po", &po("pt_BR", "msgid \"Bus\"\nmsgstr \"Onibus\"\n"));
    t.write("b/pt_BR.po", &po("pt_BR", "msgid \"Bus\"\nmsgstr \"Other\"\n\nmsgid \"Train\"\nmsgstr \"Trem-b\"\n"));
    t.write("b/pt.po", &po("pt", "msgid \"Bus\"\nmsgstr \"Autocarro\"\n\nmsgid \"Car\"\nmsgstr \"Carro\"\n\nmsgid \"Train\"\nmsgstr \"Comboio\"\n"));
    let c = Catalog::load("pt_BR", &[t.join("a"), t.join("b")]);
    assert_eq!(c.tr("Bus"), "Onibus", "first dir, exact language");
    assert_eq!(c.tr("Train"), "Trem-b", "exact language before the base language");
    assert_eq!(c.tr("Car"), "Carro", "the base language fills the gaps");
    let dashed = Catalog::load("pt-BR.UTF-8", &[t.join("a"), t.join("b")]);
    assert_eq!(dashed.tr("Bus"), "Onibus");
}

#[test]
fn load_missing_or_english_gives_an_empty_catalog() {
    let t = Tmp::new("i18n-none");
    assert!(Catalog::load("xx", &[t.path().to_path_buf()]).is_empty());
    assert!(Catalog::load("en", &[t.path().to_path_buf()]).is_empty());
    assert!(Catalog::load("", &[]).is_empty());
    t.write("en.po", &po("en", "msgid \"A\"\nmsgstr \"B\"\n"));
    assert!(Catalog::load("en", &[t.path().to_path_buf()]).is_empty(), "English is never translated");
    t.write("bad.po", "\u{0}\u{0}garbage");
    assert!(Catalog::load("bad", &[t.path().to_path_buf()]).is_empty());
}

#[test]
fn trn_uses_the_plural_forms_of_the_language() {
    let t = Tmp::new("i18n-trn");
    t.write("ru.po", &po("ru", "msgid \"{n} file\"\nmsgid_plural \"{n} files\"\nmsgstr[0] \"{n} файл\"\nmsgstr[1] \"{n} файла\"\nmsgstr[2] \"{n} файлов\"\n"));
    let c = Catalog::load("ru", &[t.path().to_path_buf()]);
    for (n, want) in [(1, "{n} файл"), (2, "{n} файла"), (5, "{n} файлов"), (0, "{n} файлов"), (21, "{n} файл"), (11, "{n} файлов")] {
        assert_eq!(c.trn("{n} file", "{n} files", n), want, "n={n}");
    }
    assert_eq!(c.trn("{n} other", "{n} others", 1), "{n} other", "not translated: English");
    assert_eq!(c.trn("{n} other", "{n} others", 3), "{n} others");
}

#[test]
fn trn_clamps_when_a_catalog_has_fewer_forms_than_the_language() {
    let t = Tmp::new("i18n-clamp");
    t.write("ru.po", &po("ru", "msgid \"one\"\nmsgid_plural \"many\"\nmsgstr[0] \"раз\"\nmsgstr[1] \"много\"\n"));
    let c = Catalog::load("ru", &[t.path().to_path_buf()]);
    assert_eq!(c.trn("one", "many", 5), "много", "form 2 does not exist: the last one");
    assert_eq!(c.trn("one", "many", 1), "раз");
}

#[test]
fn stale_notices_new_changed_and_removed_files() {
    let t = Tmp::new("i18n-stale");
    let dirs = vec![t.path().to_path_buf()];
    let fresh = Catalog::load("ru", &dirs);
    assert!(!fresh.stale(&dirs));
    t.write("ru.po", &po("ru", "msgid \"A\"\nmsgstr \"Б\"\n"));
    assert!(fresh.stale(&dirs), "a catalog appeared");
    let c = Catalog::load("ru", &dirs);
    assert!(!c.stale(&dirs));
    let f = std::fs::File::options().write(true).open(t.join("ru.po")).unwrap();
    f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(3600)).unwrap();
    assert!(c.stale(&dirs), "the file changed");
    let c = Catalog::load("ru", &dirs);
    std::fs::remove_file(t.join("ru.po")).unwrap();
    assert!(c.stale(&dirs), "the file went away");
    assert!(!Catalog::english().stale(&dirs));
}

#[test]
fn to_json_has_the_plural_table_and_messages() {
    let t = Tmp::new("i18n-json");
    t.write("ru.po", &po("ru", "msgid \"Hello\"\nmsgstr \"Привет\"\n\nmsgid \"{n} file\"\nmsgid_plural \"{n} files\"\nmsgstr[0] \"a\"\nmsgstr[1] \"b\"\nmsgstr[2] \"c\"\n\nmsgctxt \"m\"\nmsgid \"Open\"\nmsgstr \"Открыть\"\n"));
    let j = Catalog::load("ru", &[t.path().to_path_buf()]).to_json();
    assert_eq!(j["lang"], "ru");
    let plural = j["plural"].as_array().unwrap();
    assert_eq!(plural.len(), 200);
    assert_eq!(plural[1], 0);
    assert_eq!(plural[2], 1);
    assert_eq!(plural[5], 2);
    assert_eq!(j["messages"]["Hello"], "Привет");
    assert_eq!(j["messages"]["{n} file"], json!(["a", "b", "c"]));
    assert_eq!(j["messages"]["m\u{4}Open"], "Открыть");
    let en = Catalog::english().to_json();
    assert_eq!(en["messages"], json!({}));
    assert_eq!(en["plural"][1], 0);
    assert_eq!(en["plural"][0], 1);
}

#[test]
fn ui_lang_prefers_the_setting() {
    assert_eq!(ui_lang(Some("ru_RU.UTF-8")), "ru_RU");
    assert_eq!(ui_lang(Some("  de@euro ")), "de");
    assert_eq!(ui_lang(Some("pt_BR")), "pt_BR");
}

#[test]
fn tr_noop_is_the_identity() {
    const S: &str = tr_noop("Something");
    assert_eq!(S, "Something");
}
