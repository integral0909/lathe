//! Statement parsing, layout and code generation.

use crate::expr::{display_sym, eval, hi20, lex, sext12, EvalCtx, Expr, ExprParser, Reloc, Tok};
use crate::source::{split_labels, Line, Loc};
use crate::{AsmError, Options};
use lathe_elf as elf;
use lathe_isa::{compress, encode32, parse_csr, parse_reg, Fmt, Inst, Op};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

/// What an instruction statement asks for, before addresses are known.
#[derive(Clone, Debug)]
enum InstKind {
    /// A machine instruction. `imm` is the immediate, branch/jump target
    /// address, 20-bit upper field or CSR number depending on the format.
    Real {
        op: Op,
        rd: u8,
        rs1: u8,
        rs2: u8,
        imm: Expr,
    },
    Li {
        rd: u8,
        val: Expr,
    },
    La {
        rd: u8,
        sym: Expr,
    },
    Call {
        sym: Expr,
        tail: bool,
    },
    LoadSym {
        op: Op,
        rd: u8,
        sym: Expr,
    },
    StoreSym {
        op: Op,
        rs2: u8,
        sym: Expr,
        tmp: u8,
    },
}

#[derive(Clone, Debug)]
struct AsmInst {
    kind: InstKind,
    /// Compression allowed (`.option rvc` or the `compress` option).
    rvc: bool,
    /// Written with an explicit `c.` mnemonic.
    force_c: bool,
}

#[derive(Clone, Debug)]
enum ItemKind {
    Label(String),
    Equ(String, Expr),
    Inst(Box<AsmInst>),
    Data { width: u8, values: Vec<Expr> },
    Bytes(Vec<u8>),
    Space { len: i64, fill: u8 },
    Align { align: u64, fill: Option<u8> },
}

#[derive(Clone, Debug)]
struct Item {
    loc: Loc,
    kind: ItemKind,
    /// Bytes allotted to an instruction; only grows between passes.
    size: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Text,
    Rodata,
    Data,
    Other,
    Bss,
}

struct Section {
    name: String,
    group: Group,
    flags: u64,
    nobits: bool,
    align: u64,
    items: Vec<Item>,
    base: u64,
}

/// One machine instruction produced by expanding a statement.
struct Piece {
    inst: Inst,
    may_compress: bool,
}

/// Result of assembling.
pub struct Output {
    pub image: elf::Image,
    /// Symbol table (name, value) including locals, for listings.
    pub symbols: Vec<(String, u64)>,
    /// What each source statement produced, in address order per section.
    pub listing: Vec<ListEntry>,
}

/// One line of an assembly listing.
#[derive(Clone, Debug)]
pub struct ListEntry {
    pub addr: u64,
    /// Bytes produced (empty for `.bss`).
    pub bytes: Vec<u8>,
    /// Size in memory (differs from `bytes.len()` in `.bss`).
    pub size: u64,
    pub file: String,
    pub line: u32,
}

fn canonical(name: &str) -> (String, Group, u64, bool) {
    let starts = |p: &str| name == p || name.starts_with(&format!("{p}."));
    if starts(".text") {
        (".text".into(), Group::Text, elf::SHF_ALLOC | elf::SHF_EXECINSTR, false)
    } else if starts(".rodata") || starts(".srodata") {
        (".rodata".into(), Group::Rodata, elf::SHF_ALLOC, false)
    } else if starts(".data") || starts(".sdata") {
        (".data".into(), Group::Data, elf::SHF_ALLOC | elf::SHF_WRITE, false)
    } else if starts(".bss") || starts(".sbss") {
        (".bss".into(), Group::Bss, elf::SHF_ALLOC | elf::SHF_WRITE, true)
    } else {
        (name.into(), Group::Other, elf::SHF_ALLOC | elf::SHF_WRITE, false)
    }
}

/// Integer sequence for `li`, following the usual LUI/ADDIW/SLLI/ADDI scheme.
pub fn li_seq(rd: u8, v: i64) -> Vec<Inst> {
    fn gen(rd: u8, v: i64, out: &mut Vec<Inst>) {
        if v == v as i32 as i64 {
            let lo = sext12(v);
            let hi = hi20(v);
            if hi != 0 {
                out.push(Inst::new(Op::Lui, rd, 0, 0, ((hi << 12) as i32) as i64));
                if lo != 0 {
                    out.push(Inst::new(Op::Addiw, rd, rd, 0, lo));
                }
            } else {
                out.push(Inst::new(Op::Addi, rd, 0, 0, lo));
            }
            return;
        }
        let lo = sext12(v);
        let hi52 = (v as u64).wrapping_add(0x800) >> 12;
        let shift = 12 + hi52.trailing_zeros();
        let width = 64 - shift;
        let hi = (((hi52 >> (shift - 12)) << (64 - width)) as i64) >> (64 - width);
        gen(rd, hi, out);
        out.push(Inst::new(Op::Slli, rd, rd, 0, shift as i64));
        if lo != 0 {
            out.push(Inst::new(Op::Addi, rd, rd, 0, lo));
        }
    }
    let mut out = Vec::new();
    gen(rd, v, &mut out);
    out
}

