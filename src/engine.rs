//! The calculator engine: lexer, parser and evaluator.
//!
//! Supports numbers (decimal, `0x`, `0b`, `0o`, exponents), `+ - * / ^`, postfix `!` and `%`,
//! `mod`, implicit multiplication (`2pi`, `3(4+1)`), built-in functions, variables
//! (`x = 3`), user functions (`f(x; y) = x^2 + y`) and `ans`.

use std::collections::BTreeMap;

const MAX_DEPTH: usize = 100;

const BUILTINS: &[&str] = &[
    "sqrt", "cbrt", "abs", "sgn", "exp", "ln", "lg", "lb", "log", "sin", "cos", "tan", "asin",
    "acos", "atan", "sinh", "cosh", "tanh", "floor", "ceil", "round", "trunc", "frac", "min",
    "max", "sum", "average", "mod", "gcd", "ncr", "radians", "degrees",
];

const RESERVED: &[&str] = &["pi", "π", "e", "ans", "mod"];

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Ident(String),
    Op(char),
    LParen,
    RParen,
    Sep,
    Assign,
}

#[derive(Debug, Clone)]
enum Expr {
    Num(f64),
    Var(String),
    Neg(Box<Expr>),
    Bin(char, Box<Expr>, Box<Expr>),
    Fact(Box<Expr>),
    Percent(Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone)]
pub struct UserFn {
    pub params: Vec<String>,
    /// The definition as typed, for display.
    pub source: String,
    body: Expr,
}

/// What evaluating a line did.
#[derive(Debug, Clone)]
pub enum Outcome {
    Value(f64),
    Assigned(String, f64),
    Defined(String),
}

enum Action {
    Value(f64),
    Assign(String, f64),
    Define(String, UserFn),
}

#[derive(Default)]
pub struct Engine {
    pub vars: BTreeMap<String, f64>,
    pub funcs: BTreeMap<String, UserFn>,
    pub ans: Option<f64>,
    pub degrees: bool,
}

impl Engine {
    /// Evaluates a line and applies its effect (sets `ans`, a variable or a function).
    pub fn eval(&mut self, src: &str) -> Result<Outcome, String> {
        match self.evaluate(src)? {
            Action::Value(v) => {
                self.ans = Some(v);
                Ok(Outcome::Value(v))
            }
            Action::Assign(name, v) => {
                self.funcs.remove(&name);
                self.vars.insert(name.clone(), v);
                self.ans = Some(v);
                Ok(Outcome::Assigned(name, v))
            }
            Action::Define(name, f) => {
                self.vars.remove(&name);
                self.funcs.insert(name.clone(), f);
                Ok(Outcome::Defined(name))
            }
        }
    }

    /// The value a line would give, without changing anything. Used for the live preview.
    pub fn preview(&self, src: &str) -> Result<Option<f64>, String> {
        Ok(match self.evaluate(src)? {
            Action::Value(v) | Action::Assign(_, v) => Some(v),
            Action::Define(..) => None,
        })
    }

    fn evaluate(&self, src: &str) -> Result<Action, String> {
        let mut toks = lex(src)?;
        if toks.is_empty() {
            return Err("Empty expression".into());
        }

        // `f(x; y) = body`
        if let Some((name, params, body_start)) = function_header(&toks) {
            check_assignable(&name)?;
            let body_toks = toks.split_off(body_start);
            let mut p = Parser { toks: body_toks, pos: 0, engine: self, params: &params, defining: Some(&name) };
            let body = p.parse_all()?;
            let f = UserFn { params, source: src.trim().to_string(), body };
            return Ok(Action::Define(name, f));
        }

        // `x = expr`
        if let (Some(Tok::Ident(name)), Some(Tok::Assign)) = (toks.first(), toks.get(1)) {
            let name = name.clone();
            check_assignable(&name)?;
            let mut p = Parser { toks: toks.split_off(2), pos: 0, engine: self, params: &[], defining: None };
            let expr = p.parse_all()?;
            let v = check(self.eval_expr(&expr, &[], 0)?)?;
            return Ok(Action::Assign(name, v));
        }

        // A line that starts with an operator continues from the last result.
        if matches!(toks[0], Tok::Op('*' | '/' | '^' | '+')) && self.ans.is_some() {
            toks.insert(0, Tok::Ident("ans".into()));
        }

        let mut p = Parser { toks, pos: 0, engine: self, params: &[], defining: None };
        let expr = p.parse_all()?;
        Ok(Action::Value(check(self.eval_expr(&expr, &[], 0)?)?))
    }

