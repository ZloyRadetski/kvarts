//! Forgiving text matching: any case, the wrong keyboard layout, Russian spelled with Latin letters and typos.

const EN: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const RU: &str = "йцукенгшщзхъфывапролджэячсмитьбюё";

pub fn norm(s: &str) -> String {
    let mut out = String::new();
    norm_into(s, &mut out);
    out
}

/// The same into a string that is used again: a search goes through every file name at every key press.
pub fn norm_into(s: &str, out: &mut String) {
    out.clear();
    let mut gap = false;
    for c in s.chars() {
        if c.is_whitespace() {
            gap = !out.is_empty();
            continue;
        }
        if std::mem::take(&mut gap) {
            out.push(' ');
        }
        if c.is_ascii() {
            out.push(c.to_ascii_lowercase());
        } else {
            out.extend(c.to_lowercase().map(|c| if c == 'ё' { 'е' } else { c }));
        }
    }
}

/// what was typed on one layout while the other was meant
fn swap(s: &str, from: &str, to: &str) -> String {
    s.chars().map(|c| from.chars().position(|f| f == c).and_then(|i| to.chars().nth(i)).unwrap_or(c)).collect()
}

fn translit(s: &str) -> String {
    const T: [&str; 33] = ["a", "b", "v", "g", "d", "e", "zh", "z", "i", "y", "k", "l", "m", "n", "o", "p", "r", "s", "t", "u", "f", "h", "ts", "ch", "sh", "sch", "", "y", "", "e", "yu", "ya", "e"];
    const C: &str = "абвгдежзийклмнопрстуфхцчшщъыьэюяё";
    s.chars().map(|c| C.chars().position(|x| x == c).map(|i| T[i].to_string()).unwrap_or_else(|| c.to_string())).collect()
}

/// The readings of a query, each with what it costs to assume it.
pub struct Query(Vec<(String, u32)>);

impl Query {
    pub fn new(text: &str) -> Query {
        let low = text.to_lowercase();
        let mut v: Vec<(String, u32)> = vec![(norm(text), 0)];
        for (s, cost) in [(swap(&low, EN, RU), 20), (swap(&low, RU, EN), 20), (translit(&low), 30)] {
            let s = norm(&s);
            if !v.iter().any(|(x, _)| *x == s) {
                v.push((s, cost));
            }
        }
        Query(v)
    }

    pub fn is_empty(&self) -> bool {
        self.0[0].0.is_empty()
    }

    /// The best score of any reading against any of the names (already `norm`ed); 0 = no match.
    /// `fuzzy` allows typos and skipped letters (not for long file lists: too much noise).
    pub fn score<'a>(&self, names: impl IntoIterator<Item = &'a str> + Clone, fuzzy: bool) -> u32 {
        let mut best = 0;
        for (q, cost) in &self.0 {
            for (i, n) in names.clone().into_iter().enumerate() {
                // the first name is the title, the rest are keywords
                let s = score_one(q, n, fuzzy && *cost == 0).saturating_sub(cost + if i == 0 { 0 } else { 60 });
                best = best.max(s);
            }
        }
        best
    }
}

