//! Reading source files: comments, statement splitting, `.include`,
//! macros (`.macro`/`.endm`), `.rept`/`.endr` and `.if`/`.else`/`.endif`.

use crate::expr::{eval, lex, EvalCtx, ExprParser};
use crate::AsmError;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Where a statement came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loc {
    pub file: Rc<str>,
    pub line: u32,
}

/// One statement after preprocessing.
#[derive(Clone, Debug)]
pub struct Line {
    pub text: String,
    pub loc: Loc,
}

/// Supplies file contents to the assembler.
pub trait Loader {
    fn load(&self, path: &Path) -> io::Result<String>;
}

/// Reads files from the file system.
pub struct FsLoader;

impl Loader for FsLoader {
    fn load(&self, path: &Path) -> io::Result<String> {
        std::fs::read_to_string(path)
    }
}

/// Serves files from memory (for tests and embedding).
#[derive(Default)]
pub struct MemLoader(pub HashMap<PathBuf, String>);

impl Loader for MemLoader {
    fn load(&self, path: &Path) -> io::Result<String> {
        self.0.get(path).cloned().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such file"))
    }
}

/// Remove comments and split a physical line into statements.
fn split_statements(line: &str, in_block: &mut bool) -> Vec<String> {
    let b = line.as_bytes();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut i = 0;
    let mut quote: Option<u8> = None;
    while i < b.len() {
        let c = b[i];
        if *in_block {
            if c == b'*' && b.get(i + 1) == Some(&b'/') {
                *in_block = false;
                i += 2;
            } else {
                i += 1;
            }
            continue;
        }
        if let Some(q) = quote {
            cur.push(c as char);
            if c == b'\\' && i + 1 < b.len() {
                cur.push(b[i + 1] as char);
                i += 2;
                continue;
            }
            if c == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        match c {
            b'"' => {
                quote = Some(c);
                cur.push('"');
            }
            b'\'' => {
                // A character literal: copy up to the closing quote.
                cur.push('\'');
                let mut j = i + 1;
                if b.get(j) == Some(&b'\\') {
                    cur.push('\\');
                    j += 1;
                }
                if let Some(&ch) = b.get(j) {
                    cur.push(ch as char);
                    j += 1;
                }
                if b.get(j) == Some(&b'\'') {
                    cur.push('\'');
                    j += 1;
                }
                i = j;
                continue;
            }
            b'#' => break,
            b'/' if b.get(i + 1) == Some(&b'/') => break,
            b'/' if b.get(i + 1) == Some(&b'*') => {
                *in_block = true;
                i += 2;
                continue;
            }
            b';' => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c as char),
        }
        i += 1;
    }
    out.push(cur);
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

struct Macro {
    params: Vec<(String, Option<String>)>,
    body: Vec<Line>,
}

/// Expands a source tree into a flat list of statements.
pub struct Preprocessor<'a> {
    loader: &'a dyn Loader,
    include_dirs: Vec<PathBuf>,
    macros: HashMap<String, Rc<Macro>>,
    counter: u32,
    pub errors: Vec<AsmError>,
    pub out: Vec<Line>,
    depth: u32,
    /// Symbols seen in `.equ`/`.set` so far, with their value when it was a
    /// constant. Used by `.if`, `.ifdef` and `.ifndef`.
    symbols: HashMap<String, Option<i64>>,
}

fn first_word(s: &str) -> &str {
    s.split(|c: char| c.is_whitespace() || c == ',').next().unwrap_or("")
}