    fn constant(&self, name: &str) -> Option<f64> {
        match name {
            "pi" | "π" => Some(std::f64::consts::PI),
            "e" => Some(std::f64::consts::E),
            "ans" => self.ans,
            _ => None,
        }
    }

    fn eval_expr(&self, e: &Expr, locals: &[(String, f64)], depth: usize) -> Result<f64, String> {
        Ok(match e {
            Expr::Num(n) => *n,
            Expr::Var(name) => {
                if let Some((_, v)) = locals.iter().find(|(n, _)| n == name) {
                    *v
                } else if let Some(v) = self.vars.get(name) {
                    *v
                } else if let Some(v) = self.constant(name) {
                    v
                } else if name == "ans" {
                    return Err("No previous result".into());
                } else if self.funcs.contains_key(name) || BUILTINS.contains(&name.as_str()) {
                    return Err(format!("{name} is a function: use {name}(…)"));
                } else {
                    return Err(format!("Unknown variable: {name}"));
                }
            }
            Expr::Neg(a) => -self.eval_expr(a, locals, depth)?,
            Expr::Fact(a) => factorial(self.eval_expr(a, locals, depth)?)?,
            Expr::Percent(a) => self.eval_expr(a, locals, depth)? / 100.0,
            Expr::Bin(op, a, b) => {
                let a = self.eval_expr(a, locals, depth)?;
                let b = self.eval_expr(b, locals, depth)?;
                match op {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' if b == 0.0 => return Err("Division by zero".into()),
                    '/' => a / b,
                    '^' => a.powf(b),
                    'm' if b == 0.0 => return Err("Division by zero".into()),
                    'm' => a.rem_euclid(b),
                    _ => unreachable!(),
                }
            }
            Expr::Call(name, args) => {
                let mut vals = Vec::with_capacity(args.len());
                for a in args {
                    vals.push(self.eval_expr(a, locals, depth)?);
                }
                if let Some(f) = self.funcs.get(name) {
                    if vals.len() != f.params.len() {
                        return Err(format!(
                            "{name} takes {} argument(s), got {}",
                            f.params.len(),
                            vals.len()
                        ));
                    }
                    if depth >= MAX_DEPTH {
                        return Err("Recursion too deep".into());
                    }
                    let scope: Vec<_> = f.params.iter().cloned().zip(vals).collect();
                    self.eval_expr(&f.body, &scope, depth + 1)?
                } else {
                    self.builtin(name, &vals)?
                }
            }
        })
    }

