//! "10 гривен в рубли": the amount and the two currencies, and the rate table. The table of all rates is
//! downloaded (open.er-api.com, no key) and kept; what was typed never leaves the computer.
use std::{collections::BTreeMap, path::PathBuf, sync::OnceLock};

const URL: &str = "https://open.er-api.com/v6/latest/USD";
/// the source publishes once a day
pub const FRESH: u64 = 6 * 3600;

#[derive(serde::Deserialize, Default)]
struct Names {
    #[serde(default)]
    words: Vec<String>,
    #[serde(default)]
    exact: Vec<String>,
}

fn table() -> &'static BTreeMap<String, Names> {
    static T: OnceLock<BTreeMap<String, Names>> = OnceLock::new();
    T.get_or_init(|| toml::from_str(include_str!("../currencies.toml")).expect("currencies.toml"))
}

fn currency(word: &str) -> Option<String> {
    let t = table();
    if let Some((code, _)) = t.iter().find(|(code, n)| code.eq_ignore_ascii_case(word) || n.exact.iter().any(|e| e == word)) {
        return Some(code.clone());
    }
    t.iter().find(|(_, n)| n.words.iter().any(|w| word.starts_with(w.as_str()))).map(|(c, _)| c.clone())
}

#[derive(Debug, PartialEq)]
pub struct Ask {
    pub amount: f64,
    pub from: String,
    pub to: String,
}

/// `home`: what an amount without a target is turned into
pub fn parse(text: &str, home: &str) -> Option<Ask> {
    let mut t = text.to_lowercase().replace("->", " в ").replace('=', " в ");
    // "белорусских рублей" is one currency
    for p in ["белорусских ", "белорусский ", "белорусские ", "бел. ", "бел "] {
        t = t.replace(&format!("{p}рубл"), "белрубл");
    }
    // glue apart "100$", "$100", "10usd"
    let mut spaced = String::new();
    let mut last = ' ';
    for c in t.chars() {
        let sign = "$€£¥₽₴₸₺₹₩₪".contains(c);
        if sign || (c.is_alphabetic() && last.is_ascii_digit()) || (c.is_ascii_digit() && (last.is_alphabetic() || "$€£¥₽₴₸₺₹₩₪".contains(last))) {
            spaced.push(' ');
        }
        spaced.push(c);
        if sign {
            spaced.push(' ');
        }
        last = c;
    }
    let mut words: Vec<&str> = spaced.split_whitespace().collect();
    if words.first() == Some(&"курс") {
        words.remove(0);
        words.insert(0, "1");
    }
    let found: Vec<(usize, String)> = words.iter().enumerate().filter_map(|(i, w)| currency(w).map(|c| (i, c))).collect();
    let (first, from) = found.first()?.clone();
    // everything that is not a currency or a joining word is the amount
    let rest: String = words
        .iter()
        .enumerate()
        .filter(|(i, w)| !found.iter().any(|(j, _)| j == i) && !["в", "во", "на", "к", "in", "to", "into"].contains(w))
        .map(|(_, w)| *w)
        .collect();
    let rest = rest.replace(',', ".");
    let amount = if rest.is_empty() {
        1.0
    } else {
        rest.parse().ok().or_else(|| crate::calc::eval(&rest))?
    };
    if found.len() > 2 || (rest.is_empty() && found.len() < 2 && first == 0 && words.len() == 1) {
        return None; // a single word ("euro") is a search, not a question
    }
    let to = found.get(1).map(|(_, c)| c.clone()).unwrap_or_else(|| if from == home { "USD".into() } else { home.into() });
    Some(Ask { amount, from, to })
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
pub struct Rates {
    pub fetched: u64,
    pub rates: BTreeMap<String, f64>,
}

impl Rates {
    pub fn convert(&self, a: &Ask) -> Option<f64> {
        let (from, to) = (self.rates.get(&a.from)?, self.rates.get(&a.to)?);
        let v = a.amount / from * to;
        (from.is_finite() && *from > 0.0 && v.is_finite()).then_some(v)
    }
}

fn cache_file() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| crate::home().join(".cache"));
    base.join("kvarts/rates.json")
}

pub fn cached() -> Option<Rates> {
    serde_json::from_str(&std::fs::read_to_string(cache_file()).ok()?).ok()
}

/// the session's proxy as kvarts-netd wrote it (this daemon may be older than the setting)
fn proxy_env() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(kvarts_ipc::runtime_dir().join("proxy.env")).unwrap_or_default();
    text.lines()
        .filter_map(|l| l.strip_prefix("export ")?.split_once('='))
        .map(|(k, v)| (k.to_string(), v.trim_matches('\'').replace("'\\''", "'")))
        .collect()
}

/// only finite, positive rates are kept
fn sane(mut rates: BTreeMap<String, f64>) -> BTreeMap<String, f64> {
    rates.retain(|_, v| v.is_finite() && *v > 0.0);
    rates
}