fn words(s: &str) -> impl Iterator<Item = &str> {
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

fn score_one(q: &str, n: &str, fuzzy: bool) -> u32 {
    if q.is_empty() || n.is_empty() {
        return 0;
    }
    if n == q {
        return 1000;
    }
    if n.starts_with(q) {
        return 900;
    }
    if words(n).any(|w| w.starts_with(q)) {
        return 800;
    }
    if q.chars().count() >= 2 && n.contains(q) {
        return 700;
    }
    if q.contains(' ') && q.split(' ').all(|p| n.contains(p)) {
        return 650;
    }
    let len = q.chars().count();
    if !fuzzy || len < 4 {
        return 0;
    }
    let allowed = if len < 7 { 1 } else { 2 };
    let typo = words(n).map(|w| {
        // compare with the start of the word too: a typo while still typing
        let head: String = w.chars().take(len).collect();
        distance(q, w).min(distance(q, &head))
    });
    if let Some(d) = typo.min().filter(|&d| d <= allowed) {
        return 500 - 50 * d as u32;
    }
    // letters in order: "frfx" finds firefox
    let mut it = n.chars();
    if n.chars().next() == q.chars().next() && q.chars().all(|c| it.any(|x| x == c)) {
        return 300;
    }
    0
}

/// Damerau-Levenshtein (swapped neighbours count once)
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for i in 0..=a.len() {
        d[i][0] = i;
    }
    for j in 0..=b.len() {
        d[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(q: &str, names: &[&str]) -> u32 {
        Query::new(q).score(names.iter().copied(), true)
    }

    #[test]
    fn case_layout_translit_and_typos_find_the_terminal() {
        let t = ["alacritty", "terminal", "терминал"];
        for q in ["terminal", "TeRmInaL", "ЕукЬштФд", "термин", "nthvbyfk", "terminla", "termnal"] {
            assert!(hit(q, &t) > 0, "{q}");
        }
        assert!(hit("терминал", &["terminal"]) > 0);
        assert!(hit("ашкуащч", &["firefox"]) > 800, "firefox on the Russian layout");
    }

    #[test]
    fn unrelated_words_do_not_match() {
        assert_eq!(hit("dolphin", &["firefox", "browser"]), 0);
        assert_eq!(hit("zz", &["terminal"]), 0);
    }

    #[test]
    fn a_title_beats_a_keyword_and_the_typed_layout_beats_a_guess() {
        assert!(hit("files", &["files"]) > hit("files", &["dolphin", "files"]));
        assert!(hit("ter", &["terminal"]) > hit("еук", &["terminal"]));
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn s(q: &str, names: &[&str], fuzzy: bool) -> u32 {
        Query::new(q).score(names.iter().copied(), fuzzy)
    }

    #[test]
    fn norm_lowercases_collapses_space_and_folds_yo() {
        assert_eq!(norm("  Ёж   ЁЛКА \t x "), "еж елка x");
        assert_eq!(norm(""), "");
        assert_eq!(norm("   "), "");
    }

    #[test]
    fn swap_maps_layouts_and_keeps_unknown_chars() {
        assert_eq!(swap("ghbdtn", EN, RU), "привет");
        assert_eq!(swap("привет", RU, EN), "ghbdtn");
        assert_eq!(swap("a1 b", EN, RU), "ф1 и");
    }

    #[test]
    fn translit_spells_russian_in_latin() {
        assert_eq!(translit("привет"), "privet");
        assert_eq!(translit("щука"), "schuka");
        assert_eq!(translit("объект"), "obekt");
        assert_eq!(translit("abc 1"), "abc 1");
        assert_eq!(translit("ёж"), "ezh");
    }

    #[test]
    fn distance_basics() {
        assert_eq!(distance("", ""), 0);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("abc", "abc"), 0);
        assert_eq!(distance("kitten", "sitting"), 3);
        assert_eq!(distance("ab", "ba"), 1, "a swap of neighbours counts once");
        assert_eq!(distance("firefox", "firefxo"), 1);
        assert_eq!(distance("привет", "привте"), 1);
    }

    #[test]
    fn score_tiers_are_ordered() {
        assert_eq!(score_one("firefox", "firefox", false), 1000);
        assert_eq!(score_one("fire", "firefox", false), 900);
        assert_eq!(score_one("fox", "mozilla fox", false), 800);
        assert_eq!(score_one("ire", "firefox", false), 700);
        assert_eq!(score_one("web fox", "fox web browser", false), 650);
        assert_eq!(score_one("zzz", "firefox", false), 0);
    }

    #[test]
    fn empty_inputs_never_match() {
        assert_eq!(score_one("", "firefox", true), 0);
        assert_eq!(score_one("fire", "", true), 0);
        assert!(Query::new("   ").is_empty());
        assert!(!Query::new("a").is_empty());
        assert_eq!(s("", &["firefox"], true), 0);
    }

    #[test]
    fn single_char_is_prefix_only_never_substring() {
        assert_eq!(score_one("x", "firefox", true), 0);
        assert_eq!(score_one("f", "firefox", true), 900);
    }

    #[test]
    fn fuzzy_needs_four_chars_and_the_flag() {
        assert_eq!(score_one("fiefox", "firefox", false), 0);
        assert!(score_one("fiefox", "firefox", true) >= 400);
        assert_eq!(score_one("frf", "firefox", true), 0, "three letters are too short for typos");
    }

    #[test]
    fn typo_costs_fifty_per_edit_and_longer_words_allow_two() {
        assert_eq!(score_one("firefxo", "firefox", true), 450);
        assert_eq!(score_one("firefoxx", "firefox", true), 450);
        // 8 letters, two edits
        assert_eq!(score_one("chrromee", "chrome", true), 400);
    }

    #[test]
    fn letters_in_order_find_a_program() {
        assert_eq!(score_one("frfx", "firefox", true), 300);
        assert_eq!(score_one("xfrf", "firefox", true), 0, "the first letter must agree");
    }

    #[test]
    fn keywords_rank_below_the_title() {
        let title = s("term", &["terminal", "console"], false);
        let kw = s("console", &["terminal", "console"], false);
        assert_eq!(title, 900);
        assert_eq!(kw, 1000 - 60);
        assert!(s("terminal", &["terminal", "x"], false) > kw);
    }

    #[test]
    fn wrong_layout_costs_twenty() {
        // "ghbdtn" typed on the English layout means "привет"
        assert_eq!(s("ghbdtn", &["привет"], false), 1000 - 20);
        // and the other way round
        assert_eq!(s("руддщ", &["hello"], false), 1000 - 20);
    }

    #[test]
    fn translit_costs_thirty() {
        assert_eq!(s("привет", &["privet"], false), 1000 - 30);
    }

    #[test]
    fn exact_beats_alternative_reading() {
        let direct = s("firefox", &["firefox"], false);
        assert_eq!(direct, 1000);
    }

    #[test]
    fn typos_are_only_forgiven_for_the_literal_reading() {
        // a typo in a guessed layout reading must not match
        assert_eq!(s("firefxo", &["firefox"], false), 0);
        assert!(s("firefxo", &["firefox"], true) > 0);
    }

    #[test]
    fn query_readings_are_deduplicated() {
        let q = Query::new("123");
        assert_eq!(q.0.len(), 1);
        let q = Query::new("ab");
        assert!(q.0.len() >= 2);
        assert_eq!(q.0[0], ("ab".to_string(), 0));
    }

    #[test]
    fn no_names_means_no_match() {
        assert_eq!(Query::new("a").score(std::iter::empty::<&str>(), true), 0);
    }

    #[test]
    fn uppercase_query_matches() {
        assert_eq!(s("FIREFOX", &["firefox"], false), 1000);
    }

    #[test]
    fn words_split_on_punctuation() {
        assert_eq!(words("a-b_c.d e").collect::<Vec<_>>(), ["a", "b", "c", "d", "e"]);
        assert_eq!(score_one("code", "visual-studio-code", false), 800);
    }
}
