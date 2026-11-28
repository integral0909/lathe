//! Control and status registers.

use crate::machine::Machine;
use crate::trap::{cause, Priv, Trap};

pub mod addr {
    pub const CYCLE: u16 = 0xc00;
    pub const TIME: u16 = 0xc01;
    pub const INSTRET: u16 = 0xc02;
    pub const SSTATUS: u16 = 0x100;
    pub const SIE: u16 = 0x104;
    pub const STVEC: u16 = 0x105;
    pub const SCOUNTEREN: u16 = 0x106;
    pub const SENVCFG: u16 = 0x10a;
    pub const SSCRATCH: u16 = 0x140;
    pub const SEPC: u16 = 0x141;
    pub const SCAUSE: u16 = 0x142;
    pub const STVAL: u16 = 0x143;
    pub const SIP: u16 = 0x144;
    pub const SATP: u16 = 0x180;
    pub const MVENDORID: u16 = 0xf11;
    pub const MARCHID: u16 = 0xf12;
    pub const MIMPID: u16 = 0xf13;
    pub const MHARTID: u16 = 0xf14;
    pub const MCONFIGPTR: u16 = 0xf15;
    pub const MSTATUS: u16 = 0x300;
    pub const MISA: u16 = 0x301;
    pub const MEDELEG: u16 = 0x302;
    pub const MIDELEG: u16 = 0x303;
    pub const MIE: u16 = 0x304;
    pub const MTVEC: u16 = 0x305;
    pub const MCOUNTEREN: u16 = 0x306;
    pub const MENVCFG: u16 = 0x30a;
    pub const MCOUNTINHIBIT: u16 = 0x320;
    pub const MSCRATCH: u16 = 0x340;
    pub const MEPC: u16 = 0x341;
    pub const MCAUSE: u16 = 0x342;
    pub const MTVAL: u16 = 0x343;
    pub const MIP: u16 = 0x344;
    pub const MCYCLE: u16 = 0xb00;
    pub const MINSTRET: u16 = 0xb02;
}

pub mod status {
    pub const SIE: u64 = 1 << 1;
    pub const MIE: u64 = 1 << 3;
    pub const SPIE: u64 = 1 << 5;
    pub const MPIE: u64 = 1 << 7;
    pub const SPP: u64 = 1 << 8;
    pub const MPP_SHIFT: u32 = 11;
    pub const MPP: u64 = 3 << 11;
    pub const MPRV: u64 = 1 << 17;
    pub const SUM: u64 = 1 << 18;
    pub const MXR: u64 = 1 << 19;
    pub const TVM: u64 = 1 << 20;
    pub const TW: u64 = 1 << 21;
    pub const TSR: u64 = 1 << 22;
    /// UXL = SXL = 2 (64-bit), read-only.
    pub const XLEN_FIELDS: u64 = (2 << 32) | (2 << 34);
    pub const M_WRITABLE: u64 = SIE | MIE | SPIE | MPIE | SPP | MPP | MPRV | SUM | MXR | TVM | TW | TSR;
    pub const S_VIEW: u64 = SIE | SPIE | SPP | SUM | MXR | (3 << 32);
    pub const S_WRITABLE: u64 = SIE | SPIE | SPP | SUM | MXR;
}

pub mod ip {
    pub const SSIP: u64 = 1 << 1;
    pub const MSIP: u64 = 1 << 3;
    pub const STIP: u64 = 1 << 5;
    pub const MTIP: u64 = 1 << 7;
    pub const SEIP: u64 = 1 << 9;
    pub const MEIP: u64 = 1 << 11;
    pub const S_ALL: u64 = SSIP | STIP | SEIP;
    pub const ALL: u64 = SSIP | MSIP | STIP | MTIP | SEIP | MEIP;
}

/// RV64 with I, M, A, C, S and U.
pub const MISA: u64 = (2 << 62) | (1 << 0) | (1 << 2) | (1 << 8) | (1 << 12) | (1 << 18) | (1 << 20);