/// Split operands at top-level commas.
fn split_operands(toks: &[Tok]) -> Vec<&[Tok]> {
    if toks.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut start = 0;
    for (i, t) in toks.iter().enumerate() {
        match t {
            Tok::Punct("(") => depth += 1,
            Tok::Punct(")") => depth -= 1,
            Tok::Punct(",") if depth == 0 => {
                out.push(&toks[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&toks[start..]);
    out
}

fn show(toks: &[Tok]) -> String {
    let mut s = String::new();
    for t in toks {
        match t {
            Tok::Ident(i) => s.push_str(i),
            Tok::Num(n) => s.push_str(&n.to_string()),
            Tok::Str(b) => s.push_str(&format!("{:?}", String::from_utf8_lossy(b))),
            Tok::LocalRef(n, f) => s.push_str(&format!("{n}{}", if *f { 'f' } else { 'b' })),
            Tok::Punct(p) => s.push_str(p),
        }
    }
    s
}

struct Parser {
    sections: Vec<Section>,
    cur: usize,
    rvc: bool,
    rvc_stack: Vec<bool>,
    globals: HashSet<String>,
    defined: HashSet<String>,
    local_counts: RefCell<HashMap<u32, u32>>,
    /// `.equ` symbols whose values were constant when defined.
    consts: HashMap<String, i64>,
    errors: Vec<AsmError>,
}

type R<T> = Result<T, String>;

impl Parser {
    fn new(opts: &Options) -> Parser {
        let mut p = Parser {
            sections: Vec::new(),
            cur: 0,
            rvc: opts.compress,
            rvc_stack: Vec::new(),
            globals: HashSet::new(),
            defined: HashSet::new(),
            local_counts: RefCell::new(HashMap::new()),
            consts: HashMap::new(),
            errors: Vec::new(),
        };
        p.switch(".text", None);
        p
    }

    fn switch(&mut self, name: &str, flags: Option<&str>) {
        let (cname, group, mut fl, mut nobits) = canonical(name);
        if let Some(f) = flags {
            if group == Group::Other {
                fl = 0;
                for c in f.chars() {
                    match c {
                        'a' => fl |= elf::SHF_ALLOC,
                        'w' => fl |= elf::SHF_WRITE,
                        'x' => fl |= elf::SHF_EXECINSTR,
                        _ => {}
                    }
                }
                fl |= elf::SHF_ALLOC;
                nobits = false;
            }
        }
        if let Some(i) = self.sections.iter().position(|s| s.name == cname) {
            self.cur = i;
            return;
        }
        self.sections.push(Section { name: cname, group, flags: fl, nobits, align: 4, items: Vec::new(), base: 0 });
        self.cur = self.sections.len() - 1;
    }

    fn push(&mut self, loc: &Loc, kind: ItemKind) {
        self.sections[self.cur].items.push(Item { loc: loc.clone(), kind, size: 0 });
    }

    /// Evaluate an expression that must be known while parsing: numbers and
    /// `.equ` symbols defined earlier with constant values.
    fn const_value(&self, e: &Expr) -> R<i64> {
        let hi = HashMap::new();
        eval(e, &EvalCtx { syms: &self.consts, dot: 0, lenient: false, pcrel_hi: &hi })
            .map_err(|e| format!("{e} (a constant is required)"))
    }

    fn local_name(&self, n: u32, fwd: bool) -> R<String> {
        let counts = self.local_counts.borrow();
        let c = counts.get(&n).copied().unwrap_or(0);
        if fwd {
            Ok(format!("{n}\u{2}{c}"))
        } else if c == 0 {
            Err(format!("no earlier definition of local label {n}"))
        } else {
            Ok(format!("{n}\u{2}{}", c - 1))
        }
    }

    fn expr(&self, toks: &[Tok]) -> R<Expr> {
        if toks.is_empty() {
            return Err("missing operand".into());
        }
        let local = |n: u32, f: bool| self.local_name(n, f);
        let mut p = ExprParser { toks, pos: 0, local: &local };
        let e = p.parse()?;
        if !p.at_end() {
            return Err(format!("junk after expression in `{}`", show(toks)));
        }
        Ok(e)
    }

    fn reg(&self, toks: &[Tok]) -> R<u8> {
        match toks {
            [Tok::Ident(s)] => parse_reg(s).ok_or_else(|| format!("expected a register, found `{s}`")),
            _ => Err(format!("expected a register, found `{}`", show(toks))),
        }
    }

    /// `offset(reg)`, `(reg)` or just `offset` with no register (returns None).
    fn mem(&self, toks: &[Tok]) -> R<Option<(Expr, u8)>> {
        let n = toks.len();
        if n >= 3 && toks[n - 1] == Tok::Punct(")") && toks[n - 3] == Tok::Punct("(") {
            if let Tok::Ident(r) = &toks[n - 2] {
                if let Some(r) = parse_reg(r) {
                    let off = if n == 3 { Expr::Num(0) } else { self.expr(&toks[..n - 3])? };
                    return Ok(Some((off, r)));
                }
            }
        }
        Ok(None)
    }

    fn csr(&self, toks: &[Tok]) -> R<Expr> {
        if let [Tok::Ident(s)] = toks {
            if let Some(n) = parse_csr(s) {
                return Ok(Expr::Num(n as i64));
            }
            if parse_reg(s).is_some() {
                return Err(format!("expected a CSR, found register `{s}`"));
            }
        }
        self.expr(toks)
    }

    fn fence_set(&self, toks: &[Tok]) -> R<i64> {
        match toks {
            [Tok::Ident(s)] => {
                let mut v = 0;
                for c in s.chars() {
                    v |= match c {
                        'i' => 8,
                        'o' => 4,
                        'r' => 2,
                        'w' => 1,
                        _ => return Err(format!("bad fence set `{s}`")),
                    };
                }
                Ok(v)
            }
            [Tok::Num(n)] if (0..16).contains(n) => Ok(*n),
            _ => Err(format!("bad fence set `{}`", show(toks))),
        }
    }

    fn statement(&mut self, line: &Line) {
        let (labels, rest) = split_labels(&line.text);
        for l in labels {
            let name = if l.bytes().all(|b| b.is_ascii_digit()) {
                let n: u32 = match l.parse() {
                    Ok(n) => n,
                    Err(_) => {
                        self.error(&line.loc, format!("bad local label `{l}`"));
                        continue;
                    }
                };
                let mut counts = self.local_counts.borrow_mut();
                let c = counts.entry(n).or_insert(0);
                let name = format!("{n}\u{2}{c}");
                *c += 1;
                name
            } else {
                l
            };
            if !self.defined.insert(name.clone()) {
                self.error(&line.loc, format!("symbol `{}` is already defined", display_sym(&name)));
                continue;
            }
            self.push(&line.loc, ItemKind::Label(name));
        }
        if rest.is_empty() {
            return;
        }
        let (mnem, args) = match rest.find(|c: char| c.is_whitespace()) {
            Some(i) => (&rest[..i], rest[i..].trim()),
            None => (rest, ""),
        };
        let mnem = mnem.to_ascii_lowercase();
        let res = if mnem.starts_with('.') && !mnem.starts_with(".insn") {
            self.directive(&mnem, args, &line.loc)
        } else {
            self.instruction(&mnem, args, &line.loc)
        };
        if let Err(e) = res {
            self.error(&line.loc, e);
        }
    }

    fn error(&mut self, loc: &Loc, msg: String) {
        self.errors.push(AsmError { file: loc.file.to_string(), line: loc.line, msg });
    }

    fn directive(&mut self, d: &str, args: &str, loc: &Loc) -> R<()> {
        let toks = lex(args)?;
        let ops = split_operands(&toks);
        let in_text = self.sections[self.cur].group == Group::Text;
        match d {
            ".text" | ".data" | ".bss" | ".rodata" => self.switch(d, None),
            ".section" => {
                let name = match ops.first() {
                    Some([Tok::Ident(n)]) => n.clone(),
                    Some([Tok::Str(s)]) => String::from_utf8_lossy(s).into_owned(),
                    _ => return Err(".section needs a name".into()),
                };
                let flags = match ops.get(1) {
                    Some([Tok::Str(s)]) => Some(String::from_utf8_lossy(s).into_owned()),
                    _ => None,
                };
                self.switch(&name, flags.as_deref());
            }
            ".globl" | ".global" => {
                for o in &ops {
                    match o {
                        [Tok::Ident(n)] => {
                            self.globals.insert(n.clone());
                        }
                        _ => return Err(format!("{d} needs symbol names")),
                    }
                }
            }
            ".local" | ".type" | ".size" | ".file" | ".ident" | ".attribute" | ".weak" | ".hidden" => {}
            ".option" => match args.trim() {
                "rvc" => self.rvc = true,
                "norvc" => self.rvc = false,
                "push" => self.rvc_stack.push(self.rvc),
                "pop" => self.rvc = self.rvc_stack.pop().ok_or(".option pop without push")?,
                "relax" | "norelax" | "pic" | "nopic" => {}
                o => return Err(format!("unknown option `{o}`")),
            },
            ".equ" | ".set" | ".equiv" => {
                if ops.len() != 2 {
                    return Err(format!("{d} needs a name and a value"));
                }
                let name = match ops[0] {
                    [Tok::Ident(n)] => n.clone(),
                    _ => return Err(format!("{d} needs a symbol name")),
                };
                let e = self.expr(ops[1])?;
                if !self.defined.insert(name.clone()) {
                    return Err(format!("symbol `{name}` is already defined"));
                }
                if let Ok(v) = self.const_value(&e) {
                    self.consts.insert(name.clone(), v);
                }
                self.push(loc, ItemKind::Equ(name, e));
            }
            ".align" | ".p2align" | ".balign" => {
                let v = match ops.first() {
                    Some(o) => self.const_value(&self.expr(o)?)?,
                    None => return Err(format!("{d} needs an argument")),
                };
                let align = if d == ".balign" {
                    if v <= 0 || (v & (v - 1)) != 0 {
                        return Err(format!(".balign {v} is not a power of two"));
                    }
                    v as u64
                } else {
                    if !(0..=16).contains(&v) {
                        return Err(format!("{d} {v} out of range"));
                    }
                    1u64 << v
                };
                let fill = match ops.get(1) {
                    Some(o) => Some(self.const_value(&self.expr(o)?)? as u8),
                    None if in_text => None,
                    None => Some(0),
                };
                let s = &mut self.sections[self.cur];
                s.align = s.align.max(align);
                self.push(loc, ItemKind::Align { align, fill });
            }
            ".byte" | ".half" | ".short" | ".2byte" | ".word" | ".long" | ".4byte" | ".dword" | ".quad" | ".8byte" => {
                let width = match d {
                    ".byte" => 1,
                    ".half" | ".short" | ".2byte" => 2,
                    ".word" | ".long" | ".4byte" => 4,
                    _ => 8,
                };
                if ops.is_empty() {
                    return Err(format!("{d} needs values"));
                }
                let values = ops.iter().map(|o| self.expr(o)).collect::<R<Vec<_>>>()?;
                self.push(loc, ItemKind::Data { width, values });
            }
            ".ascii" | ".asciz" | ".string" => {
                let mut bytes = Vec::new();
                for o in &ops {
                    match o {
                        [Tok::Str(s)] => {
                            bytes.extend_from_slice(s);
                            if d != ".ascii" {
                                bytes.push(0);
                            }
                        }
                        _ => return Err(format!("{d} needs string literals")),
                    }
                }
                self.push(loc, ItemKind::Bytes(bytes));
            }
            ".space" | ".skip" | ".zero" => {
                let len = match ops.first() {
                    Some(o) => self.const_value(&self.expr(o)?)?,
                    None => return Err(format!("{d} needs a size")),
                };
                if !(0..=1 << 30).contains(&len) {
                    return Err(format!("{d} size {len} out of range"));
                }
                let fill = match ops.get(1) {
                    Some(o) => self.const_value(&self.expr(o)?)? as u8,
                    None => 0,
                };
                self.push(loc, ItemKind::Space { len, fill });
            }
            ".insn" => return Err(".insn is not supported".into()),
            _ => return Err(format!("unknown directive `{d}`")),
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn real(&mut self, loc: &Loc, op: Op, rd: u8, rs1: u8, rs2: u8, imm: Expr, force_c: bool) {
        let rvc = self.rvc || force_c;
        self.push(
            loc,
            ItemKind::Inst(Box::new(AsmInst { kind: InstKind::Real { op, rd, rs1, rs2, imm }, rvc, force_c })),
        );
    }

    fn pseudo(&mut self, loc: &Loc, kind: InstKind) {
        let rvc = self.rvc;
        self.push(loc, ItemKind::Inst(Box::new(AsmInst { kind, rvc, force_c: false })));
    }

    fn instruction(&mut self, mnem: &str, args: &str, loc: &Loc) -> R<()> {
        let toks = lex(args)?;
        let ops = split_operands(&toks);
        let n = ops.len();
        let want = |k: usize| -> R<()> {
            if n == k {
                Ok(())
            } else {
                Err(format!("`{mnem}` expects {k} operand{}, got {n}", if k == 1 { "" } else { "s" }))
            }
        };
        let z = Expr::Num(0);
        use Op::*;
        // Explicit compressed forms map onto their 32-bit equivalents.
        if let Some(c) = mnem.strip_prefix("c.") {
            return self.compressed(c, &ops, loc);
        }
        match mnem {
            "nop" => {
                want(0)?;
                self.real(loc, Addi, 0, 0, 0, z, false);
            }
            "unimp" => {
                want(0)?;
                self.real(loc, Csrrw, 0, 0, 0, Expr::Num(0xc00), false);
            }
            "li" => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let val = self.expr(ops[1])?;
                self.pseudo(loc, InstKind::Li { rd, val });
            }
            "la" | "lla" => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let sym = self.expr(ops[1])?;
                self.pseudo(loc, InstKind::La { rd, sym });
            }
            "call" | "tail" => {
                want(1)?;
                let sym = self.expr(ops[0])?;
                self.pseudo(loc, InstKind::Call { sym, tail: mnem == "tail" });
            }
            "mv" | "not" | "neg" | "negw" | "sext.w" | "zext.b" | "seqz" | "snez" | "sltz" | "sgtz" => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let rs = self.reg(ops[1])?;
                let (op, a, b, imm) = match mnem {
                    "mv" => (Addi, rs, 0, 0),
                    "not" => (Xori, rs, 0, -1),
                    "neg" => (Sub, 0, rs, 0),
                    "negw" => (Subw, 0, rs, 0),
                    "sext.w" => (Addiw, rs, 0, 0),
                    "zext.b" => (Andi, rs, 0, 255),
                    "seqz" => (Sltiu, rs, 0, 1),
                    "snez" => (Sltu, 0, rs, 0),
                    "sltz" => (Slt, rs, 0, 0),
                    _ => (Slt, 0, rs, 0),
                };
                self.real(loc, op, rd, a, b, Expr::Num(imm), false);
            }
            "beqz" | "bnez" | "blez" | "bgez" | "bltz" | "bgtz" => {
                want(2)?;
                let rs = self.reg(ops[0])?;
                let t = self.expr(ops[1])?;
                let (op, a, b) = match mnem {
                    "beqz" => (Beq, rs, 0),
                    "bnez" => (Bne, rs, 0),
                    "blez" => (Bge, 0, rs),
                    "bgez" => (Bge, rs, 0),
                    "bltz" => (Blt, rs, 0),
                    _ => (Blt, 0, rs),
                };
                self.real(loc, op, 0, a, b, t, false);
            }
            "bgt" | "ble" | "bgtu" | "bleu" => {
                want(3)?;
                let a = self.reg(ops[0])?;
                let b = self.reg(ops[1])?;
                let t = self.expr(ops[2])?;
                let op = match mnem {
                    "bgt" => Blt,
                    "ble" => Bge,
                    "bgtu" => Bltu,
                    _ => Bgeu,
                };
                self.real(loc, op, 0, b, a, t, false);
            }
            "j" => {
                want(1)?;
                let t = self.expr(ops[0])?;
                self.real(loc, Jal, 0, 0, 0, t, false);
            }
            "jal" if n == 1 => {
                let t = self.expr(ops[0])?;
                self.real(loc, Jal, 1, 0, 0, t, false);
            }
            "jr" => {
                want(1)?;
                let rs = self.reg(ops[0])?;
                self.real(loc, Jalr, 0, rs, 0, z, false);
            }
            "jalr" if n == 1 => {
                let rs = self.reg(ops[0])?;
                self.real(loc, Jalr, 1, rs, 0, z, false);
            }
            "ret" => {
                want(0)?;
                self.real(loc, Jalr, 0, 1, 0, z, false);
            }
            "csrr" => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let c = self.csr(ops[1])?;
                self.real(loc, Csrrs, rd, 0, 0, c, false);
            }
            "rdcycle" | "rdtime" | "rdinstret" => {
                want(1)?;
                let rd = self.reg(ops[0])?;
                let c = match mnem {
                    "rdcycle" => 0xc00,
                    "rdtime" => 0xc01,
                    _ => 0xc02,
                };
                self.real(loc, Csrrs, rd, 0, 0, Expr::Num(c), false);
            }
            "csrw" | "csrs" | "csrc" => {
                want(2)?;
                let c = self.csr(ops[0])?;
                let rs = self.reg(ops[1])?;
                let op = match mnem {
                    "csrw" => Csrrw,
                    "csrs" => Csrrs,
                    _ => Csrrc,
                };
                self.real(loc, op, 0, rs, 0, c, false);
            }
            "csrwi" | "csrsi" | "csrci" => {
                want(2)?;
                let c = self.csr(ops[0])?;
                let v = self.const_value(&self.expr(ops[1])?)?;
                if !(0..32).contains(&v) {
                    return Err(format!("CSR immediate {v} out of range [0, 31]"));
                }
                let op = match mnem {
                    "csrwi" => Csrrwi,
                    "csrsi" => Csrrsi,
                    _ => Csrrci,
                };
                self.real(loc, op, 0, v as u8, 0, c, false);
            }
            "fence" if n == 0 => self.real(loc, Fence, 0, 0, 0, Expr::Num(0xff), false),
            "sfence.vma" if n < 2 => {
                let rs1 = if n == 1 { self.reg(ops[0])? } else { 0 };
                self.real(loc, SfenceVma, 0, rs1, 0, z, false);
            }
            _ => return self.base_instruction(mnem, &ops, loc),
        }
        Ok(())
    }

    fn base_instruction(&mut self, mnem: &str, ops: &[&[Tok]], loc: &Loc) -> R<()> {
        let (base, aqrl) = if let Some(b) = mnem.strip_suffix(".aqrl") {
            (b, 3)
        } else if let Some(b) = mnem.strip_suffix(".aq") {
            (b, 2)
        } else if let Some(b) = mnem.strip_suffix(".rl") {
            (b, 1)
        } else {
            (mnem, 0)
        };
        let op = Op::from_name(base).ok_or_else(|| format!("unknown instruction `{mnem}`"))?;
        let fmt = op.fmt();
        if aqrl != 0 && !matches!(fmt, Fmt::Amo | Fmt::Lr) {
            return Err(format!("unknown instruction `{mnem}`"));
        }
        let n = ops.len();
        let want = |k: usize| -> R<()> {
            if n == k {
                Ok(())
            } else {
                Err(format!("`{mnem}` expects {k} operand{}, got {n}", if k == 1 { "" } else { "s" }))
            }
        };
        match fmt {
            Fmt::R => {
                want(3)?;
                let (rd, a, b) = (self.reg(ops[0])?, self.reg(ops[1])?, self.reg(ops[2])?);
                self.real(loc, op, rd, a, b, Expr::Num(0), false);
            }
            Fmt::I | Fmt::Shift32 | Fmt::Shift64 => {
                want(3)?;
                let (rd, a) = (self.reg(ops[0])?, self.reg(ops[1])?);
                let imm = self.expr(ops[2])?;
                self.real(loc, op, rd, a, 0, imm, false);
            }
            Fmt::Load => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                match self.mem(ops[1])? {
                    Some((off, rs1)) => self.real(loc, op, rd, rs1, 0, off, false),
                    None => {
                        let sym = self.expr(ops[1])?;
                        self.pseudo(loc, InstKind::LoadSym { op, rd, sym });
                    }
                }
            }
            Fmt::Store => {
                if n == 3 {
                    let rs2 = self.reg(ops[0])?;
                    let sym = self.expr(ops[1])?;
                    let tmp = self.reg(ops[2])?;
                    self.pseudo(loc, InstKind::StoreSym { op, rs2, sym, tmp });
                    return Ok(());
                }
                want(2)?;
                let rs2 = self.reg(ops[0])?;
                let (off, rs1) = self.mem(ops[1])?.ok_or_else(|| {
                    format!("`{mnem}` needs a memory operand like `0(a0)`, or a symbol and a temporary register")
                })?;
                self.real(loc, op, 0, rs1, rs2, off, false);
            }
            Fmt::Branch => {
                want(3)?;
                let (a, b) = (self.reg(ops[0])?, self.reg(ops[1])?);
                let t = self.expr(ops[2])?;
                self.real(loc, op, 0, a, b, t, false);
            }
            Fmt::U => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let imm = self.expr(ops[1])?;
                self.real(loc, op, rd, 0, 0, imm, false);
            }
            Fmt::J => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let t = self.expr(ops[1])?;
                self.real(loc, op, rd, 0, 0, t, false);
            }
            Fmt::Jalr => {
                let rd = self.reg(ops.first().ok_or("`jalr` needs operands")?)?;
                match n {
                    2 => match self.mem(ops[1])? {
                        Some((off, rs1)) => self.real(loc, op, rd, rs1, 0, off, false),
                        None => {
                            let rs1 = self.reg(ops[1])?;
                            self.real(loc, op, rd, rs1, 0, Expr::Num(0), false);
                        }
                    },
                    3 => {
                        let rs1 = self.reg(ops[1])?;
                        let off = self.expr(ops[2])?;
                        self.real(loc, op, rd, rs1, 0, off, false);
                    }
                    _ => return Err(format!("`jalr` expects 1 to 3 operands, got {n}")),
                }
            }
            Fmt::Csr => {
                want(3)?;
                let rd = self.reg(ops[0])?;
                let c = self.csr(ops[1])?;
                let rs1 = self.reg(ops[2])?;
                self.real(loc, op, rd, rs1, 0, c, false);
            }
            Fmt::CsrI => {
                want(3)?;
                let rd = self.reg(ops[0])?;
                let c = self.csr(ops[1])?;
                let v = self.const_value(&self.expr(ops[2])?)?;
                if !(0..32).contains(&v) {
                    return Err(format!("CSR immediate {v} out of range [0, 31]"));
                }
                self.real(loc, op, rd, v as u8, 0, c, false);
            }
            Fmt::Amo => {
                want(3)?;
                let rd = self.reg(ops[0])?;
                let rs2 = self.reg(ops[1])?;
                let (off, rs1) = self.mem(ops[2])?.ok_or("atomic needs an address operand like `(a0)`")?;
                if off != Expr::Num(0) {
                    return Err("atomic address offset must be 0".into());
                }
                self.real(loc, op, rd, rs1, rs2, Expr::Num(aqrl), false);
            }
            Fmt::Lr => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let (off, rs1) = self.mem(ops[1])?.ok_or("lr needs an address operand like `(a0)`")?;
                if off != Expr::Num(0) {
                    return Err("atomic address offset must be 0".into());
                }
                self.real(loc, op, rd, rs1, 0, Expr::Num(aqrl), false);
            }
            Fmt::None => {
                want(0)?;
                self.real(loc, op, 0, 0, 0, Expr::Num(0), false);
            }
            Fmt::Fence => {
                want(2)?;
                let p = self.fence_set(ops[0])?;
                let s = self.fence_set(ops[1])?;
                self.real(loc, op, 0, 0, 0, Expr::Num((p << 4) | s), false);
            }
            Fmt::SfenceVma => {
                want(2)?;
                let (a, b) = (self.reg(ops[0])?, self.reg(ops[1])?);
                self.real(loc, op, 0, a, b, Expr::Num(0), false);
            }
        }
        Ok(())
    }

    /// Explicit `c.` mnemonics.
    fn compressed(&mut self, c: &str, ops: &[&[Tok]], loc: &Loc) -> R<()> {
        use Op::*;
        let n = ops.len();
        let want = |k: usize| -> R<()> {
            if n == k {
                Ok(())
            } else {
                Err(format!("`c.{c}` expects {k} operand{}, got {n}", if k == 1 { "" } else { "s" }))
            }
        };
        let z = Expr::Num(0);
        match c {
            "nop" => {
                want(0)?;
                self.real(loc, Addi, 0, 0, 0, z, true);
            }
            "ebreak" => {
                want(0)?;
                self.real(loc, Ebreak, 0, 0, 0, z, true);
            }
            "addi" | "addiw" | "slli" | "srli" | "srai" | "andi" => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let imm = self.expr(ops[1])?;
                let op = Op::from_name(c).unwrap();
                self.real(loc, op, rd, rd, 0, imm, true);
            }
            "li" => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let imm = self.expr(ops[1])?;
                self.real(loc, Addi, rd, 0, 0, imm, true);
            }
            "lui" => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let imm = self.expr(ops[1])?;
                self.real(loc, Lui, rd, 0, 0, imm, true);
            }
            "addi16sp" => {
                let imm = self.expr(ops.last().ok_or("`c.addi16sp` needs an immediate")?)?;
                self.real(loc, Addi, 2, 2, 0, imm, true);
            }
            "addi4spn" => {
                want(3)?;
                let rd = self.reg(ops[0])?;
                let imm = self.expr(ops[2])?;
                self.real(loc, Addi, rd, 2, 0, imm, true);
            }
            "mv" => {
                want(2)?;
                let (rd, rs) = (self.reg(ops[0])?, self.reg(ops[1])?);
                self.real(loc, Add, rd, 0, rs, z, true);
            }
            "add" | "sub" | "xor" | "or" | "and" | "subw" | "addw" => {
                want(2)?;
                let (rd, rs) = (self.reg(ops[0])?, self.reg(ops[1])?);
                self.real(loc, Op::from_name(c).unwrap(), rd, rd, rs, z, true);
            }
            "j" => {
                want(1)?;
                let t = self.expr(ops[0])?;
                self.real(loc, Jal, 0, 0, 0, t, true);
            }
            "jr" | "jalr" => {
                want(1)?;
                let rs = self.reg(ops[0])?;
                self.real(loc, Jalr, if c == "jr" { 0 } else { 1 }, rs, 0, z, true);
            }
            "beqz" | "bnez" => {
                want(2)?;
                let rs = self.reg(ops[0])?;
                let t = self.expr(ops[1])?;
                self.real(loc, if c == "beqz" { Beq } else { Bne }, 0, rs, 0, t, true);
            }
            "lw" | "ld" | "lwsp" | "ldsp" => {
                want(2)?;
                let rd = self.reg(ops[0])?;
                let (off, rs1) = self.mem(ops[1])?.ok_or("expected a memory operand")?;
                let op = if c.starts_with("lw") { Lw } else { Ld };
                self.real(loc, op, rd, rs1, 0, off, true);
            }
            "sw" | "sd" | "swsp" | "sdsp" => {
                want(2)?;
                let rs2 = self.reg(ops[0])?;
                let (off, rs1) = self.mem(ops[1])?.ok_or("expected a memory operand")?;
                let op = if c.starts_with("sw") { Sw } else { Sd };
                self.real(loc, op, 0, rs1, rs2, off, true);
            }
            _ => return Err(format!("unknown instruction `c.{c}`")),
        }
        Ok(())
    }
}

