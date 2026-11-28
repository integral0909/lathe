//! Tokens and expressions.

use std::collections::HashMap;

/// A lexical token.
#[derive(Clone, Debug, PartialEq)]
pub enum Tok {
    Ident(String),
    Num(i64),
    Str(Vec<u8>),
    /// Numeric local label reference such as `1f` or `2b`.
    LocalRef(u32, bool),
    Punct(&'static str),
}

const PUNCTS: &[&str] = &[
    "<<", ">>", "==", "!=", "<=", ">=", "&&", "||", ",", "(", ")", "+", "-", "*", "/", "%", "&", "|", "^", "~", "!",
    "<", ">", "=", ":",
];

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c == b'.' || c == b'$'
}

fn is_ident_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'.' || c == b'$'
}

/// Read a backslash escape starting after the backslash.
fn escape(b: &[u8], i: &mut usize) -> Result<u8, String> {
    let c = *b.get(*i).ok_or("unterminated escape")?;
    *i += 1;
    Ok(match c {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'a' => 7,
        b'b' => 8,
        b'f' => 12,
        b'v' => 11,
        b'e' => 27,
        b'\\' => b'\\',
        b'"' => b'"',
        b'\'' => b'\'',
        b'x' => {
            let mut v: u32 = 0;
            let mut n = 0;
            while *i < b.len() && b[*i].is_ascii_hexdigit() && n < 2 {
                v = v * 16 + (b[*i] as char).to_digit(16).unwrap();
                *i += 1;
                n += 1;
            }
            if n == 0 {
                return Err("\\x needs hex digits".into());
            }
            v as u8
        }
        b'0'..=b'7' => {
            let mut v: u32 = (c - b'0') as u32;
            let mut n = 1;
            while *i < b.len() && (b'0'..=b'7').contains(&b[*i]) && n < 3 {
                v = v * 8 + (b[*i] - b'0') as u32;
                *i += 1;
                n += 1;
            }
            v as u8
        }
        other => return Err(format!("unknown escape `\\{}`", other as char)),
    })
}

fn parse_number(s: &str) -> Result<i64, String> {
    let (digits, radix) = if let Some(r) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        (r, 16)
    } else if let Some(r) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        (r, 2)
    } else if s.len() > 1 && s.starts_with('0') {
        (&s[1..], 8)
    } else {
        (s, 10)
    };
    let digits = digits.replace('_', "");
    if digits.is_empty() {
        return Err(format!("bad number `{s}`"));
    }
    u64::from_str_radix(&digits, radix).map(|v| v as i64).map_err(|_| format!("bad number `{s}`"))
}

/// Split one statement into tokens.
pub fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let b = text.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let s = &text[start..i];
            let last = s.as_bytes()[s.len() - 1];
            if (last == b'f' || last == b'b') && s[..s.len() - 1].bytes().all(|d| d.is_ascii_digit()) && s.len() > 1 {
                let n: u32 = s[..s.len() - 1].parse().map_err(|_| format!("bad local label `{s}`"))?;
                out.push(Tok::LocalRef(n, last == b'f'));
            } else {
                out.push(Tok::Num(parse_number(s)?));
            }
            continue;
        }
        if is_ident_start(c) {
            let start = i;
            while i < b.len() && is_ident_char(b[i]) {
                i += 1;
            }
            out.push(Tok::Ident(text[start..i].to_string()));
            continue;
        }
        if c == b'"' {
            i += 1;
            let mut s = Vec::new();
            loop {
                let Some(&ch) = b.get(i) else {
                    return Err("unterminated string".into());
                };
                i += 1;
                match ch {
                    b'"' => break,
                    b'\\' => s.push(escape(b, &mut i)?),
                    _ => s.push(ch),
                }
            }
            out.push(Tok::Str(s));
            continue;
        }
        if c == b'\'' {
            i += 1;
            let ch = match b.get(i) {
                Some(b'\\') => {
                    i += 1;
                    escape(b, &mut i)?
                }
                Some(&ch) => {
                    i += 1;
                    ch
                }
                None => return Err("unterminated character".into()),
            };
            if b.get(i) == Some(&b'\'') {
                i += 1;
            }
            out.push(Tok::Num(ch as i64));
            continue;
        }
        let rest = &text[i..];
        match PUNCTS.iter().find(|p| rest.starts_with(**p)) {
            Some(p) => {
                out.push(Tok::Punct(p));
                i += p.len();
            }
            None => return Err(format!("unexpected character `{}`", rest.chars().next().unwrap())),
        }
    }
    Ok(out)
}

/// Relocation-style operators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reloc {
    Hi,
    Lo,
    PcrelHi,
    PcrelLo,
}

/// An expression.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    Num(i64),
    Sym(String),
    /// The current location `.`.
    Dot,
    Neg(Box<Expr>),
    Not(Box<Expr>),
    LNot(Box<Expr>),
    Bin(&'static str, Box<Expr>, Box<Expr>),
    Reloc(Reloc, Box<Expr>),
}