/// Split macro arguments at top-level commas.
fn split_args(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut depth = 0;
    let mut cur = String::new();
    let mut in_str = false;
    let mut prev = '\0';
    for c in s.chars() {
        if in_str {
            cur.push(c);
            if c == '"' && prev != '\\' {
                in_str = false;
            }
            prev = c;
            continue;
        }
        match c {
            '"' => {
                in_str = true;
                cur.push(c);
            }
            '(' => {
                depth += 1;
                cur.push(c);
            }
            ')' => {
                depth -= 1;
                cur.push(c);
            }
            ',' if depth == 0 => args.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
        prev = c;
    }
    if !cur.trim().is_empty() || !args.is_empty() {
        args.push(cur.trim().to_string());
    }
    args
}

/// Split leading `label:` definitions off a statement.
pub fn split_labels(s: &str) -> (Vec<String>, &str) {
    let mut labels = Vec::new();
    let mut rest = s.trim_start();
    loop {
        let end = rest
            .char_indices()
            .find(|&(_, c)| !(c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '$'))
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        if end > 0 && rest[end..].starts_with(':') {
            labels.push(rest[..end].to_string());
            rest = rest[end + 1..].trim_start();
        } else {
            return (labels, rest);
        }
    }
}

fn const_eval_with(s: &str, syms: &HashMap<String, i64>) -> Result<i64, String> {
    let toks = lex(s)?;
    let local = |_: u32, _: bool| -> Result<String, String> { Err("local labels are not allowed here".into()) };
    let mut p = ExprParser { toks: &toks, pos: 0, local: &local };
    let e = p.parse()?;
    if !p.at_end() {
        return Err("junk after expression".into());
    }
    let hi = HashMap::new();
    eval(&e, &EvalCtx { syms, dot: 0, lenient: false, pcrel_hi: &hi })
        .map_err(|e| format!("{e} (only constants are allowed here)"))
}

impl<'a> Preprocessor<'a> {
    pub fn new(loader: &'a dyn Loader, include_dirs: Vec<PathBuf>) -> Self {
        Preprocessor {
            loader,
            include_dirs,
            macros: HashMap::new(),
            counter: 0,
            errors: Vec::new(),
            out: Vec::new(),
            depth: 0,
            symbols: HashMap::new(),
        }
    }

    /// Predefine a constant symbol (the `-D` option).
    pub fn define(&mut self, name: &str, value: i64) {
        self.symbols.insert(name.to_string(), Some(value));
    }

    fn consts(&self) -> HashMap<String, i64> {
        self.symbols.iter().filter_map(|(k, v)| v.map(|v| (k.clone(), v))).collect()
    }

    /// Remember a symbol defined by `.equ`/`.set` in this statement.
    fn note_symbol(&mut self, text: &str) {
        let w = first_word(text);
        if !matches!(w, ".equ" | ".set" | ".equiv") {
            return;
        }
        let rest = text[w.len()..].trim();
        if let Some((name, value)) = rest.split_once(',') {
            let v = const_eval_with(value.trim(), &self.consts()).ok();
            self.symbols.insert(name.trim().to_string(), v);
        }
    }

    fn err(&mut self, loc: &Loc, msg: impl Into<String>) {
        self.errors.push(AsmError { file: loc.file.to_string(), line: loc.line, msg: msg.into() });
    }

    /// Read a file and process it.
    pub fn file(&mut self, path: &Path, from: Option<&Loc>) {
        let text = match self.loader.load(path) {
            Ok(t) => t,
            Err(e) => {
                let loc = from.cloned().unwrap_or(Loc { file: path.display().to_string().into(), line: 0 });
                self.err(&loc, format!("cannot read `{}`: {e}", path.display()));
                return;
            }
        };
        self.text(&path.display().to_string(), &text);
    }

    /// Process source text named `name`.
    pub fn text(&mut self, name: &str, text: &str) {
        let file: Rc<str> = name.into();
        let mut lines = Vec::new();
        let mut in_block = false;
        for (n, raw) in text.lines().enumerate() {
            for st in split_statements(raw, &mut in_block) {
                lines.push(Line { text: st, loc: Loc { file: file.clone(), line: n as u32 + 1 } });
            }
        }
        self.lines(&lines);
    }

    fn lines(&mut self, lines: &[Line]) {
        self.depth += 1;
        if self.depth > 64 {
            if let Some(l) = lines.first() {
                self.err(&l.loc, "macro, .rept or .include nesting is too deep");
            }
            self.depth -= 1;
            return;
        }
        let mut i = 0;
        // Stack of (active, seen_else, parent_active).
        let mut conds: Vec<(bool, bool, bool)> = Vec::new();
        while i < lines.len() {
            let line = &lines[i];
            i += 1;
            let active = conds.last().map(|c| c.0).unwrap_or(true);
            let w = first_word(&line.text);
            match w {
                ".if" | ".ifdef" | ".ifndef" => {
                    let v = if !active {
                        false
                    } else if w == ".if" {
                        match const_eval_with(line.text[3..].trim(), &self.consts()) {
                            Ok(v) => v != 0,
                            Err(e) => {
                                self.err(&line.loc, e);
                                false
                            }
                        }
                    } else {
                        let name = line.text[w.len()..].trim();
                        let def = self.macros.contains_key(name) || self.symbols.contains_key(name);
                        if w == ".ifdef" {
                            def
                        } else {
                            !def
                        }
                    };
                    conds.push((v, false, active));
                    continue;
                }
                ".else" => {
                    match conds.last_mut() {
                        Some(c) if !c.1 => {
                            c.1 = true;
                            c.0 = c.2 && !c.0;
                        }
                        _ => self.err(&line.loc, ".else without .if"),
                    }
                    continue;
                }
                ".endif" => {
                    if conds.pop().is_none() {
                        self.err(&line.loc, ".endif without .if");
                    }
                    continue;
                }
                _ => {}
            }
            if !active {
                // Skip nested blocks inside inactive regions as whole units.
                continue;
            }
            match w {
                ".macro" => {
                    let rest = line.text[6..].trim();
                    let name = first_word(rest).to_string();
                    if name.is_empty() {
                        self.err(&line.loc, ".macro needs a name");
                    }
                    let params_text = rest[name.len()..].trim();
                    let mut params = Vec::new();
                    for p in params_text.split(|c: char| c == ',' || c.is_whitespace()).filter(|p| !p.is_empty()) {
                        let (n, d) = match p.split_once('=') {
                            Some((n, d)) => (n, Some(d.to_string())),
                            None => (p, None),
                        };
                        let n = n.split(':').next().unwrap_or(n);
                        params.push((n.to_string(), d));
                    }
                    let mut body = Vec::new();
                    let mut nest = 0;
                    let mut closed = false;
                    while i < lines.len() {
                        let l = &lines[i];
                        i += 1;
                        let fw = first_word(&l.text);
                        if fw == ".macro" {
                            nest += 1;
                        } else if fw == ".endm" {
                            if nest == 0 {
                                closed = true;
                                break;
                            }
                            nest -= 1;
                        }
                        body.push(l.clone());
                    }
                    if !closed {
                        self.err(&line.loc, format!("macro `{name}` has no .endm"));
                    }
                    self.macros.insert(name, Rc::new(Macro { params, body }));
                }
                ".endm" => self.err(&line.loc, ".endm without .macro"),
                ".rept" => {
                    let count = match const_eval_with(line.text[5..].trim(), &self.consts()) {
                        Ok(v) if (0..=100_000).contains(&v) => v,
                        Ok(v) => {
                            self.err(&line.loc, format!(".rept count {v} out of range"));
                            0
                        }
                        Err(e) => {
                            self.err(&line.loc, e);
                            0
                        }
                    };
                    let mut body = Vec::new();
                    let mut nest = 0;
                    let mut closed = false;
                    while i < lines.len() {
                        let l = &lines[i];
                        i += 1;
                        let fw = first_word(&l.text);
                        if fw == ".rept" {
                            nest += 1;
                        } else if fw == ".endr" {
                            if nest == 0 {
                                closed = true;
                                break;
                            }
                            nest -= 1;
                        }
                        body.push(l.clone());
                    }
                    if !closed {
                        self.err(&line.loc, ".rept has no .endr");
                    }
                    for _ in 0..count {
                        self.lines(&body);
                    }
                }
                ".endr" => self.err(&line.loc, ".endr without .rept"),
                ".include" => {
                    let arg = line.text[8..].trim();
                    let Some(name) = arg.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
                        self.err(&line.loc, ".include needs a quoted file name");
                        continue;
                    };
                    let base = Path::new(&*line.loc.file).parent().map(|p| p.to_path_buf()).unwrap_or_default();
                    let mut cands = vec![base.join(name)];
                    cands.extend(self.include_dirs.iter().map(|d| d.join(name)));
                    let found = cands.iter().find(|c| self.loader.load(c).is_ok()).cloned();
                    match found {
                        Some(p) => {
                            self.depth += 1;
                            let loc = line.loc.clone();
                            self.file(&p, Some(&loc));
                            self.depth -= 1;
                        }
                        None => self.err(&line.loc, format!("cannot find include file `{name}`")),
                    }
                }
                _ => {
                    let (labels, rest) = split_labels(&line.text);
                    let mname = first_word(rest);
                    if let Some(m) = self.macros.get(mname).cloned() {
                        for l in labels {
                            self.out.push(Line { text: format!("{l}:"), loc: line.loc.clone() });
                        }
                        self.expand(&m, mname, rest[mname.len()..].trim(), &line.loc);
                    } else {
                        self.note_symbol(rest);
                        self.out.push(line.clone());
                    }
                }
            }
        }
        if !conds.is_empty() {
            if let Some(l) = lines.last() {
                self.err(&l.loc, ".if without .endif");
            }
        }
        self.depth -= 1;
    }

    fn expand(&mut self, m: &Macro, name: &str, args: &str, loc: &Loc) {
        let args = split_args(args);
        if args.len() > m.params.len() {
            self.err(loc, format!("macro `{name}` takes {} arguments, got {}", m.params.len(), args.len()));
            return;
        }
        let mut values = Vec::new();
        for (idx, (p, def)) in m.params.iter().enumerate() {
            match args.get(idx).filter(|a| !a.is_empty()).or(def.as_ref()) {
                Some(v) => values.push((p.clone(), v.clone())),
                None => {
                    self.err(loc, format!("macro `{name}` is missing argument `{p}`"));
                    return;
                }
            }
        }
        // Longest names first so `\ab` is not replaced by `\a`.
        values.sort_by_key(|(p, _)| std::cmp::Reverse(p.len()));
        self.counter += 1;
        let id = self.counter.to_string();
        let body: Vec<Line> = m
            .body
            .iter()
            .map(|l| {
                let mut t = l.text.clone();
                for (p, v) in &values {
                    t = t.replace(&format!("\\{p}"), v);
                }
                t = t.replace("\\@", &id).replace("\\()", "");
                Line { text: t, loc: loc.clone() }
            })
            .collect();
        self.lines(&body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pp(src: &str) -> Vec<String> {
        let loader = MemLoader::default();
        let mut p = Preprocessor::new(&loader, vec![]);
        p.text("t.s", src);
        assert!(p.errors.is_empty(), "{:?}", p.errors);
        p.out.into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn comments_and_statements() {
        assert_eq!(
            pp("li a0, 1 # one\nli a1, '#'; nop // x\n/* a\n b */ ret"),
            vec!["li a0, 1", "li a1, '#'", "nop", "ret"]
        );
        assert_eq!(pp(".ascii \"a#b;c\""), vec![".ascii \"a#b;c\""]);
    }

    #[test]
    fn macros_and_rept() {
        let out = pp(".macro M a, b=7\nli \\a, \\b\n.endm\nx: M a0\nM a1, 3\n.rept 2\nnop\n.endr");
        assert_eq!(out, vec!["x:", "li a0, 7", "li a1, 3", "nop", "nop"]);
        let out = pp(".if 1 - 1\nbad\n.else\ngood\n.endif");
        assert_eq!(out, vec!["good"]);
        let out = pp(".equ N, 4\n.if N * 2 == 8\nyes\n.endif\n.ifndef N\nno\n.endif\n.ifdef M\nno\n.endif");
        assert_eq!(out, vec![".equ N, 4", "yes"]);
    }

    #[test]
    fn include() {
        let mut l = MemLoader::default();
        l.0.insert(PathBuf::from("dir/inc.s"), "nop".into());
        l.0.insert(PathBuf::from("dir/main.s"), ".include \"inc.s\"\nret".into());
        let mut p = Preprocessor::new(&l, vec![]);
        p.file(Path::new("dir/main.s"), None);
        assert!(p.errors.is_empty());
        assert_eq!(p.out.len(), 2);
        assert_eq!(Path::new(&*p.out[0].loc.file), Path::new("dir/inc.s"));
    }

    #[test]
    fn labels() {
        assert_eq!(split_labels("a: b: nop"), (vec!["a".to_string(), "b".to_string()], "nop"));
        assert_eq!(split_labels("1: j 1b").0, vec!["1".to_string()]);
        assert_eq!(split_labels("csrr a0, mstatus").0.len(), 0);
    }
}