    fn builtin(&self, name: &str, a: &[f64]) -> Result<f64, String> {
        let to_rad = |x: f64| if self.degrees { x.to_radians() } else { x };
        let from_rad = |x: f64| if self.degrees { x.to_degrees() } else { x };

        let arity = |n: usize| {
            if a.len() == n {
                Ok(())
            } else {
                Err(format!("{name} takes {n} argument(s), got {}", a.len()))
            }
        };
        let some = || {
            if a.is_empty() {
                Err(format!("{name} needs at least one argument"))
            } else {
                Ok(())
            }
        };
        let one = |f: &dyn Fn(f64) -> f64| arity(1).map(|_| f(a[0]));

        match name {
            "sqrt" => one(&f64::sqrt),
            "cbrt" => one(&f64::cbrt),
            "abs" => one(&f64::abs),
            "sgn" => one(&|x| if x == 0.0 { 0.0 } else { x.signum() }),
            "exp" => one(&f64::exp),
            "ln" => one(&f64::ln),
            "lg" => one(&f64::log10),
            "lb" => one(&f64::log2),
            "sin" => one(&|x| to_rad(x).sin()),
            "cos" => one(&|x| to_rad(x).cos()),
            "tan" => one(&|x| to_rad(x).tan()),
            "asin" => one(&|x| from_rad(x.asin())),
            "acos" => one(&|x| from_rad(x.acos())),
            "atan" => one(&|x| from_rad(x.atan())),
            "sinh" => one(&f64::sinh),
            "cosh" => one(&f64::cosh),
            "tanh" => one(&f64::tanh),
            "floor" => one(&f64::floor),
            "ceil" => one(&f64::ceil),
            "round" => one(&f64::round),
            "trunc" => one(&f64::trunc),
            "frac" => one(&f64::fract),
            "radians" => one(&f64::to_radians),
            "degrees" => one(&f64::to_degrees),
            // log(x) is base 10; log(base; x) is any base, as in SpeedCrunch.
            "log" => match a.len() {
                1 => Ok(a[0].log10()),
                2 => Ok(a[1].ln() / a[0].ln()),
                n => Err(format!("log takes 1 or 2 arguments, got {n}")),
            },
            "mod" => {
                arity(2)?;
                if a[1] == 0.0 {
                    return Err("Division by zero".into());
                }
                Ok(a[0].rem_euclid(a[1]))
            }
            "gcd" => {
                arity(2)?;
                let (mut x, mut y) = (integer(a[0], name)?, integer(a[1], name)?);
                while y != 0.0 {
                    (x, y) = (y, x % y);
                }
                Ok(x.abs())
            }
            "ncr" => {
                arity(2)?;
                let (n, k) = (integer(a[0], name)?, integer(a[1], name)?);
                if k < 0.0 || k > n {
                    return Ok(0.0);
                }
                let k = k.min(n - k);
                let mut r = 1.0;
                let mut i = 1.0;
                while i <= k {
                    r = r * (n - k + i) / i;
                    i += 1.0;
                }
                Ok(r.round())
            }
            "min" => some().map(|_| a.iter().copied().fold(f64::INFINITY, f64::min)),
            "max" => some().map(|_| a.iter().copied().fold(f64::NEG_INFINITY, f64::max)),
            "sum" => some().map(|_| a.iter().sum()),
            "average" => some().map(|_| a.iter().sum::<f64>() / a.len() as f64),
            _ => Err(format!("Unknown function: {name}")),
        }
    }
}

fn check(v: f64) -> Result<f64, String> {
    if v.is_nan() {
        Err("Not defined".into())
    } else if v.is_infinite() {
        Err("Overflow".into())
    } else {
        Ok(v)
    }
}

fn integer(x: f64, name: &str) -> Result<f64, String> {
    if x.fract() == 0.0 && x.abs() < 9e15 {
        Ok(x)
    } else {
        Err(format!("{name} needs integer arguments"))
    }
}

fn factorial(x: f64) -> Result<f64, String> {
    if x < 0.0 || x.fract() != 0.0 {
        return Err("Factorial needs a non-negative integer".into());
    }
    if x > 170.0 {
        return Err("Overflow".into());
    }
    Ok((1..=x as u32).fold(1.0, |acc, i| acc * i as f64))
}

fn check_assignable(name: &str) -> Result<(), String> {
    if RESERVED.contains(&name) {
        Err(format!("{name} is reserved"))
    } else if BUILTINS.contains(&name) {
        Err(format!("{name} is a built-in function"))
    } else {
        Ok(())
    }
}

/// Matches `name ( p1 ; p2 … ) =` and returns the name, the parameters and where the body starts.
fn function_header(toks: &[Tok]) -> Option<(String, Vec<String>, usize)> {
    let Tok::Ident(name) = toks.first()? else { return None };
    if toks.get(1)? != &Tok::LParen {
        return None;
    }
    let mut params = Vec::new();
    let mut i = 2;
    loop {
        let Tok::Ident(p) = toks.get(i)? else { return None };
        params.push(p.clone());
        match toks.get(i + 1)? {
            Tok::Sep => i += 2,
            Tok::RParen => break,
            _ => return None,
        }
    }
    (toks.get(i + 2)? == &Tok::Assign).then(|| (name.clone(), params, i + 3))
}