pub fn fetch() -> Result<Rates, String> {
    let out = std::process::Command::new("curl")
        .args(["-q", "-sS", "--fail", "--max-time", "10", "--proto", "=https", "--max-filesize", "1000000", URL])
        .envs(proxy_env())
        .output()
        .map_err(|e| format!("curl: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let rates: BTreeMap<String, f64> = serde_json::from_value(v["rates"].clone()).map_err(|e| e.to_string())?;
    let rates = sane(rates);
    if rates.is_empty() {
        return Err("no usable rates".into());
    }
    let r = Rates { fetched: crate::now(), rates };
    let _ = crate::write_private(&cache_file(), serde_json::to_string(&r).unwrap_or_default().as_bytes());
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(q: &str) -> Option<(f64, String, String)> {
        parse(q, "RUB").map(|a| (a.amount, a.from, a.to))
    }
    fn is(q: &str, n: f64, from: &str, to: &str) {
        assert_eq!(ask(q), Some((n, from.into(), to.into())), "{q}");
    }

    #[test]
    fn the_ways_people_ask() {
        is("10 гривен в рубли", 10.0, "UAH", "RUB");
        is("10 гривень в доллары", 10.0, "UAH", "USD");
        is("100$ в евро", 100.0, "USD", "EUR");
        is("$5", 5.0, "USD", "RUB");
        is("50 USD to eur", 50.0, "USD", "EUR");
        is("2,5 бакса", 2.5, "USD", "RUB");
        is("курс евро", 1.0, "EUR", "RUB");
        is("1000 рублей", 1000.0, "RUB", "USD");
        is("20 белорусских рублей в тенге", 20.0, "BYN", "KZT");
        is("10*3 eur", 30.0, "EUR", "RUB");
    }

    #[test]
    fn ordinary_searches_are_left_alone() {
        for q in ["euro", "firefox", "10 files", "2+2", "рубашка"] {
            assert_eq!(ask(q), None, "{q}");
        }
    }

    #[test]
    fn bad_rates_are_dropped() {
        let r = sane([("A".into(), 0.0), ("B".into(), f64::NAN), ("C".into(), -1.0), ("D".into(), 2.0)].into());
        assert_eq!(r.keys().collect::<Vec<_>>(), ["D"]);
    }

    #[test]
    fn cross_rate() {
        let r = Rates { fetched: 0, rates: [("USD".into(), 1.0), ("UAH".into(), 40.0), ("RUB".into(), 80.0)].into() };
        assert_eq!(r.convert(&parse("10 грн в руб", "RUB").unwrap()), Some(20.0));
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn p(q: &str) -> Option<Ask> {
        parse(q, "RUB")
    }

    #[test]
    fn currency_lookup_by_code_and_name() {
        assert_eq!(currency("usd").as_deref(), Some("USD"));
        assert_eq!(currency("EUR").as_deref(), Some("EUR"));
        assert_eq!(currency("евро").as_deref(), Some("EUR"));
        assert_eq!(currency("zzzzzz"), None);
        assert_eq!(currency("42"), None);
    }

    #[test]
    fn arrows_and_equals_separate_the_target() {
        let a = p("100 usd -> eur").unwrap();
        assert_eq!((a.amount, a.from.as_str(), a.to.as_str()), (100.0, "USD", "EUR"));
        let a = p("100 usd = eur").unwrap();
        assert_eq!((a.from.as_str(), a.to.as_str()), ("USD", "EUR"));
    }

    #[test]
    fn symbols_before_and_after() {
        assert_eq!(p("€20").map(|a| (a.amount, a.from)), Some((20.0, "EUR".into())));
        assert_eq!(p("20€ to usd").map(|a| (a.amount, a.from, a.to)), Some((20.0, "EUR".into(), "USD".into())));
    }

    #[test]
    fn glued_amount_and_code() {
        let a = p("10usd to eur").unwrap();
        assert_eq!((a.amount, a.from.as_str(), a.to.as_str()), (10.0, "USD", "EUR"));
    }

    #[test]
    fn home_currency_goes_to_dollars_and_others_to_home() {
        assert_eq!(p("5 usd").unwrap().to, "RUB");
        assert_eq!(p("5 rub").unwrap().to, "USD");
        assert_eq!(parse("5 usd", "EUR").unwrap().to, "EUR");
    }

    #[test]
    fn decimal_comma_amount() {
        assert_eq!(p("1,5 usd to eur").unwrap().amount, 1.5);
    }

    #[test]
    fn three_currencies_is_not_a_question() {
        assert_eq!(p("usd eur rub"), None);
    }

    #[test]
    fn no_currency_no_ask() {
        assert_eq!(p(""), None);
        assert_eq!(p("100"), None);
        assert_eq!(p("hello world"), None);
    }

    #[test]
    fn convert_uses_cross_rates_and_refuses_unknowns() {
        let r = Rates { fetched: 1, rates: [("USD".into(), 1.0), ("EUR".into(), 0.5)].into() };
        let a = |amount, from: &str, to: &str| Ask { amount, from: from.into(), to: to.into() };
        assert_eq!(r.convert(&a(10.0, "USD", "EUR")), Some(5.0));
        assert_eq!(r.convert(&a(10.0, "EUR", "USD")), Some(20.0));
        assert_eq!(r.convert(&a(10.0, "EUR", "XXX")), None);
        assert_eq!(r.convert(&a(10.0, "XXX", "EUR")), None);
    }

    #[test]
    fn convert_with_zero_source_rate_is_none() {
        let r = Rates { fetched: 1, rates: [("A".into(), 0.0), ("B".into(), 1.0)].into() };
        assert_eq!(r.convert(&Ask { amount: 1.0, from: "A".into(), to: "B".into() }), None);
    }

    #[test]
    fn rates_roundtrip_through_json() {
        let r = Rates { fetched: 42, rates: [("USD".into(), 1.0)].into() };
        let back: Rates = serde_json::from_str(&serde_json::to_string(&r).unwrap()).unwrap();
        assert_eq!(back.fetched, 42);
        assert_eq!(back.rates, r.rates);
    }

    #[test]
    fn sane_keeps_infinite_out() {
        let r = sane([("I".into(), f64::INFINITY), ("OK".into(), 0.5)].into());
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn currency_table_parses_and_has_main_codes() {
        let t = table();
        for c in ["USD", "EUR", "RUB", "UAH", "BYN", "KZT"] {
            assert!(t.contains_key(c), "{c}");
        }
    }
}
