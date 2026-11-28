//! Main memory and the per-page cache of decoded instructions.

use lathe_isa::{Inst, Op};

pub const BASE: u64 = 0x8000_0000;
pub const PAGE_SHIFT: u64 = 12;
pub const PAGE_SIZE: u64 = 1 << PAGE_SHIFT;

/// Slots per page: one per 2-byte boundary.
pub const SLOTS: usize = (PAGE_SIZE / 2) as usize;

/// An empty slot (not decoded yet) is marked with `len == 0`.
pub const EMPTY: Inst = Inst { op: Op::Illegal, rd: 0, rs1: 0, rs2: 0, len: 0, imm: 0 };

pub type DecodedPage = [Inst; SLOTS];

pub struct Ram {
    pub data: Vec<u8>,
    /// Decoded instructions per page; `None` until code runs from it.
    code: Vec<Option<Box<DecodedPage>>>,
    /// Number of pages with a decoded-instruction cache.
    pub cached_pages: usize,
}

impl Ram {
    pub fn new(size: usize) -> Ram {
        let size = size.div_ceil(PAGE_SIZE as usize) * PAGE_SIZE as usize;
        let pages = size / PAGE_SIZE as usize;
        let mut code = Vec::with_capacity(pages);
        code.resize_with(pages, || None);
        Ram { data: vec![0; size], code, cached_pages: 0 }
    }

    pub fn size(&self) -> u64 {
        self.data.len() as u64
    }

    /// Offset into RAM if `[paddr, paddr+len)` lies inside it.
    #[inline(always)]
    pub fn offset(&self, paddr: u64, len: u64) -> Option<usize> {
        let off = paddr.wrapping_sub(BASE);
        if off < self.size() && len <= self.size() - off {
            Some(off as usize)
        } else {
            None
        }
    }

    #[inline(always)]
    fn invalidate(&mut self, off: usize) {
        let page = off >> PAGE_SHIFT;
        if self.code[page].is_some() {
            self.code[page] = None;
            self.cached_pages -= 1;
        }
    }

    /// Drop every decoded page (used by `fence.i`).
    pub fn flush_code(&mut self) {
        for c in self.code.iter_mut() {
            *c = None;
        }
        self.cached_pages = 0;
    }

    #[inline(always)]
    pub fn read(&self, off: usize, size: u8) -> u64 {
        let d = &self.data;
        match size {
            1 => d[off] as u64,
            2 => u16::from_le_bytes([d[off], d[off + 1]]) as u64,
            4 => u32::from_le_bytes(d[off..off + 4].try_into().unwrap()) as u64,
            _ => u64::from_le_bytes(d[off..off + 8].try_into().unwrap()),
        }
    }

    #[inline(always)]
    pub fn write(&mut self, off: usize, size: u8, v: u64) {
        self.invalidate(off);
        if (off + size as usize - 1) >> PAGE_SHIFT != off >> PAGE_SHIFT {
            self.invalidate(off + size as usize - 1);
        }
        let d = &mut self.data;
        match size {
            1 => d[off] = v as u8,
            2 => d[off..off + 2].copy_from_slice(&(v as u16).to_le_bytes()),
            4 => d[off..off + 4].copy_from_slice(&(v as u32).to_le_bytes()),
            _ => d[off..off + 8].copy_from_slice(&v.to_le_bytes()),
        }
    }

    /// Copy bytes out of physical memory. Returns false if out of range.
    pub fn read_bytes(&self, paddr: u64, buf: &mut [u8]) -> bool {
        match self.offset(paddr, buf.len() as u64) {
            Some(o) => {
                buf.copy_from_slice(&self.data[o..o + buf.len()]);
                true
            }
            None => false,
        }
    }

    /// Copy bytes into physical memory. Returns false if out of range.
    pub fn write_bytes(&mut self, paddr: u64, buf: &[u8]) -> bool {
        match self.offset(paddr, buf.len() as u64) {
            Some(o) => {
                if buf.is_empty() {
                    return true;
                }
                let first = o >> PAGE_SHIFT;
                let last = (o + buf.len() - 1) >> PAGE_SHIFT;
                for p in first..=last {
                    self.invalidate(p << PAGE_SHIFT);
                }
                self.data[o..o + buf.len()].copy_from_slice(buf);
                true
            }
            None => false,
        }
    }

    /// The decoded-instruction page for RAM offset `off`, created on demand.
    #[inline(always)]
    pub fn code_page(&mut self, off: usize) -> &mut DecodedPage {
        let page = off >> PAGE_SHIFT;
        if self.code[page].is_none() {
            // Build on the heap directly; a 32 KiB array on the stack would
            // make every caller probe its stack.
            let v: Vec<Inst> = vec![EMPTY; SLOTS];
            let b: Box<DecodedPage> = v.into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!());
            self.code[page] = Some(b);
            self.cached_pages += 1;
        }
        self.code[page].as_mut().unwrap()
    }

    /// The cached instruction at RAM offset `off`, or an empty slot.
    #[inline(always)]
    pub fn cached_inst(&self, off: usize) -> Inst {
        match &self.code[off >> PAGE_SHIFT] {
            Some(p) => p[(off & (PAGE_SIZE as usize - 1)) >> 1],
            None => EMPTY,
        }
    }

    pub fn is_cached(&self, off: usize) -> bool {
        self.code[off >> PAGE_SHIFT].is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rw_and_invalidate() {
        let mut r = Ram::new(3 * 4096);
        let o = r.offset(BASE + 4096, 8).unwrap();
        r.write(o, 8, 0x1122_3344_5566_7788);
        assert_eq!(r.read(o, 4), 0x5566_7788);
        assert_eq!(r.read(o + 7, 1), 0x11);
        r.code_page(o)[0] = Inst::new(Op::Addi, 0, 0, 0, 0);
        assert!(r.is_cached(o));
        r.write(o + 100, 1, 0);
        assert!(!r.is_cached(o));
        r.code_page(o);
        assert!(r.write_bytes(BASE + 4096 + 4090, &[1; 10]));
        assert!(!r.is_cached(o));
        assert_eq!(r.offset(BASE + 3 * 4096 - 4, 8), None);
        assert_eq!(r.offset(BASE - 1, 1), None);
        assert!(!r.write_bytes(BASE + 3 * 4096, &[0]));
    }
}