impl Expr {
    /// The relocation operator at the top of the expression, if any.
    pub fn reloc(&self) -> Option<(Reloc, &Expr)> {
        match self {
            Expr::Reloc(r, e) => Some((*r, e)),
            _ => None,
        }
    }

    /// True if every symbol the expression mentions is in `syms`.
    pub fn all_defined(&self, syms: &HashMap<String, i64>) -> bool {
        match self {
            Expr::Num(_) | Expr::Dot => true,
            Expr::Sym(s) => syms.contains_key(s),
            Expr::Neg(e) | Expr::Not(e) | Expr::LNot(e) | Expr::Reloc(_, e) => e.all_defined(syms),
            Expr::Bin(_, a, b) => a.all_defined(syms) && b.all_defined(syms),
        }
    }

    /// True if the expression mentions a symbol or `.`.
    pub fn uses_symbols(&self) -> bool {
        match self {
            Expr::Num(_) => false,
            Expr::Sym(_) | Expr::Dot => true,
            Expr::Neg(e) | Expr::Not(e) | Expr::LNot(e) | Expr::Reloc(_, e) => e.uses_symbols(),
            Expr::Bin(_, a, b) => a.uses_symbols() || b.uses_symbols(),
        }
    }
}

/// Parses expressions from a token slice.
pub struct ExprParser<'a> {
    pub toks: &'a [Tok],
    pub pos: usize,
    /// Maps numeric local label references to generated names.
    pub local: &'a dyn Fn(u32, bool) -> Result<String, String>,
}

fn prec(op: &str) -> Option<u8> {
    Some(match op {
        "||" => 1,
        "&&" => 2,
        "|" => 3,
        "^" => 4,
        "&" => 5,
        "==" | "!=" => 6,
        "<" | ">" | "<=" | ">=" => 7,
        "<<" | ">>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        _ => return None,
    })
}

impl ExprParser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    pub fn at_end(&self) -> bool {
        self.pos >= self.toks.len()
    }

    pub fn parse(&mut self) -> Result<Expr, String> {
        self.binary(0)
    }

    fn binary(&mut self, min: u8) -> Result<Expr, String> {
        let mut lhs = self.unary()?;
        while let Some(Tok::Punct(op)) = self.peek() {
            let op = *op;
            let Some(p) = prec(op) else { break };
            if p <= min {
                break;
            }
            self.pos += 1;
            let rhs = self.binary(p)?;
            lhs = Expr::Bin(op, Box::new(lhs), Box::new(rhs));
        }
        Ok(lhs)
    }

    fn unary(&mut self) -> Result<Expr, String> {
        let t = self.peek().cloned().ok_or("expected an expression")?;
        self.pos += 1;
        match t {
            Tok::Num(n) => Ok(Expr::Num(n)),
            Tok::Ident(s) if s == "." => Ok(Expr::Dot),
            Tok::Ident(s) => Ok(Expr::Sym(s)),
            Tok::LocalRef(n, fwd) => Ok(Expr::Sym((self.local)(n, fwd)?)),
            Tok::Punct("-") => Ok(Expr::Neg(Box::new(self.unary()?))),
            Tok::Punct("+") => self.unary(),
            Tok::Punct("~") => Ok(Expr::Not(Box::new(self.unary()?))),
            Tok::Punct("!") => Ok(Expr::LNot(Box::new(self.unary()?))),
            Tok::Punct("(") => {
                let e = self.parse()?;
                self.expect(")")?;
                Ok(e)
            }
            Tok::Punct("%") => {
                let name = match self.peek() {
                    Some(Tok::Ident(s)) => s.clone(),
                    _ => return Err("expected relocation name after `%`".into()),
                };
                self.pos += 1;
                let r = match name.as_str() {
                    "hi" => Reloc::Hi,
                    "lo" => Reloc::Lo,
                    "pcrel_hi" => Reloc::PcrelHi,
                    "pcrel_lo" => Reloc::PcrelLo,
                    _ => return Err(format!("unknown relocation `%{name}`")),
                };
                self.expect("(")?;
                let e = self.parse()?;
                self.expect(")")?;
                Ok(Expr::Reloc(r, Box::new(e)))
            }
            Tok::Str(_) => Err("unexpected string in expression".into()),
            Tok::Punct(p) => Err(format!("unexpected `{p}` in expression")),
        }
    }

    pub fn expect(&mut self, p: &str) -> Result<(), String> {
        match self.peek() {
            Some(Tok::Punct(q)) if *q == p => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(format!("expected `{p}`")),
        }
    }
}

/// What symbols resolve to during evaluation.
pub struct EvalCtx<'a> {
    pub syms: &'a HashMap<String, i64>,
    pub dot: i64,
    /// In early passes undefined symbols evaluate to 0 instead of failing.
    pub lenient: bool,
    /// Target address of the `%pcrel_hi` at a given address.
    pub pcrel_hi: &'a HashMap<i64, Expr>,
}

