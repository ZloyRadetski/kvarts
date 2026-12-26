//! `apply` command templates.
use kvarts_config::apply::*;
use serde_json::{json, Value as Json};

fn none(_: &str) -> Option<Json> {
    None
}

#[test]
fn value_is_quoted_for_the_shell() {
    assert_eq!(render("echo {value}", &json!("hi"), &none), "echo 'hi'");
    assert_eq!(render("echo {value}", &json!("it's"), &none), "echo 'it'\\''s'");
    assert_eq!(render("echo {value}", &json!(""), &none), "echo ''");
    assert_eq!(render("echo {value}", &json!("a b; rm -rf /"), &none), "echo 'a b; rm -rf /'");
    assert_eq!(render("echo {value}", &json!("$(x) `y`"), &none), "echo '$(x) `y`'");
}

#[test]
fn values_of_every_json_type() {
    let v = |j: Json| render("{value}", &j, &none);
    assert_eq!(v(json!(5)), "'5'");
    assert_eq!(v(json!(5.0)), "'5'", "a whole float has no point");
    assert_eq!(v(json!(-3)), "'-3'");
    assert_eq!(v(json!(0.25)), "'0.25'");
    assert_eq!(v(json!(true)), "'true'");
    assert_eq!(v(json!(false)), "'false'");
    assert_eq!(v(json!(null)), "''");
    assert_eq!(v(json!(["a", "b c", 3])), "'a b c 3'");
    assert_eq!(v(json!([])), "''");
    assert_eq!(v(json!({"k": 1})), "''", "objects have no text form");
}

#[test]
fn onoff() {
    assert_eq!(render("{onoff}", &json!(true), &none), "on");
    assert_eq!(render("{onoff}", &json!(false), &none), "off");
    assert_eq!(render("{onoff}", &json!("true"), &none), "off", "only a real boolean is on");
    assert_eq!(render("{onoff}", &json!(1), &none), "off");
    assert_eq!(render("{onoff}", &json!(null), &none), "off");
}

#[test]
fn other_settings_are_looked_up_and_quoted() {
    let look = |k: &str| match k {
        "a.b" => Some(json!("x y")),
        "n" => Some(json!(7)),
        "flag" => Some(json!(true)),
        _ => None,
    };
    assert_eq!(render("{a.b}", &json!(0), &look), "'x y'");
    assert_eq!(render("{n}-{flag}", &json!(0), &look), "'7'-'true'");
    assert_eq!(render("x {unknown} y", &json!(0), &look), "x '' y", "an unknown key is an empty argument");
}

#[test]
fn at_prefix_expands_lists_to_several_arguments() {
    let look = |k: &str| match k {
        "l" => Some(json!(["a b", "c", 3])),
        "s" => Some(json!("one")),
        "e" => Some(json!([])),
        _ => None,
    };
    assert_eq!(render("cmd {@l}", &json!(0), &look), "cmd 'a b' 'c' '3'");
    assert_eq!(render("cmd {@s}", &json!(0), &look), "cmd 'one'");
    assert_eq!(render("cmd {@e}|", &json!(0), &look), "cmd |", "an empty list is no arguments");
    assert_eq!(render("cmd {@missing}|", &json!(0), &look), "cmd |", "a missing key too, not ''");
}

#[test]
fn templates_without_placeholders_or_with_broken_braces() {
    assert_eq!(render("", &json!(1), &none), "");
    assert_eq!(render("plain text", &json!(1), &none), "plain text");
    assert_eq!(render("open { never closed", &json!(1), &none), "open { never closed");
    assert_eq!(render("close } only", &json!(1), &none), "close } only");
    assert_eq!(render("{}", &json!(1), &none), "''", "an empty name is a missing key");
    assert_eq!(render("{value}{value}", &json!("x"), &none), "'x''x'");
    assert_eq!(render("a {value} b {onoff} c", &json!(true), &none), "a 'true' b on c");
    assert_eq!(render("é{value}ü", &json!("ß"), &none), "é'ß'ü");
}

#[test]
fn a_value_that_looks_like_a_placeholder_is_not_expanded_again() {
    assert_eq!(render("{value}", &json!("{onoff}"), &none), "'{onoff}'");
}

#[test]
fn run_without_an_apply_command_does_nothing() {
    let f: kvarts_config::Field = toml::from_str("key = \"k\"\nkind = \"toggle\"").unwrap();
    assert_eq!(run(&f, &json!(true), &none), None);
}
