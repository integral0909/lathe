//! Minimal ELF64 little-endian reader and writer for RISC-V executables.
//!
//! The writer produces `ET_EXEC` files with one `PT_LOAD` segment per
//! allocated section, a symbol table and section headers. The reader
//! extracts what a loader or a disassembler needs.

use std::fmt;

pub const EM_RISCV: u16 = 243;
pub const ET_EXEC: u16 = 2;
pub const PT_LOAD: u32 = 1;
pub const EF_RISCV_RVC: u32 = 1;

pub const SHT_PROGBITS: u32 = 1;
pub const SHT_SYMTAB: u32 = 2;
pub const SHT_STRTAB: u32 = 3;
pub const SHT_NOBITS: u32 = 8;

pub const SHF_WRITE: u64 = 1;
pub const SHF_ALLOC: u64 = 2;
pub const SHF_EXECINSTR: u64 = 4;

pub const PF_X: u32 = 1;
pub const PF_W: u32 = 2;
pub const PF_R: u32 = 4;

pub const STB_LOCAL: u8 = 0;
pub const STB_GLOBAL: u8 = 1;
pub const STT_NOTYPE: u8 = 0;
pub const STT_OBJECT: u8 = 1;
pub const STT_FUNC: u8 = 2;

const PAGE: u64 = 0x1000;

/// A section to write.
#[derive(Clone, Debug)]
pub struct OutSection {
    pub name: String,
    pub addr: u64,
    /// Contents. Ignored for `nobits` sections.
    pub data: Vec<u8>,
    /// Size in memory (used for `nobits`; for others equals `data.len()`).
    pub size: u64,
    pub nobits: bool,
    pub flags: u64,
    pub align: u64,
}

/// A symbol to write.
#[derive(Clone, Debug)]
pub struct OutSymbol {
    pub name: String,
    pub value: u64,
    pub size: u64,
    pub global: bool,
    pub kind: u8,
    /// Index into the section list, or `None` for absolute symbols.
    pub section: Option<usize>,
}

/// An executable image ready to be serialized.
#[derive(Clone, Debug, Default)]
pub struct Image {
    pub entry: u64,
    pub flags: u32,
    pub sections: Vec<OutSection>,
    pub symbols: Vec<OutSymbol>,
}

struct Buf(Vec<u8>);

impl Buf {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u64(&mut self, v: u64) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn pad_to(&mut self, off: usize) {
        if self.0.len() < off {
            self.0.resize(off, 0);
        }
    }
}

struct StrTab(Vec<u8>);

impl StrTab {
    fn new() -> StrTab {
        StrTab(vec![0])
    }
    fn add(&mut self, s: &str) -> u32 {
        if s.is_empty() {
            return 0;
        }
        let off = self.0.len() as u32;
        self.0.extend_from_slice(s.as_bytes());
        self.0.push(0);
        off
    }
}

