//! A GNU-style RISC-V assembler producing ELF64 executables.
//!
//! ```
//! let out = lathe_asm::assemble_str("t.s", "_start: li a0, 42\n ret\n", &Default::default()).unwrap();
//! assert_eq!(out.image.entry, 0x8000_0000);
//! ```

mod asm;
pub mod expr;
pub mod source;

pub use asm::{li_seq, ListEntry, Output};
pub use source::{FsLoader, Loader, MemLoader};

use std::fmt;
use std::path::{Path, PathBuf};

/// An error with a source position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsmError {
    pub file: String,
    pub line: u32,
    pub msg: String,
}

impl fmt::Display for AsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.file.is_empty() {
            write!(f, "error: {}", self.msg)
        } else {
            write!(f, "{}:{}: error: {}", self.file, self.line, self.msg)
        }
    }
}

impl std::error::Error for AsmError {}

/// Assembler options.
#[derive(Clone, Debug)]
pub struct Options {
    /// Address of the first section.
    pub base: u64,
    /// Use compressed encodings where possible.
    pub compress: bool,
    /// Extra directories searched by `.include`.
    pub include_dirs: Vec<PathBuf>,
    /// Entry symbol (default `_start`, falling back to the start of `.text`).
    pub entry: Option<String>,
    /// Alignment of each output section start.
    pub section_align: u64,
    /// Symbols defined before the source is read (`-D NAME=VALUE`).
    pub defines: Vec<(String, i64)>,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            base: 0x8000_0000,
            compress: false,
            include_dirs: Vec::new(),
            entry: None,
            section_align: 0x1000,
            defines: Vec::new(),
        }
    }
}

fn preprocessor<'a>(loader: &'a dyn Loader, opts: &Options) -> source::Preprocessor<'a> {
    let mut pp = source::Preprocessor::new(loader, opts.include_dirs.clone());
    let loc = source::Loc { file: "<command line>".into(), line: 0 };
    for (name, value) in &opts.defines {
        pp.define(name, *value);
        pp.out.push(source::Line { text: format!(".equ {name}, {value}"), loc: loc.clone() });
    }
    pp
}

/// Parse a `NAME=VALUE` or `NAME` (value 1) definition.
pub fn parse_define(s: &str) -> Result<(String, i64), String> {
    let (name, value) = match s.split_once('=') {
        Some((n, v)) => (n, v),
        None => (s, "1"),
    };
    let ok_name = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.');
    if !ok_name || name.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("bad symbol name in `-D {s}`"));
    }
    let toks = expr::lex(value)?;
    let local = |_: u32, _: bool| -> Result<String, String> { Err("local labels are not allowed here".into()) };
    let mut p = expr::ExprParser { toks: &toks, pos: 0, local: &local };
    let e = p.parse()?;
    let syms = std::collections::HashMap::new();
    let hi = std::collections::HashMap::new();
    let v = expr::eval(&e, &expr::EvalCtx { syms: &syms, dot: 0, lenient: false, pcrel_hi: &hi })?;
    Ok((name.to_string(), v))
}

/// Assemble a file through `loader`.
pub fn assemble_with(path: &Path, loader: &dyn Loader, opts: &Options) -> Result<Output, Vec<AsmError>> {
    let mut pp = preprocessor(loader, opts);
    pp.file(path, None);
    if !pp.errors.is_empty() {
        return Err(pp.errors);
    }
    asm::assemble_lines(&pp.out, opts)
}

/// Assemble a file from disk.
pub fn assemble_file(path: &Path, opts: &Options) -> Result<Output, Vec<AsmError>> {
    assemble_with(path, &FsLoader, opts)
}

/// Assemble source text. `.include` reads from the file system relative
/// to the directory part of `name`.
pub fn assemble_str(name: &str, text: &str, opts: &Options) -> Result<Output, Vec<AsmError>> {
    let mut pp = preprocessor(&FsLoader, opts);
    pp.text(name, text);
    if !pp.errors.is_empty() {
        return Err(pp.errors);
    }
    asm::assemble_lines(&pp.out, opts)
}

impl Output {
    /// Serialized ELF file.
    pub fn elf_bytes(&self) -> Vec<u8> {
        self.image.write()
    }

    /// Flat binary from the lowest section address to the end of the last
    /// section with contents (`.bss` is not included).
    pub fn flat_binary(&self) -> Vec<u8> {
        let secs: Vec<_> = self.image.sections.iter().filter(|s| !s.nobits && s.size > 0).collect();
        let Some(start) = secs.iter().map(|s| s.addr).min() else {
            return Vec::new();
        };
        let end = secs.iter().map(|s| s.addr + s.size).max().unwrap();
        let mut out = vec![0u8; (end - start) as usize];
        for s in secs {
            let o = (s.addr - start) as usize;
            out[o..o + s.data.len()].copy_from_slice(&s.data);
        }
        out
    }

    /// Render a listing: address, bytes and the source line for every
    /// statement that produced output. `read` returns a file's text.
    pub fn render_listing(&self, read: &mut dyn FnMut(&str) -> Option<String>) -> String {
        let mut files: std::collections::HashMap<String, Option<Vec<String>>> = Default::default();
        let mut out = String::new();
        let mut labels: Vec<(u64, &str)> =
            self.symbols.iter().filter(|s| !s.0.starts_with(".L")).map(|(n, v)| (*v, n.as_str())).collect();
        labels.sort();
        let mut li = 0;
        for e in &self.listing {
            while li < labels.len() && labels[li].0 < e.addr {
                li += 1;
            }
            while li < labels.len() && labels[li].0 == e.addr {
                out.push_str(&format!("{:016x} <{}>:\n", e.addr, labels[li].1));
                li += 1;
            }
            let text = files
                .entry(e.file.clone())
                .or_insert_with(|| read(&e.file).map(|t| t.lines().map(str::to_string).collect()))
                .as_ref()
                .and_then(|lines| lines.get(e.line.wrapping_sub(1) as usize).cloned())
                .unwrap_or_default();
            let shown: Vec<String> = e.bytes.iter().take(8).map(|b| format!("{b:02x}")).collect();
            let mut hex = shown.join(" ");
            if e.bytes.len() > 8 {
                hex.push_str(" ..");
            } else if e.bytes.is_empty() {
                hex = format!("({} bytes)", e.size);
            }
            out.push_str(&format!("{:08x}  {:<26} {:>5}  {}\n", e.addr, hex, e.line, text.trim_end()));
        }
        out
    }

    /// Value of a symbol.
    pub fn symbol(&self, name: &str) -> Option<u64> {
        self.symbols.iter().find(|s| s.0 == name).map(|s| s.1)
    }
}