fn upper_field(v: i64) -> R<i64> {
    if !(-0x80000..=0xfffff).contains(&v) {
        return Err(format!("upper immediate {v:#x} out of range [0, 0xfffff]"));
    }
    Ok((((v & 0xfffff) << 12) as i32) as i64)
}

fn pcrel_parts(target: i64, pc: i64, lenient: bool) -> R<(i64, i64)> {
    let d = target.wrapping_sub(pc);
    if !lenient && d != d as i32 as i64 {
        return Err(format!("target {target:#x} is too far from {pc:#x} for a PC-relative pair"));
    }
    let lo = sext12(d);
    Ok(((((hi20(d)) << 12) as i32) as i64, lo))
}

impl AsmInst {
    fn expr(&self) -> &Expr {
        match &self.kind {
            InstKind::Real { imm, .. } => imm,
            InstKind::Li { val, .. } => val,
            InstKind::La { sym, .. }
            | InstKind::Call { sym, .. }
            | InstKind::LoadSym { sym, .. }
            | InstKind::StoreSym { sym, .. } => sym,
        }
    }

    /// Expand into machine instructions at `pc`. `allot` is the size
    /// reserved in earlier passes (0 while sizing).
    fn expand(&self, pc: i64, allot: u32, cx: &EvalCtx) -> R<Vec<Piece>> {
        let rvc = self.rvc;
        let p = |inst: Inst| Piece { inst, may_compress: rvc };
        let fixed = |inst: Inst| Piece { inst, may_compress: false };
        let ev = |e: &Expr| eval(e, cx);
        Ok(match &self.kind {
            InstKind::Real { op, rd, rs1, rs2, imm } => {
                let (op, rd, rs1, rs2) = (*op, *rd, *rs1, *rs2);
                match op.fmt() {
                    Fmt::Branch => {
                        let off = ev(imm)?.wrapping_sub(pc);
                        let near = (-4096..=4094).contains(&off);
                        if (near && allot < 8) || self.force_c {
                            vec![p(Inst::new(op, 0, rs1, rs2, off))]
                        } else {
                            let inv = match op {
                                Op::Beq => Op::Bne,
                                Op::Bne => Op::Beq,
                                Op::Blt => Op::Bge,
                                Op::Bge => Op::Blt,
                                Op::Bltu => Op::Bgeu,
                                _ => Op::Bltu,
                            };
                            vec![fixed(Inst::new(inv, 0, rs1, rs2, 8)), fixed(Inst::new(Op::Jal, 0, 0, 0, off - 4))]
                        }
                    }
                    Fmt::J => vec![p(Inst::new(op, rd, 0, 0, ev(imm)?.wrapping_sub(pc)))],
                    Fmt::U => {
                        let v = ev(imm)?;
                        let field = if cx.lenient { v & 0xfffff } else { v };
                        vec![p(Inst::new(op, rd, 0, 0, upper_field(field)?))]
                    }
                    _ => vec![p(Inst::new(op, rd, rs1, rs2, ev(imm)?))],
                }
            }
            InstKind::Li { rd, val } => li_seq(*rd, ev(val)?).into_iter().map(p).collect(),
            InstKind::La { rd, sym } => {
                let (hi, lo) = pcrel_parts(ev(sym)?, pc, cx.lenient)?;
                vec![fixed(Inst::new(Op::Auipc, *rd, 0, 0, hi)), p(Inst::new(Op::Addi, *rd, *rd, 0, lo))]
            }
            InstKind::Call { sym, tail } => {
                let (hi, lo) = pcrel_parts(ev(sym)?, pc, cx.lenient)?;
                let (t, link) = if *tail { (6, 0) } else { (1, 1) };
                vec![fixed(Inst::new(Op::Auipc, t, 0, 0, hi)), p(Inst::new(Op::Jalr, link, t, 0, lo))]
            }
            InstKind::LoadSym { op, rd, sym } => {
                let (hi, lo) = pcrel_parts(ev(sym)?, pc, cx.lenient)?;
                vec![fixed(Inst::new(Op::Auipc, *rd, 0, 0, hi)), p(Inst::new(*op, *rd, *rd, 0, lo))]
            }
            InstKind::StoreSym { op, rs2, sym, tmp } => {
                let (hi, lo) = pcrel_parts(ev(sym)?, pc, cx.lenient)?;
                vec![fixed(Inst::new(Op::Auipc, *tmp, 0, 0, hi)), p(Inst::new(*op, 0, *tmp, *rs2, lo))]
            }
        })
    }
}