const MEDELEG_MASK: u64 = 0xb3ff;

/// CSR storage. Values that depend on devices or counters (mip, time,
/// cycle) are assembled by [`Machine`].
#[derive(Clone, Debug, Default)]
pub struct Csrs {
    pub mstatus: u64,
    pub medeleg: u64,
    pub mideleg: u64,
    pub mie: u64,
    /// Software-writable pending bits (SSIP, STIP, SEIP).
    pub mip_sw: u64,
    pub mtvec: u64,
    pub mcounteren: u64,
    pub mscratch: u64,
    pub mepc: u64,
    pub mcause: u64,
    pub mtval: u64,
    pub menvcfg: u64,
    pub mcountinhibit: u64,
    pub stvec: u64,
    pub scounteren: u64,
    pub senvcfg: u64,
    pub sscratch: u64,
    pub sepc: u64,
    pub scause: u64,
    pub stval: u64,
    pub satp: u64,
    pub pmpcfg: [u64; 16],
    pub pmpaddr: [u64; 16],
    /// Added to the retired-instruction count to form mcycle/minstret.
    pub cycle_offset: u64,
}

impl Csrs {
    pub fn new() -> Csrs {
        Csrs { mstatus: status::XLEN_FIELDS, ..Default::default() }
    }
}

fn tvec(old: u64, v: u64) -> u64 {
    // Modes 0 (direct) and 1 (vectored) only.
    if v & 3 >= 2 {
        old
    } else {
        v & !2
    }
}

impl Machine {
    /// Check that the current privilege may access `csr`.
    fn csr_check(&self, csr: u16, write: bool) -> Result<(), Trap> {
        let ill = Err(Trap::new(cause::ILLEGAL_INST, 0));
        let prv = self.hart.prv as u16;
        if prv < (csr >> 8) & 3 {
            return ill;
        }
        if write && (csr >> 10) == 3 {
            return ill;
        }
        if csr == addr::SATP && self.hart.prv == Priv::Supervisor && self.hart.csr.mstatus & status::TVM != 0 {
            return ill;
        }
        if (0xc00..0xc20).contains(&csr) {
            let bit = 1u64 << (csr & 31);
            let c = &self.hart.csr;
            let ok = match self.hart.prv {
                Priv::Machine => true,
                Priv::Supervisor => c.mcounteren & bit != 0,
                Priv::User => c.mcounteren & bit != 0 && c.scounteren & bit != 0,
            };
            if !ok {
                return ill;
            }
        }
        Ok(())
    }

    /// Read a CSR as an instruction would. Errors are illegal-instruction traps
    /// with a zero tval (the caller fills in the instruction bits).
    pub fn csr_read(&mut self, csr: u16) -> Result<u64, Trap> {
        self.csr_check(csr, false)?;
        self.csr_peek(csr).ok_or(Trap::new(cause::ILLEGAL_INST, 0))
    }

    /// Read a CSR without privilege checks (for debuggers and tests).
    pub fn csr_peek(&self, csr: u16) -> Option<u64> {
        use addr::*;
        let c = &self.hart.csr;
        Some(match csr {
            CYCLE | MCYCLE | INSTRET | MINSTRET => self.cycle.wrapping_add(c.cycle_offset),
            TIME => self.mtime(),
            0xc03..=0xc1f | 0xb03..=0xb1f | 0x323..=0x33f => 0,
            SSTATUS => {
                let v = c.mstatus & status::S_VIEW;
                v | (((v & (3 << 13)) != 0) as u64) << 63
            }
            SIE => c.mie & c.mideleg,
            STVEC => c.stvec,
            SCOUNTEREN => c.scounteren,
            SENVCFG => c.senvcfg,
            SSCRATCH => c.sscratch,
            SEPC => c.sepc,
            SCAUSE => c.scause,
            STVAL => c.stval,
            SIP => self.mip() & c.mideleg,
            SATP => c.satp,
            MVENDORID | MARCHID | MIMPID | MHARTID | MCONFIGPTR => 0,
            MSTATUS => c.mstatus,
            MISA => crate::csr::MISA,
            MEDELEG => c.medeleg,
            MIDELEG => c.mideleg,
            MIE => c.mie,
            MTVEC => c.mtvec,
            MCOUNTEREN => c.mcounteren,
            MENVCFG => c.menvcfg,
            MCOUNTINHIBIT => c.mcountinhibit,
            MSCRATCH => c.mscratch,
            MEPC => c.mepc,
            MCAUSE => c.mcause,
            MTVAL => c.mtval,
            MIP => self.mip(),
            0x3a0..=0x3a3 => {
                if csr & 1 == 1 {
                    return None; // odd pmpcfg registers do not exist on RV64
                }
                c.pmpcfg[(csr - 0x3a0) as usize]
            }
            0x3b0..=0x3bf => c.pmpaddr[(csr - 0x3b0) as usize],
            _ => return None,
        })
    }