fn lex(src: &str) -> Result<Vec<Tok>, String> {
    let c: Vec<char> = src.chars().collect();
    let mut toks = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        if ch.is_whitespace() {
            i += 1;
        } else if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)) {
            // 0x / 0b / 0o literals
            let radix = match (ch, c.get(i + 1).map(char::to_ascii_lowercase)) {
                ('0', Some('x')) => Some(16),
                ('0', Some('b')) => Some(2),
                ('0', Some('o')) => Some(8),
                _ => None,
            };
            if let Some(radix) = radix {
                let start = i + 2;
                let mut j = start;
                while j < c.len() && c[j].is_alphanumeric() {
                    j += 1;
                }
                let digits: String = c[start..j].iter().collect();
                let n = u64::from_str_radix(&digits, radix)
                    .map_err(|_| format!("Bad number: {}", c[i..j].iter().collect::<String>()))?;
                toks.push(Tok::Num(n as f64));
                i = j;
                continue;
            }
            let start = i;
            while i < c.len() && c[i].is_ascii_digit() {
                i += 1;
            }
            if i < c.len() && c[i] == '.' {
                i += 1;
                while i < c.len() && c[i].is_ascii_digit() {
                    i += 1;
                }
            }
            // An exponent only when digits follow, so `2e` still means 2·e.
            if i < c.len() && (c[i] == 'e' || c[i] == 'E') {
                let mut j = i + 1;
                if j < c.len() && (c[j] == '+' || c[j] == '-') {
                    j += 1;
                }
                if j < c.len() && c[j].is_ascii_digit() {
                    while j < c.len() && c[j].is_ascii_digit() {
                        j += 1;
                    }
                    i = j;
                }
            }
            let text: String = c[start..i].iter().collect();
            toks.push(Tok::Num(text.parse().map_err(|_| format!("Bad number: {text}"))?));
        } else if ch.is_alphabetic() || ch == '_' {
            let start = i;
            while i < c.len() && (c[i].is_alphanumeric() || c[i] == '_') {
                i += 1;
            }
            toks.push(Tok::Ident(c[start..i].iter().collect()));
        } else {
            i += 1;
            toks.push(match ch {
                '+' => Tok::Op('+'),
                '-' | '−' => Tok::Op('-'),
                '*' if c.get(i) == Some(&'*') => {
                    i += 1;
                    Tok::Op('^')
                }
                '*' | '×' | '·' => Tok::Op('*'),
                '/' | '÷' => Tok::Op('/'),
                '^' => Tok::Op('^'),
                '!' => Tok::Op('!'),
                '%' => Tok::Op('%'),
                '(' => Tok::LParen,
                ')' => Tok::RParen,
                ';' | ',' => Tok::Sep,
                '=' => Tok::Assign,
                other => return Err(format!("Unexpected character: {other}")),
            });
        }
    }
    Ok(toks)
}

