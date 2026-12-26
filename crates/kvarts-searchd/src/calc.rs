//! The calculator: + - * / ^, brackets, percents, a few functions. A decimal comma works too.

/// `None` when the text is not a sum (a plain number or a word is not)
pub fn eval(text: &str) -> Option<f64> {
    let t = text.to_lowercase().replace(',', ".").replace('×', "*").replace('÷', "/").replace('−', "-");
    let t = t.trim().trim_end_matches('=').trim();
    // "15% of 200", "15% от 200"
    let t = t.replace("% of ", "%*").replace("% от ", "%*");
    let mut p = Parser { s: t.chars().filter(|c| !c.is_whitespace()).collect(), i: 0, ops: 0 };
    let v = p.sum()?.0;
    (p.i == p.s.len() && p.ops > 0 && v.is_finite()).then_some(v)
}

pub fn number(v: f64) -> String {
    if v != 0.0 && (v.abs() >= 1e15 || v.abs() < 1e-9) {
        return format!("{v:e}");
    }
    let s = format!("{v:.10}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

struct Parser {
    s: Vec<char>,
    i: usize,
    ops: usize,
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }
    fn eat(&mut self, c: char) -> bool {
        let yes = self.peek() == Some(c);
        self.i += usize::from(yes);
        yes
    }
    /// the value, and whether it was written as a percent
    fn sum(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut pct) = self.product()?;
        loop {
            let sign = if self.eat('+') { 1.0 } else if self.eat('-') { -1.0 } else { break };
            self.ops += 1;
            let (r, rp) = self.product()?;
            // "200 + 10%" is ten percent more
            v += sign * if rp { v * r } else { r };
            pct = false;
        }
        Some((v, pct))
    }
    fn product(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut pct) = self.power()?;
        loop {
            let div = if self.eat('*') { false } else if self.eat('/') { true } else { break };
            self.ops += 1;
            let r = self.power()?.0;
            v = if div { v / r } else { v * r };
            pct = false;
        }
        Some((v, pct))
    }
    fn power(&mut self) -> Option<(f64, bool)> {
        let (v, pct) = self.unary()?;
        if self.eat('^') {
            self.ops += 1;
            return Some((v.powf(self.power()?.0), false));
        }
        Some((v, pct))
    }
    fn unary(&mut self) -> Option<(f64, bool)> {
        if self.eat('-') {
            let (v, p) = self.unary()?;
            return Some((-v, p));
        }
        let v = self.atom()?;
        if self.eat('%') {
            self.ops += 1;
            return Some((v / 100.0, true));
        }
        Some((v, false))
    }
    fn atom(&mut self) -> Option<f64> {
        if self.eat('(') {
            let v = self.sum()?.0;
            self.eat(')');
            return Some(v);
        }
        if self.peek()?.is_alphabetic() {
            let mut name = String::new();
            while let Some(c) = self.peek().filter(|c| c.is_alphabetic()) {
                name.push(c);
                self.i += 1;
            }
            if name == "pi" || name == "π" {
                return Some(std::f64::consts::PI);
            }
            let f: fn(f64) -> f64 = match name.as_str() {
                "sqrt" | "корень" => f64::sqrt,
                "sin" => f64::sin,
                "cos" => f64::cos,
                "tan" => f64::tan,
                "ln" => f64::ln,
                "lg" | "log" => f64::log10,
                _ => return None,
            };
            self.ops += 1;
            return Some(f(self.unary()?.0));
        }
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
            self.i += 1;
        }
        self.s[start..self.i].iter().collect::<String>().parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        for (q, a) in [("2+2*2", "6"), ("(2+2)*2", "8"), ("0,1 + 0,2", "0.3"), ("2^10", "1024"), ("15% от 200", "30"), ("200+10%", "220"), ("sqrt(81)", "9"), ("-3*3=", "-9")] {
            assert_eq!(eval(q).map(number).as_deref(), Some(a), "{q}");
        }
    }

    #[test]
    fn not_sums() {
        for q in ["", "42", "firefox", "2+", "1/0", "qt6-settings", "10 usd"] {
            assert_eq!(eval(q), None, "{q}");
        }
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;

    fn n(q: &str) -> Option<String> {
        eval(q).map(number)
    }

    #[test]
    fn precedence_and_associativity() {
        assert_eq!(n("2+3*4").as_deref(), Some("14"));
        assert_eq!(n("10-3-2").as_deref(), Some("5"));
        assert_eq!(n("100/10/5").as_deref(), Some("2"));
        assert_eq!(n("2^3^2").as_deref(), Some("512"), "power is right associative");
        assert_eq!(n("-2^2").as_deref(), Some("4"));
    }

    #[test]
    fn unicode_operators_and_spaces() {
        assert_eq!(n("6 × 7").as_deref(), Some("42"));
        assert_eq!(n("84 ÷ 2").as_deref(), Some("42"));
        assert_eq!(n("5 − 8").as_deref(), Some("-3"));
        assert_eq!(n("  1 + 1 =  ").as_deref(), Some("2"));
    }

    #[test]
    fn percent_forms() {
        assert_eq!(n("15% of 200").as_deref(), Some("30"));
        assert_eq!(n("200-10%").as_deref(), Some("180"));
        assert_eq!(n("50%*2").as_deref(), Some("1"));
    }

    #[test]
    fn functions_and_constants() {
        assert_eq!(n("sqrt(16)+1").as_deref(), Some("5"));
        assert_eq!(n("корень(9)*2").as_deref(), Some("6"));
        assert_eq!(n("lg(1000)+0").as_deref(), Some("3"));
        assert_eq!(n("ln(1)+0").as_deref(), Some("0"));
        assert_eq!(n("pi*2").map(|s| s.starts_with("6.28318")), Some(true));
        assert_eq!(n("2*π").map(|s| s.starts_with("6.28318")), Some(true));
    }

    #[test]
    fn nonsense_is_not_a_sum() {
        for q in ["1+*2", "abc+1", "()", "2 3", "1..2+1", "foo(2)+1", "1/0", "sqrt(-1)+0", "ln(0)+0"] {
            assert_eq!(eval(q), None, "{q}");
        }
    }

    #[test]
    fn plain_number_or_single_function_rules() {
        assert_eq!(eval("3.14"), None);
        assert_eq!(eval("-5"), None);
        assert_eq!(eval("(5)"), None);
    }

    #[test]
    fn number_formatting() {
        assert_eq!(number(0.0), "0");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(1.5), "1.5");
        assert_eq!(number(100.0), "100");
        assert_eq!(number(1.0 / 3.0), "0.3333333333");
        assert_eq!(number(1e20), "1e20");
        assert_eq!(number(1e-12), "1e-12");
        assert_eq!(number(-2.50), "-2.5");
    }

    #[test]
    fn decimal_comma() {
        assert_eq!(n("1,5*2").as_deref(), Some("3"));
    }
}