pub fn sext12(v: i64) -> i64 {
    (v << 52) >> 52
}

pub fn hi20(v: i64) -> i64 {
    (v.wrapping_add(0x800) >> 12) & 0xfffff
}

/// Evaluate an expression.
pub fn eval(e: &Expr, cx: &EvalCtx) -> Result<i64, String> {
    Ok(match e {
        Expr::Num(n) => *n,
        Expr::Dot => cx.dot,
        Expr::Sym(s) => match cx.syms.get(s) {
            Some(v) => *v,
            None if cx.lenient => 0,
            None => return Err(format!("undefined symbol `{}`", display_sym(s))),
        },
        Expr::Neg(a) => eval(a, cx)?.wrapping_neg(),
        Expr::Not(a) => !eval(a, cx)?,
        Expr::LNot(a) => (eval(a, cx)? == 0) as i64,
        Expr::Bin(op, a, b) => {
            let x = eval(a, cx)?;
            let y = eval(b, cx)?;
            match *op {
                "+" => x.wrapping_add(y),
                "-" => x.wrapping_sub(y),
                "*" => x.wrapping_mul(y),
                "/" | "%" => {
                    if y == 0 {
                        if cx.lenient {
                            return Ok(0);
                        }
                        return Err("division by zero".into());
                    }
                    if *op == "/" {
                        x.wrapping_div(y)
                    } else {
                        x.wrapping_rem(y)
                    }
                }
                "<<" => x.wrapping_shl(y as u32),
                ">>" => x.wrapping_shr(y as u32),
                "&" => x & y,
                "|" => x | y,
                "^" => x ^ y,
                "==" => (x == y) as i64,
                "!=" => (x != y) as i64,
                "<" => (x < y) as i64,
                ">" => (x > y) as i64,
                "<=" => (x <= y) as i64,
                ">=" => (x >= y) as i64,
                "&&" => (x != 0 && y != 0) as i64,
                "||" => (x != 0 || y != 0) as i64,
                _ => unreachable!(),
            }
        }
        Expr::Reloc(r, a) => match r {
            Reloc::Hi => hi20(eval(a, cx)?),
            Reloc::Lo => sext12(eval(a, cx)?),
            Reloc::PcrelHi => hi20(eval(a, cx)?.wrapping_sub(cx.dot)),
            Reloc::PcrelLo => {
                let at = eval(a, cx)?;
                match cx.pcrel_hi.get(&at) {
                    Some(t) => {
                        let inner = EvalCtx { dot: at, ..*cx };
                        sext12(eval(t, &inner)?.wrapping_sub(at))
                    }
                    None if cx.lenient => 0,
                    None => return Err("%pcrel_lo must name the label of an instruction that uses %pcrel_hi".into()),
                }
            }
        },
    })
}

/// Generated local label names contain a control character; show them as
/// the user wrote them.
pub fn display_sym(s: &str) -> String {
    match s.split_once('\u{2}') {
        Some((n, _)) => format!("local label {n}"),
        None => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(s: &str) -> i64 {
        let toks = lex(s).unwrap();
        let local = |_: u32, _: bool| -> Result<String, String> { Err("no".into()) };
        let mut p = ExprParser { toks: &toks, pos: 0, local: &local };
        let e = p.parse().unwrap();
        assert!(p.at_end(), "{s}");
        let syms = HashMap::from([("x".to_string(), 0x1000i64)]);
        let hi = HashMap::new();
        eval(&e, &EvalCtx { syms: &syms, dot: 0x100, lenient: false, pcrel_hi: &hi }).unwrap()
    }

    #[test]
    fn arithmetic() {
        assert_eq!(ev("1 + 2 * 3"), 7);
        assert_eq!(ev("(1 + 2) * 3"), 9);
        assert_eq!(ev("1 << 4 | 1"), 17);
        assert_eq!(ev("-1"), -1);
        assert_eq!(ev("~0"), -1);
        assert_eq!(ev("0x10 - 0b11"), 13);
        assert_eq!(ev("'A'"), 65);
        assert_eq!(ev("'\\n'"), 10);
        assert_eq!(ev("x + 4"), 0x1004);
        assert_eq!(ev(". + 8"), 0x108);
        assert_eq!(ev("%hi(0x12345fff)"), 0x12346);
        assert_eq!(ev("%lo(0x12345fff)"), -1);
        assert_eq!(ev("10 - 3 - 2"), 5);
        assert_eq!(ev("017"), 15);
        assert_eq!(ev("0xffffffffffffffff"), -1);
    }

    #[test]
    fn lexing() {
        let t = lex("beq a0, a1, 1f").unwrap();
        assert_eq!(t[5], Tok::LocalRef(1, true));
        assert_eq!(lex("\"a\\tb\\x41\\101\"").unwrap(), vec![Tok::Str(b"a\tbAA".to_vec())]);
        assert!(lex("\"open").is_err());
        assert!(lex("@").is_err());
    }
}