struct Parser<'a> {
    toks: Vec<Tok>,
    pos: usize,
    engine: &'a Engine,
    params: &'a [String],
    /// The function being defined, which its own body may call.
    defining: Option<&'a str>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn eat(&mut self, t: &Tok) -> bool {
        let hit = self.peek() == Some(t);
        if hit {
            self.pos += 1;
        }
        hit
    }

    fn parse_all(&mut self) -> Result<Expr, String> {
        if self.toks.is_empty() {
            return Err("Missing expression".into());
        }
        let e = self.expr()?;
        match self.peek() {
            None => Ok(e),
            Some(Tok::RParen) => Err("Unmatched )".into()),
            Some(Tok::Assign) => Err("Can only assign to a name".into()),
            Some(_) => Err("Syntax error".into()),
        }
    }

    fn expr(&mut self) -> Result<Expr, String> {
        let mut lhs = self.term()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Op(c @ ('+' | '-'))) => *c,
                _ => return Ok(lhs),
            };
            self.pos += 1;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(self.term()?));
        }
    }

    fn term(&mut self) -> Result<Expr, String> {
        let mut lhs = self.unary()?;
        loop {
            let (op, explicit) = match self.peek() {
                Some(Tok::Op(c @ ('*' | '/'))) => (*c, true),
                Some(Tok::Ident(w)) if w == "mod" => ('m', true),
                // Implicit multiplication: 2pi, 3(4+1), (1+2)(3+4)
                Some(Tok::Num(_) | Tok::Ident(_) | Tok::LParen) => ('*', false),
                _ => return Ok(lhs),
            };
            let rhs = if explicit {
                self.pos += 1;
                self.unary()?
            } else {
                self.power()?
            };
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
    }

    fn unary(&mut self) -> Result<Expr, String> {
        if self.eat(&Tok::Op('-')) {
            Ok(Expr::Neg(Box::new(self.unary()?)))
        } else if self.eat(&Tok::Op('+')) {
            self.unary()
        } else {
            self.power()
        }
    }

    /// `^` binds tighter than unary minus and is right-associative: -2^2 = -4, 2^3^2 = 2^9.
    fn power(&mut self) -> Result<Expr, String> {
        let base = self.postfix()?;
        if self.eat(&Tok::Op('^')) {
            let exp = self.unary()?;
            Ok(Expr::Bin('^', Box::new(base), Box::new(exp)))
        } else {
            Ok(base)
        }
    }

    fn postfix(&mut self) -> Result<Expr, String> {
        let mut e = self.primary()?;
        loop {
            if self.eat(&Tok::Op('!')) {
                e = Expr::Fact(Box::new(e));
            } else if self.eat(&Tok::Op('%')) {
                e = Expr::Percent(Box::new(e));
            } else {
                return Ok(e);
            }
        }
    }

    fn is_value(&self, name: &str) -> bool {
        self.params.iter().any(|p| p == name)
            || self.engine.vars.contains_key(name)
            || matches!(name, "pi" | "π" | "e" | "ans")
    }

    fn primary(&mut self) -> Result<Expr, String> {
        let tok = self.peek().cloned();
        self.pos += 1;
        match tok {
            Some(Tok::Num(n)) => Ok(Expr::Num(n)),
            Some(Tok::LParen) => {
                let e = self.expr()?;
                // A missing closing parenthesis at the end of the line is forgiven.
                if !self.eat(&Tok::RParen) && self.peek().is_some() {
                    return Err("Expected )".into());
                }
                Ok(e)
            }
            Some(Tok::Ident(name)) => {
                // `x(…)` is a call unless x is a value, where it is x·(…).
                if self.peek() == Some(&Tok::LParen) && !self.is_value(&name) {
                    self.pos += 1;
                    let mut args = Vec::new();
                    if !self.eat(&Tok::RParen) {
                        loop {
                            args.push(self.expr()?);
                            if self.eat(&Tok::Sep) {
                                continue;
                            }
                            if !self.eat(&Tok::RParen) && self.peek().is_some() {
                                return Err("Expected )".into());
                            }
                            break;
                        }
                    }
                    if !self.engine.funcs.contains_key(&name)
                        && !BUILTINS.contains(&name.as_str())
                        && self.defining != Some(name.as_str())
                    {
                        return Err(format!("Unknown function: {name}"));
                    }
                    Ok(Expr::Call(name, args))
                } else {
                    Ok(Expr::Var(name))
                }
            }
            Some(Tok::RParen) => Err("Unexpected )".into()),
            Some(_) => Err("Syntax error".into()),
            None => Err("Incomplete expression".into()),
        }
    }
}

