//! A GNU-style RISC-V assembler producing ELF64 executables.
//!
//! ```
//! let out = lathe_asm::assemble_str("t.s", "_start: li a0, 42\n ret\n", &Default::default()).unwrap();
//! assert_eq!(out.image.entry, 0x8000_0000);
//! ```

mod asm;
pub mod expr;
pub mod source;

pub use asm::{li_seq, Output};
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
}

impl Default for Options {
    fn default() -> Self {
        Options { base: 0x8000_0000, compress: false, include_dirs: Vec::new(), entry: None, section_align: 0x1000 }
    }
}

/// Assemble a file through `loader`.
pub fn assemble_with(path: &Path, loader: &dyn Loader, opts: &Options) -> Result<Output, Vec<AsmError>> {
    let mut pp = source::Preprocessor::new(loader, opts.include_dirs.clone());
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
    let mut pp = source::Preprocessor::new(&FsLoader, opts.include_dirs.clone());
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

    /// Value of a symbol.
    pub fn symbol(&self, name: &str) -> Option<u64> {
        self.symbols.iter().find(|s| s.0 == name).map(|s| s.1)
    }
}