fn piece_size(pc: &Piece) -> u32 {
    if pc.may_compress && compress(&pc.inst).is_some() {
        2
    } else {
        4
    }
}

/// Lay out and encode everything.
pub fn assemble_lines(lines: &[Line], opts: &Options) -> Result<Output, Vec<AsmError>> {
    let mut p = Parser::new(opts);
    for l in lines {
        p.statement(l);
    }
    if !p.errors.is_empty() {
        return Err(p.errors);
    }
    let Parser { mut sections, globals, .. } = p;
    // Output order: text, rodata, data, other, bss; stable within a group.
    sections.sort_by_key(|s| s.group);
    sections.retain(|s| !s.items.is_empty() || s.name == ".text");

    let mut syms: HashMap<String, i64> = HashMap::new();
    let mut pcrel_hi: HashMap<i64, Expr> = HashMap::new();
    let mut errors = Vec::new();
    let mut pass = 0;
    loop {
        pass += 1;
        let (changed, errs) = layout_pass(&mut sections, &mut syms, &mut pcrel_hi, opts, true);
        if !changed {
            break;
        }
        if pass > 200 {
            errors.extend(errs);
            errors.push(AsmError { file: String::new(), line: 0, msg: "layout did not converge".into() });
            return Err(errors);
        }
    }
    // Final pass with strict evaluation (sizes are stable at this point).
    let (_, errs) = layout_pass(&mut sections, &mut syms, &mut pcrel_hi, opts, false);
    if !errs.is_empty() {
        return Err(errs);
    }

    let mut out_sections = Vec::new();
    let mut rvc_used = false;
    let mut list = Vec::new();
    for s in &sections {
        let mut data = Vec::new();
        let mut size = 0u64;
        for item in &s.items {
            let pc = (s.base + size) as i64;
            let cx = EvalCtx { syms: &syms, dot: pc, lenient: false, pcrel_hi: &pcrel_hi };
            let start = size;
            let data_start = data.len();
            match &item.kind {
                ItemKind::Label(_) | ItemKind::Equ(..) => {}
                ItemKind::Inst(ai) => {
                    match emit_inst(ai, pc, item.size, &cx) {
                        Ok((bytes, c)) => {
                            rvc_used |= c;
                            data.extend_from_slice(&bytes);
                        }
                        Err(e) => {
                            errors.push(AsmError { file: item.loc.file.to_string(), line: item.loc.line, msg: e })
                        }
                    }
                    size += item.size as u64;
                }
                ItemKind::Data { width, values } => {
                    for v in values {
                        match eval(v, &cx).and_then(|x| check_width(x, *width)) {
                            Ok(x) => data.extend_from_slice(&x.to_le_bytes()[..*width as usize]),
                            Err(e) => {
                                errors.push(AsmError { file: item.loc.file.to_string(), line: item.loc.line, msg: e });
                                data.resize(data.len() + *width as usize, 0);
                            }
                        }
                        size += *width as u64;
                    }
                }
                ItemKind::Bytes(b) => {
                    data.extend_from_slice(b);
                    size += b.len() as u64;
                }
                ItemKind::Space { len, fill } => {
                    data.resize(data.len() + *len as usize, *fill);
                    size += *len as u64;
                }
                ItemKind::Align { align, fill } => {
                    let pad = pad_for(s.base + size, *align);
                    match fill {
                        Some(f) => data.resize(data.len() + pad as usize, *f),
                        None => fill_nops(&mut data, pad),
                    }
                    size += pad;
                }
            }
            if size != start {
                list.push(ListEntry {
                    addr: s.base + start,
                    bytes: if s.nobits { Vec::new() } else { data[data_start..].to_vec() },
                    size: size - start,
                    file: item.loc.file.to_string(),
                    line: item.loc.line,
                });
            }
            if s.nobits
                && size != start
                && !matches!(item.kind, ItemKind::Space { fill: 0, .. } | ItemKind::Align { .. })
            {
                errors.push(AsmError {
                    file: item.loc.file.to_string(),
                    line: item.loc.line,
                    msg: format!("only .space and .align may be used in {}", s.name),
                });
            }
        }
        out_sections.push(elf::OutSection {
            name: s.name.clone(),
            addr: s.base,
            data: if s.nobits { Vec::new() } else { data },
            size,
            nobits: s.nobits,
            flags: s.flags,
            align: s.align,
        });
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    // Symbols.
    let mut symbols = Vec::new();
    let mut listing = Vec::new();
    for (si, s) in sections.iter().enumerate() {
        for item in &s.items {
            let (name, is_label) = match &item.kind {
                ItemKind::Label(n) => (n, true),
                ItemKind::Equ(n, _) => (n, false),
                _ => continue,
            };
            let value = syms[name] as u64;
            if name.contains('\u{2}') {
                continue;
            }
            listing.push((name.clone(), value));
            if name.starts_with(".L") {
                continue;
            }
            let kind = if is_label && s.group == Group::Text {
                elf::STT_FUNC
            } else if is_label {
                elf::STT_OBJECT
            } else {
                elf::STT_NOTYPE
            };
            symbols.push(elf::OutSymbol {
                name: name.clone(),
                value,
                size: 0,
                global: globals.contains(name),
                kind,
                section: if is_label { Some(si) } else { None },
            });
        }
    }
    for g in &globals {
        if !syms.contains_key(g) {
            return Err(vec![AsmError {
                file: String::new(),
                line: 0,
                msg: format!("global symbol `{g}` is never defined"),
            }]);
        }
    }
    let entry_name = opts.entry.clone().unwrap_or_else(|| "_start".into());
    let entry = match syms.get(&entry_name) {
        Some(v) => *v as u64,
        None if opts.entry.is_some() => {
            return Err(vec![AsmError {
                file: String::new(),
                line: 0,
                msg: format!("entry symbol `{entry_name}` is not defined"),
            }]);
        }
        None => sections.iter().find(|s| s.name == ".text").map(|s| s.base).unwrap_or(opts.base),
    };
    Ok(Output {
        image: elf::Image {
            entry,
            flags: if rvc_used { elf::EF_RISCV_RVC } else { 0 },
            sections: out_sections,
            symbols,
        },
        symbols: listing,
        listing: list,
    })
}

fn check_width(x: i64, width: u8) -> R<i64> {
    if width < 8 {
        let bits = width as u32 * 8;
        let min = -(1i64 << (bits - 1));
        let max = (1i64 << bits) - 1;
        if x < min || x > max {
            return Err(format!("value {x} does not fit in {width} byte{}", if width == 1 { "" } else { "s" }));
        }
    }
    Ok(x)
}

fn pad_for(addr: u64, align: u64) -> u64 {
    (align - addr % align) % align
}

fn fill_nops(data: &mut Vec<u8>, mut pad: u64) {
    if pad % 2 == 1 {
        data.push(0);
        pad -= 1;
    }
    if pad % 4 == 2 {
        data.extend_from_slice(&0x0001u16.to_le_bytes());
        pad -= 2;
    }
    while pad > 0 {
        data.extend_from_slice(&0x0000_0013u32.to_le_bytes());
        pad -= 4;
    }
}

/// One layout pass. Returns whether anything changed, and errors seen.
fn layout_pass(
    sections: &mut [Section],
    syms: &mut HashMap<String, i64>,
    pcrel_hi: &mut HashMap<i64, Expr>,
    opts: &Options,
    lenient: bool,
) -> (bool, Vec<AsmError>) {
    let mut changed = false;
    let mut errors = Vec::new();
    let mut addr = opts.base;
    let old_syms = syms.clone();
    let mut new_hi = HashMap::new();
    for s in sections.iter_mut() {
        let align = s.align.max(opts.section_align).max(1);
        addr = addr.div_ceil(align) * align;
        if s.base != addr {
            s.base = addr;
            changed = true;
        }
        let mut off = 0u64;
        for item in s.items.iter_mut() {
            let pc = s.base + off;
            match &item.kind {
                ItemKind::Label(n) => {
                    syms.insert(n.clone(), pc as i64);
                }
                ItemKind::Equ(n, e) => {
                    let cx = EvalCtx { syms, dot: pc as i64, lenient, pcrel_hi };
                    match eval(e, &cx) {
                        Ok(v) => {
                            syms.insert(n.clone(), v);
                        }
                        Err(e) => {
                            errors.push(AsmError { file: item.loc.file.to_string(), line: item.loc.line, msg: e })
                        }
                    }
                }
                ItemKind::Inst(ai) => {
                    if let InstKind::Real { imm, .. } = &ai.kind {
                        if let Some((Reloc::PcrelHi, inner)) = imm.reloc() {
                            new_hi.insert(pc as i64, inner.clone());
                        }
                    }
                    let cx = EvalCtx { syms, dot: pc as i64, lenient: true, pcrel_hi };
                    // Symbols not seen yet (forward references in the first
                    // pass) must not force a pessimistic size.
                    let need = if !ai.expr().all_defined(syms) {
                        2
                    } else {
                        match ai.expand(pc as i64, 0, &cx) {
                            Ok(pieces) => pieces.iter().map(piece_size).sum(),
                            Err(_) => 4,
                        }
                    };
                    if need > item.size {
                        item.size = need;
                        changed = true;
                    }
                    off += item.size as u64;
                }
                ItemKind::Data { width, values } => off += *width as u64 * values.len() as u64,
                ItemKind::Bytes(b) => off += b.len() as u64,
                ItemKind::Space { len, .. } => off += *len as u64,
                ItemKind::Align { align, .. } => off += pad_for(pc, *align),
            }
        }
        addr = s.base + off;
    }
    if *syms != old_syms {
        changed = true;
    }
    if *pcrel_hi != new_hi {
        *pcrel_hi = new_hi;
        changed = true;
    }
    (changed, errors)
}

/// Encode one instruction statement into exactly `allot` bytes.
fn emit_inst(ai: &AsmInst, pc: i64, allot: u32, cx: &EvalCtx) -> R<(Vec<u8>, bool)> {
    let pieces = ai.expand(pc, allot, cx)?;
    let mut sizes: Vec<u32> = pieces.iter().map(piece_size).collect();
    if ai.force_c && sizes.iter().any(|&s| s != 2) {
        let what = lathe_isa::disasm(&pieces[0].inst, pc as u64, lathe_isa::Style { aliases: false });
        return Err(format!("`{what}` has no compressed form with these operands"));
    }
    // Use 32-bit forms if more room was reserved than needed.
    let mut total: u32 = sizes.iter().sum();
    for s in sizes.iter_mut() {
        if total + 2 > allot {
            break;
        }
        if *s == 2 {
            *s = 4;
            total += 2;
        }
    }
    let mut out = Vec::new();
    let mut used_c = false;
    for (piece, &sz) in pieces.iter().zip(&sizes) {
        if sz == 2 {
            out.extend_from_slice(&compress(&piece.inst).unwrap().to_le_bytes());
            used_c = true;
        } else {
            let w = encode32(&piece.inst).map_err(|e| {
                let what = lathe_isa::disasm(&piece.inst, pc as u64, lathe_isa::Style { aliases: false });
                format!("{e} in `{}`", what.split_whitespace().next().unwrap_or(&what))
            })?;
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
    if out.len() as u32 > allot {
        return Err(format!("internal error: instruction needs {} bytes but {} were reserved", out.len(), allot));
    }
    let pad = allot as u64 - out.len() as u64;
    if pad % 4 == 2 {
        used_c = true;
    }
    fill_nops(&mut out, pad);
    Ok((out, used_c))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_li(v: i64) -> i64 {
        let mut r = 0i64;
        for i in li_seq(5, v) {
            r = match i.op {
                Op::Lui => i.imm,
                Op::Addiw => (r.wrapping_add(i.imm) as i32) as i64,
                Op::Addi if i.rs1 == 0 => i.imm,
                Op::Addi => r.wrapping_add(i.imm),
                Op::Slli => r << i.imm,
                _ => panic!(),
            };
            encode32(&i).unwrap();
        }
        r
    }

    #[test]
    fn li_sequences() {
        let vals = [
            0,
            1,
            -1,
            2047,
            2048,
            -2048,
            -2049,
            0x7fff_ffff,
            -0x8000_0000,
            0x8000_0000,
            0xffff_ffff,
            0x1234_5678_9abc_def0,
            i64::MAX,
            i64::MIN,
            0x7fff_f800,
            0x8000_0800,
            -0x1234_5678_9abc,
            0x0000_0001_0000_0000,
        ];
        for v in vals {
            assert_eq!(run_li(v), v, "{v:#x}");
            assert!(li_seq(5, v).len() <= 8);
        }
        let mut s = 0x9e37_79b9_7f4a_7c15u64;
        for _ in 0..20000 {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            let v = s as i64 >> (s % 60);
            assert_eq!(run_li(v), v, "{v:#x}");
        }
    }
}