impl Image {
    /// Serialize to ELF bytes.
    pub fn write(&self) -> Vec<u8> {
        let loads: Vec<usize> = (0..self.sections.len())
            .filter(|&i| self.sections[i].flags & SHF_ALLOC != 0 && self.sections[i].size > 0)
            .collect();
        let phnum = loads.len();
        let mut b = Buf(Vec::new());
        // Header is written last into a placeholder.
        b.pad_to(64 + 56 * phnum);

        // Section contents, file offset congruent to vaddr modulo the page size.
        let mut offsets = vec![0u64; self.sections.len()];
        for (i, s) in self.sections.iter().enumerate() {
            let cur = b.0.len() as u64;
            if s.nobits {
                offsets[i] = cur;
                continue;
            }
            let want = s.addr % PAGE;
            let mut off = (cur & !(PAGE - 1)) + want;
            if off < cur {
                off += PAGE;
            }
            b.pad_to(off as usize);
            offsets[i] = off;
            b.0.extend_from_slice(&s.data);
        }

        // Symbol table: null, section symbols are omitted, locals first.
        let mut strtab = StrTab::new();
        let mut symtab = Buf(Vec::new());
        symtab.0.extend_from_slice(&[0u8; 24]);
        let mut ordered: Vec<&OutSymbol> = self.symbols.iter().filter(|s| !s.global).collect();
        let first_global = ordered.len() + 1;
        ordered.extend(self.symbols.iter().filter(|s| s.global));
        for s in &ordered {
            symtab.u32(strtab.add(&s.name));
            let bind = if s.global { STB_GLOBAL } else { STB_LOCAL };
            symtab.u8((bind << 4) | (s.kind & 0xf));
            symtab.u8(0);
            symtab.u16(match s.section {
                Some(i) => (i + 1) as u16,
                None => 0xfff1,
            });
            symtab.u64(s.value);
            symtab.u64(s.size);
        }

        let mut shstr = StrTab::new();
        let names: Vec<u32> = self.sections.iter().map(|s| shstr.add(&s.name)).collect();
        let symtab_name = shstr.add(".symtab");
        let strtab_name = shstr.add(".strtab");
        let shstrtab_name = shstr.add(".shstrtab");

        let align8 = |b: &mut Buf| {
            let n = (b.0.len() + 7) & !7;
            b.pad_to(n);
        };
        align8(&mut b);
        let symtab_off = b.0.len() as u64;
        b.0.extend_from_slice(&symtab.0);
        let strtab_off = b.0.len() as u64;
        b.0.extend_from_slice(&strtab.0);
        let shstrtab_off = b.0.len() as u64;
        b.0.extend_from_slice(&shstr.0);
        align8(&mut b);
        let shoff = b.0.len() as u64;

        let shnum = self.sections.len() + 4;
        let symtab_idx = self.sections.len() + 1;
        let shstrndx = self.sections.len() + 3;
        // Null section header.
        b.0.extend_from_slice(&[0u8; 64]);
        for (i, s) in self.sections.iter().enumerate() {
            b.u32(names[i]);
            b.u32(if s.nobits { SHT_NOBITS } else { SHT_PROGBITS });
            b.u64(s.flags);
            b.u64(s.addr);
            b.u64(offsets[i]);
            b.u64(s.size);
            b.u32(0);
            b.u32(0);
            b.u64(s.align.max(1));
            b.u64(0);
        }
        let sh =
            |b: &mut Buf, name: u32, ty: u32, off: u64, size: u64, link: u32, info: u32, align: u64, entsize: u64| {
                b.u32(name);
                b.u32(ty);
                b.u64(0);
                b.u64(0);
                b.u64(off);
                b.u64(size);
                b.u32(link);
                b.u32(info);
                b.u64(align);
                b.u64(entsize);
            };
        sh(
            &mut b,
            symtab_name,
            SHT_SYMTAB,
            symtab_off,
            symtab.0.len() as u64,
            (symtab_idx + 1) as u32,
            first_global as u32,
            8,
            24,
        );
        sh(&mut b, strtab_name, SHT_STRTAB, strtab_off, strtab.0.len() as u64, 0, 0, 1, 0);
        sh(&mut b, shstrtab_name, SHT_STRTAB, shstrtab_off, shstr.0.len() as u64, 0, 0, 1, 0);

        // ELF header.
        let mut h = Buf(Vec::new());
        h.0.extend_from_slice(&[0x7f, b'E', b'L', b'F', 2, 1, 1, 0]);
        h.0.extend_from_slice(&[0u8; 8]);
        h.u16(ET_EXEC);
        h.u16(EM_RISCV);
        h.u32(1);
        h.u64(self.entry);
        h.u64(64);
        h.u64(shoff);
        h.u32(self.flags);
        h.u16(64);
        h.u16(56);
        h.u16(phnum as u16);
        h.u16(64);
        h.u16(shnum as u16);
        h.u16(shstrndx as u16);
        for &i in &loads {
            let s = &self.sections[i];
            let mut fl = PF_R;
            if s.flags & SHF_WRITE != 0 {
                fl |= PF_W;
            }
            if s.flags & SHF_EXECINSTR != 0 {
                fl |= PF_X;
            }
            h.u32(PT_LOAD);
            h.u32(fl);
            h.u64(offsets[i]);
            h.u64(s.addr);
            h.u64(s.addr);
            h.u64(if s.nobits { 0 } else { s.data.len() as u64 });
            h.u64(s.size);
            h.u64(PAGE);
        }
        b.0[..h.0.len()].copy_from_slice(&h.0);
        b.0
    }
}

/// Errors from [`parse`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ElfError {
    NotElf,
    Unsupported(&'static str),
    Truncated(&'static str),
}

impl fmt::Display for ElfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ElfError::NotElf => write!(f, "not an ELF file"),
            ElfError::Unsupported(w) => write!(f, "unsupported ELF: {w}"),
            ElfError::Truncated(w) => write!(f, "truncated ELF: {w}"),
        }
    }
}

impl std::error::Error for ElfError {}