/// Formats a value with up to 15 significant digits, which hides binary rounding noise
/// (0.1 + 0.2 shows as 0.3).
pub fn format_number(x: f64) -> String {
    fn trim(s: &str) -> &str {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.')
        } else {
            s
        }
    }
    if x == 0.0 {
        return "0".into();
    }
    let a = x.abs();
    if (1e-6..1e15).contains(&a) {
        let mag = a.log10().floor() as i32;
        let decimals = (14 - mag).clamp(0, 20) as usize;
        trim(&format!("{x:.decimals$}")).to_string()
    } else {
        let s = format!("{x:.14e}");
        let (mantissa, exp) = s.split_once('e').unwrap();
        format!("{}e{exp}", trim(mantissa))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calc(e: &mut Engine, s: &str) -> String {
        match e.eval(s) {
            Ok(Outcome::Value(v) | Outcome::Assigned(_, v)) => format_number(v),
            Ok(Outcome::Defined(n)) => format!("defined {n}"),
            Err(err) => format!("error: {err}"),
        }
    }

    #[test]
    fn arithmetic() {
        let mut e = Engine::default();
        assert_eq!(calc(&mut e, "1 + 2 * 3"), "7");
        assert_eq!(calc(&mut e, "(1 + 2) * 3"), "9");
        assert_eq!(calc(&mut e, "0.1 + 0.2"), "0.3");
        assert_eq!(calc(&mut e, "-2^2"), "-4");
        assert_eq!(calc(&mut e, "2^3^2"), "512");
        assert_eq!(calc(&mut e, "2^-1"), "0.5");
        assert_eq!(calc(&mut e, "5!"), "120");
        assert_eq!(calc(&mut e, "50%"), "0.5");
        assert_eq!(calc(&mut e, "7 mod 3"), "1");
        assert_eq!(calc(&mut e, "0xff + 0b101"), "260");
        assert_eq!(calc(&mut e, "1.5e3"), "1500");
        assert_eq!(calc(&mut e, "1/0"), "error: Division by zero");
        assert_eq!(calc(&mut e, "2^100"), "1.26765060022823e30");
    }

    #[test]
    fn functions_and_constants() {
        let mut e = Engine::default();
        assert_eq!(calc(&mut e, "sqrt(16)"), "4");
        assert_eq!(calc(&mut e, "cos(pi)"), "-1");
        assert_eq!(calc(&mut e, "2pi"), "6.28318530717959");
        assert_eq!(calc(&mut e, "3(4+1)"), "15");
        assert_eq!(calc(&mut e, "log(2; 8)"), "3");
        assert_eq!(calc(&mut e, "max(1; 5; 3)"), "5");
        assert_eq!(calc(&mut e, "sqrt(2"), "1.4142135623731");
        assert_eq!(calc(&mut e, "ln(e)"), "1");
        e.degrees = true;
        assert_eq!(calc(&mut e, "sin(90)"), "1");
    }

    #[test]
    fn variables() {
        let mut e = Engine::default();
        assert_eq!(calc(&mut e, "x = 3"), "3");
        assert_eq!(calc(&mut e, "y = x^2 + 1"), "10");
        assert_eq!(calc(&mut e, "x y"), "30");
        assert_eq!(calc(&mut e, "x(2)"), "6");
        assert_eq!(calc(&mut e, "2x"), "6");
        assert_eq!(calc(&mut e, "z"), "error: Unknown variable: z");
        assert_eq!(calc(&mut e, "pi = 3"), "error: pi is reserved");
        assert_eq!(calc(&mut e, "sin = 3"), "error: sin is a built-in function");
    }

    #[test]
    fn ans() {
        let mut e = Engine::default();
        assert_eq!(calc(&mut e, "ans"), "error: No previous result");
        assert_eq!(calc(&mut e, "6 * 7"), "42");
        assert_eq!(calc(&mut e, "ans + 1"), "43");
        assert_eq!(calc(&mut e, "* 2"), "86");
        assert_eq!(e.preview("ans / 2").unwrap(), Some(43.0));
        assert_eq!(e.ans, Some(86.0));
    }

    #[test]
    fn user_functions() {
        let mut e = Engine::default();
        assert_eq!(calc(&mut e, "f(x) = x^2 + 1"), "defined f");
        assert_eq!(calc(&mut e, "f(3)"), "10");
        assert_eq!(calc(&mut e, "hyp(a; b) = sqrt(a^2 + b^2)"), "defined hyp");
        assert_eq!(calc(&mut e, "hyp(3; 4)"), "5");
        assert_eq!(calc(&mut e, "f(1; 2)"), "error: f takes 1 argument(s), got 2");
        assert_eq!(calc(&mut e, "g(x) = g(x)"), "defined g");
        assert_eq!(calc(&mut e, "g(1)"), "error: Recursion too deep");
    }
}
