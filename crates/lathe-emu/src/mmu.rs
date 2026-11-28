//! Sv39 address translation with a direct-mapped TLB.

use crate::csr::status;
use crate::machine::Machine;
use crate::trap::{cause, Priv, Trap};

pub mod pte {
    pub const V: u64 = 1 << 0;
    pub const R: u64 = 1 << 1;
    pub const W: u64 = 1 << 2;
    pub const X: u64 = 1 << 3;
    pub const U: u64 = 1 << 4;
    pub const G: u64 = 1 << 5;
    pub const A: u64 = 1 << 6;
    pub const D: u64 = 1 << 7;
}

/// Kind of memory access being translated.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Fetch,
    Load,
    Store,
}

impl Access {
    fn page_fault(self) -> u64 {
        match self {
            Access::Fetch => cause::INST_PAGE_FAULT,
            Access::Load => cause::LOAD_PAGE_FAULT,
            Access::Store => cause::STORE_PAGE_FAULT,
        }
    }

    pub fn access_fault(self) -> u64 {
        match self {
            Access::Fetch => cause::INST_ACCESS,
            Access::Load => cause::LOAD_ACCESS,
            Access::Store => cause::STORE_ACCESS,
        }
    }
}

const TLB_SIZE: usize = 256;
const PPN_MASK: u64 = (1 << 44) - 1;

#[derive(Clone, Copy, Debug, Default)]
struct Entry {
    /// `vpn + 1`, so zero means empty.
    tag: u64,
    /// Physical address of the 4 KiB page.
    ppage: u64,
    /// Low PTE bits (V R W X U G A D).
    flags: u64,
}

/// Translation cache. Each entry maps one 4 KiB virtual page, also for
/// megapages and gigapages.
#[derive(Clone)]
pub struct Tlb {
    entries: Box<[Entry; TLB_SIZE]>,
    pub hits: u64,
    pub misses: u64,
}

impl Default for Tlb {
    fn default() -> Self {
        Tlb { entries: Box::new([Entry::default(); TLB_SIZE]), hits: 0, misses: 0 }
    }
}

impl Tlb {
    pub fn flush(&mut self) {
        for e in self.entries.iter_mut() {
            e.tag = 0;
        }
    }

    /// Number of valid entries.
    pub fn valid(&self) -> usize {
        self.entries.iter().filter(|e| e.tag != 0).count()
    }
}

#[inline(always)]
fn allowed(flags: u64, acc: Access, prv: Priv, sum: bool, mxr: bool) -> bool {
    let user_page = flags & pte::U != 0;
    match prv {
        Priv::User if !user_page => return false,
        Priv::Supervisor if user_page && (acc == Access::Fetch || !sum) => return false,
        _ => {}
    }
    match acc {
        Access::Fetch => flags & pte::X != 0,
        Access::Load => flags & pte::R != 0 || (mxr && flags & pte::X != 0),
        Access::Store => flags & pte::W != 0,
    }
}

impl Machine {
    /// Privilege used for an access, taking `mstatus.MPRV` into account.
    #[inline(always)]
    fn effective_priv(&self, acc: Access) -> Priv {
        let ms = self.hart.csr.mstatus;
        if acc != Access::Fetch && ms & status::MPRV != 0 {
            Priv::from_bits(ms >> status::MPP_SHIFT)
        } else {
            self.hart.prv
        }
    }

    /// Translate a virtual address. Returns the physical address or a page fault.
    #[inline(always)]
    pub fn translate(&mut self, va: u64, acc: Access) -> Result<u64, Trap> {
        let prv = self.effective_priv(acc);
        if prv == Priv::Machine || self.hart.csr.satp >> 60 == 0 {
            return Ok(va);
        }
        let vpn = (va >> 12) & ((1 << 27) - 1);
        let e = self.tlb.entries[(vpn as usize) & (TLB_SIZE - 1)];
        if e.tag == vpn + 1 && ((va as i64) << 25 >> 25) as u64 == va {
            let ms = self.hart.csr.mstatus;
            if allowed(e.flags, acc, prv, ms & status::SUM != 0, ms & status::MXR != 0)
                && (acc != Access::Store || e.flags & pte::D != 0)
            {
                self.tlb.hits += 1;
                return Ok(e.ppage | (va & 0xfff));
            }
        }
        self.walk(va, acc, prv, true)
    }

    /// Walk the page table. With `update`, sets A/D bits and fills the TLB.
    fn walk(&mut self, va: u64, acc: Access, prv: Priv, update: bool) -> Result<u64, Trap> {
        let fault = Err(Trap::new(acc.page_fault(), va));
        if ((va as i64) << 25 >> 25) as u64 != va {
            return fault;
        }
        if update {
            self.tlb.misses += 1;
        }
        let ms = self.hart.csr.mstatus;
        let (sum, mxr) = (ms & status::SUM != 0, ms & status::MXR != 0);
        let mut table = (self.hart.csr.satp & PPN_MASK) << 12;
        for level in (0..3u32).rev() {
            let idx = (va >> (12 + 9 * level)) & 0x1ff;
            let pa = table + idx * 8;
            let Some(off) = self.bus.ram.offset(pa, 8) else {
                return Err(Trap::new(acc.access_fault(), va));
            };
            let p = self.bus.ram.read(off, 8);
            if p & pte::V == 0 || (p & pte::R == 0 && p & pte::W != 0) || p >> 54 != 0 {
                return fault;
            }
            let ppn = (p >> 10) & PPN_MASK;
            if p & (pte::R | pte::X) == 0 {
                if level == 0 {
                    return fault;
                }
                table = ppn << 12;
                continue;
            }
            if !allowed(p, acc, prv, sum, mxr) {
                return fault;
            }
            let mask = (1u64 << (9 * level)) - 1;
            if ppn & mask != 0 {
                return fault; // misaligned superpage
            }
            let ppage = ((ppn & !mask) | ((va >> 12) & mask)) << 12;
            if update {
                let mut np = p | pte::A;
                if acc == Access::Store {
                    np |= pte::D;
                }
                if np != p {
                    self.bus.ram.write(off, 8, np);
                }
                let vpn = (va >> 12) & ((1 << 27) - 1);
                self.tlb.entries[(vpn as usize) & (TLB_SIZE - 1)] = Entry { tag: vpn + 1, ppage, flags: np & 0xff };
            }
            return Ok(ppage | (va & 0xfff));
        }
        fault
    }

    /// Translate without side effects (no A/D updates, no TLB fill). Used by
    /// debuggers and tracing. Returns `None` if the address is not mapped.
    pub fn debug_translate(&mut self, va: u64, acc: Access) -> Option<u64> {
        let prv = self.effective_priv(acc);
        if prv == Priv::Machine || self.hart.csr.satp >> 60 == 0 {
            return Some(va);
        }
        let hits = self.tlb.hits;
        let r = self.walk(va, acc, prv, false).ok();
        self.tlb.hits = hits;
        r
    }

    /// Drop all cached translations (sfence.vma, satp writes).
    pub fn flush_translation(&mut self) {
        self.tlb.flush();
        self.flush_fetch();
    }
}