/// A loadable segment.
#[derive(Clone, Debug)]
pub struct Segment {
    pub vaddr: u64,
    pub paddr: u64,
    pub data: Vec<u8>,
    pub memsz: u64,
    pub flags: u32,
}

/// A section header.
#[derive(Clone, Debug)]
pub struct Section {
    pub name: String,
    pub kind: u32,
    pub flags: u64,
    pub addr: u64,
    pub offset: u64,
    pub size: u64,
}

/// A symbol table entry.
#[derive(Clone, Debug)]
pub struct Symbol {
    pub name: String,
    pub value: u64,
    pub size: u64,
    pub kind: u8,
    pub bind: u8,
    pub shndx: u16,
}

/// A parsed ELF file.
#[derive(Clone, Debug)]
pub struct Elf {
    pub entry: u64,
    pub machine: u16,
    pub flags: u32,
    pub segments: Vec<Segment>,
    pub sections: Vec<Section>,
    pub symbols: Vec<Symbol>,
}

fn rd16(b: &[u8], o: usize) -> Result<u16, ElfError> {
    b.get(o..o + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or(ElfError::Truncated("field"))
}
fn rd32(b: &[u8], o: usize) -> Result<u32, ElfError> {
    b.get(o..o + 4).map(|s| u32::from_le_bytes(s.try_into().unwrap())).ok_or(ElfError::Truncated("field"))
}
fn rd64(b: &[u8], o: usize) -> Result<u64, ElfError> {
    b.get(o..o + 8).map(|s| u64::from_le_bytes(s.try_into().unwrap())).ok_or(ElfError::Truncated("field"))
}

fn cstr(b: &[u8], off: usize) -> String {
    if off >= b.len() {
        return String::new();
    }
    let end = b[off..].iter().position(|&c| c == 0).map(|p| off + p).unwrap_or(b.len());
    String::from_utf8_lossy(&b[off..end]).into_owned()
}

/// True if `b` starts with the ELF magic.
pub fn is_elf(b: &[u8]) -> bool {
    b.len() >= 4 && b[..4] == [0x7f, b'E', b'L', b'F']
}

/// Parse an ELF64 little-endian file.
pub fn parse(b: &[u8]) -> Result<Elf, ElfError> {
    if !is_elf(b) {
        return Err(ElfError::NotElf);
    }
    if b.len() < 64 {
        return Err(ElfError::Truncated("header"));
    }
    if b[4] != 2 {
        return Err(ElfError::Unsupported("not ELFCLASS64"));
    }
    if b[5] != 1 {
        return Err(ElfError::Unsupported("not little-endian"));
    }
    let machine = rd16(b, 18)?;
    let entry = rd64(b, 24)?;
    let phoff = rd64(b, 32)? as usize;
    let shoff = rd64(b, 40)? as usize;
    let flags = rd32(b, 48)?;
    let phentsize = rd16(b, 54)? as usize;
    let phnum = rd16(b, 56)? as usize;
    let shentsize = rd16(b, 58)? as usize;
    let shnum = rd16(b, 60)? as usize;
    let shstrndx = rd16(b, 62)? as usize;

    let mut segments = Vec::new();
    for i in 0..phnum {
        let o = phoff + i * phentsize;
        if rd32(b, o)? != PT_LOAD {
            continue;
        }
        let pflags = rd32(b, o + 4)?;
        let off = rd64(b, o + 8)? as usize;
        let vaddr = rd64(b, o + 16)?;
        let paddr = rd64(b, o + 24)?;
        let filesz = rd64(b, o + 32)? as usize;
        let memsz = rd64(b, o + 40)?;
        let data = b.get(off..off + filesz).ok_or(ElfError::Truncated("segment data"))?.to_vec();
        segments.push(Segment { vaddr, paddr, data, memsz, flags: pflags });
    }

    let mut raw_secs = Vec::new();
    if shoff != 0 {
        for i in 0..shnum {
            let o = shoff + i * shentsize;
            raw_secs.push((
                rd32(b, o)?,
                rd32(b, o + 4)?,
                rd64(b, o + 8)?,
                rd64(b, o + 16)?,
                rd64(b, o + 24)?,
                rd64(b, o + 32)?,
                rd32(b, o + 40)?,
            ));
        }
    }
    let shstr: &[u8] = match raw_secs.get(shstrndx) {
        Some(s) => b.get(s.4 as usize..(s.4 + s.5) as usize).unwrap_or(&[]),
        None => &[],
    };
    let sections: Vec<Section> = raw_secs
        .iter()
        .map(|s| Section { name: cstr(shstr, s.0 as usize), kind: s.1, flags: s.2, addr: s.3, offset: s.4, size: s.5 })
        .collect();

    let mut symbols = Vec::new();
    for s in &raw_secs {
        if s.1 != SHT_SYMTAB {
            continue;
        }
        let strsec = raw_secs.get(s.6 as usize).ok_or(ElfError::Truncated("strtab link"))?;
        let strs = b.get(strsec.4 as usize..(strsec.4 + strsec.5) as usize).unwrap_or(&[]);
        let data = b.get(s.4 as usize..(s.4 + s.5) as usize).ok_or(ElfError::Truncated("symtab"))?;
        for e in data.chunks_exact(24).skip(1) {
            let name = cstr(strs, u32::from_le_bytes(e[0..4].try_into().unwrap()) as usize);
            symbols.push(Symbol {
                name,
                kind: e[4] & 0xf,
                bind: e[4] >> 4,
                shndx: u16::from_le_bytes([e[6], e[7]]),
                value: u64::from_le_bytes(e[8..16].try_into().unwrap()),
                size: u64::from_le_bytes(e[16..24].try_into().unwrap()),
            });
        }
    }

    Ok(Elf { entry, machine, flags, segments, sections, symbols })
}

impl Elf {
    /// Look up a symbol by name.
    pub fn symbol(&self, name: &str) -> Option<&Symbol> {
        self.symbols.iter().find(|s| s.name == name)
    }

    /// Bytes of a section from the original file, if it has contents.
    pub fn section_data<'a>(&self, file: &'a [u8], name: &str) -> Option<&'a [u8]> {
        let s = self.sections.iter().find(|s| s.name == name)?;
        if s.kind == SHT_NOBITS {
            return None;
        }
        file.get(s.offset as usize..(s.offset + s.size) as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_then_parse() {
        let img = Image {
            entry: 0x8000_0000,
            flags: EF_RISCV_RVC,
            sections: vec![
                OutSection {
                    name: ".text".into(),
                    addr: 0x8000_0000,
                    data: vec![0x13, 0, 0, 0, 0x73, 0, 0, 0],
                    size: 8,
                    nobits: false,
                    flags: SHF_ALLOC | SHF_EXECINSTR,
                    align: 4,
                },
                OutSection {
                    name: ".data".into(),
                    addr: 0x8000_1000,
                    data: b"hello".to_vec(),
                    size: 5,
                    nobits: false,
                    flags: SHF_ALLOC | SHF_WRITE,
                    align: 1,
                },
                OutSection {
                    name: ".bss".into(),
                    addr: 0x8000_2000,
                    data: vec![],
                    size: 64,
                    nobits: true,
                    flags: SHF_ALLOC | SHF_WRITE,
                    align: 8,
                },
            ],
            symbols: vec![
                OutSymbol {
                    name: "_start".into(),
                    value: 0x8000_0000,
                    size: 0,
                    global: true,
                    kind: STT_FUNC,
                    section: Some(0),
                },
                OutSymbol {
                    name: "msg".into(),
                    value: 0x8000_1000,
                    size: 5,
                    global: false,
                    kind: STT_OBJECT,
                    section: Some(1),
                },
            ],
        };
        let bytes = img.write();
        let elf = parse(&bytes).unwrap();
        assert_eq!(elf.entry, 0x8000_0000);
        assert_eq!(elf.machine, EM_RISCV);
        assert_eq!(elf.flags, EF_RISCV_RVC);
        assert_eq!(elf.segments.len(), 3);
        assert_eq!(elf.segments[0].data, vec![0x13, 0, 0, 0, 0x73, 0, 0, 0]);
        assert_eq!(elf.segments[1].vaddr, 0x8000_1000);
        assert_eq!(elf.segments[2].memsz, 64);
        assert!(elf.segments[2].data.is_empty());
        assert_eq!(elf.symbol("_start").unwrap().bind, STB_GLOBAL);
        assert_eq!(elf.symbol("msg").unwrap().size, 5);
        assert_eq!(elf.section_data(&bytes, ".data").unwrap(), b"hello");
        assert_eq!(elf.sections.iter().filter(|s| s.name == ".text").count(), 1);
    }

    #[test]
    fn rejects_garbage() {
        assert_eq!(parse(b"nope").unwrap_err(), ElfError::NotElf);
        assert!(parse(&[0x7f, b'E', b'L', b'F', 2, 1]).is_err());
    }
}