    /// Write a CSR as an instruction would.
    pub fn csr_write(&mut self, csr: u16, v: u64) -> Result<(), Trap> {
        self.csr_check(csr, true)?;
        if self.csr_peek(csr).is_none() {
            return Err(Trap::new(cause::ILLEGAL_INST, 0));
        }
        use addr::*;
        let cycle = self.cycle;
        let c = &mut self.hart.csr;
        match csr {
            MCYCLE | MINSTRET => c.cycle_offset = v.wrapping_sub(cycle),
            SSTATUS => {
                c.mstatus = (c.mstatus & !status::S_WRITABLE) | (v & status::S_WRITABLE);
            }
            SIE => c.mie = (c.mie & !c.mideleg) | (v & c.mideleg),
            STVEC => c.stvec = tvec(c.stvec, v),
            SCOUNTEREN => c.scounteren = v & 0xffff_ffff,
            SENVCFG => c.senvcfg = v & 1,
            SSCRATCH => c.sscratch = v,
            SEPC => c.sepc = v & !1,
            SCAUSE => c.scause = v,
            STVAL => c.stval = v,
            SIP => {
                let mask = ip::SSIP & c.mideleg;
                c.mip_sw = (c.mip_sw & !mask) | (v & mask);
            }
            SATP => {
                let mode = v >> 60;
                if mode == 0 || mode == 8 {
                    // MODE, a 16-bit ASID and a 44-bit PPN fill all 64 bits.
                    c.satp = v;
                }
                self.flush_translation();
            }
            MSTATUS => {
                let mut nv = (c.mstatus & !status::M_WRITABLE) | (v & status::M_WRITABLE);
                if (nv & status::MPP) >> status::MPP_SHIFT == 2 {
                    nv = (nv & !status::MPP) | (c.mstatus & status::MPP);
                }
                c.mstatus = nv | status::XLEN_FIELDS;
                self.flush_fetch();
            }
            MISA => {}
            MEDELEG => c.medeleg = v & MEDELEG_MASK,
            MIDELEG => c.mideleg = v & ip::S_ALL,
            MIE => c.mie = v & ip::ALL,
            MTVEC => c.mtvec = tvec(c.mtvec, v),
            MCOUNTEREN => c.mcounteren = v & 0xffff_ffff,
            MENVCFG => c.menvcfg = v & 1,
            MCOUNTINHIBIT => c.mcountinhibit = v & 0xffff_fffd,
            MSCRATCH => c.mscratch = v,
            MEPC => c.mepc = v & !1,
            MCAUSE => c.mcause = v,
            MTVAL => c.mtval = v,
            MIP => {
                let mask = ip::S_ALL;
                c.mip_sw = (c.mip_sw & !mask) | (v & mask);
            }
            0x3a0..=0x3a3 => c.pmpcfg[(csr - 0x3a0) as usize] = v,
            0x3b0..=0x3bf => c.pmpaddr[(csr - 0x3b0) as usize] = v & ((1 << 54) - 1),
            _ => {}
        }
        // Interrupt enables or pending bits may have changed.
        self.request_check();
        Ok(())
    }
}
