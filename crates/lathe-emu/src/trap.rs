//! Exception and interrupt causes.

/// Privilege levels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u8)]
pub enum Priv {
    User = 0,
    Supervisor = 1,
    Machine = 3,
}

impl Priv {
    pub fn from_bits(b: u64) -> Priv {
        match b & 3 {
            0 => Priv::User,
            1 => Priv::Supervisor,
            _ => Priv::Machine,
        }
    }

    pub fn letter(self) -> char {
        match self {
            Priv::User => 'U',
            Priv::Supervisor => 'S',
            Priv::Machine => 'M',
        }
    }
}

pub const INTERRUPT: u64 = 1 << 63;

pub mod cause {
    pub const INST_MISALIGNED: u64 = 0;
    pub const INST_ACCESS: u64 = 1;
    pub const ILLEGAL_INST: u64 = 2;
    pub const BREAKPOINT: u64 = 3;
    pub const LOAD_MISALIGNED: u64 = 4;
    pub const LOAD_ACCESS: u64 = 5;
    pub const STORE_MISALIGNED: u64 = 6;
    pub const STORE_ACCESS: u64 = 7;
    pub const ECALL_U: u64 = 8;
    pub const ECALL_S: u64 = 9;
    pub const ECALL_M: u64 = 11;
    pub const INST_PAGE_FAULT: u64 = 12;
    pub const LOAD_PAGE_FAULT: u64 = 13;
    pub const STORE_PAGE_FAULT: u64 = 15;

    pub const IRQ_S_SOFT: u64 = 1;
    pub const IRQ_M_SOFT: u64 = 3;
    pub const IRQ_S_TIMER: u64 = 5;
    pub const IRQ_M_TIMER: u64 = 7;
    pub const IRQ_S_EXT: u64 = 9;
    pub const IRQ_M_EXT: u64 = 11;
}

/// A synchronous exception: cause code and trap value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trap {
    pub cause: u64,
    pub tval: u64,
}

impl Trap {
    pub const fn new(cause: u64, tval: u64) -> Trap {
        Trap { cause, tval }
    }
}

/// Human-readable name of a cause value (with the interrupt bit).
pub fn cause_name(cause: u64) -> &'static str {
    if cause & INTERRUPT != 0 {
        return match cause & !INTERRUPT {
            1 => "supervisor software interrupt",
            3 => "machine software interrupt",
            5 => "supervisor timer interrupt",
            7 => "machine timer interrupt",
            9 => "supervisor external interrupt",
            11 => "machine external interrupt",
            _ => "unknown interrupt",
        };
    }
    match cause {
        0 => "instruction address misaligned",
        1 => "instruction access fault",
        2 => "illegal instruction",
        3 => "breakpoint",
        4 => "load address misaligned",
        5 => "load access fault",
        6 => "store/AMO address misaligned",
        7 => "store/AMO access fault",
        8 => "environment call from U-mode",
        9 => "environment call from S-mode",
        11 => "environment call from M-mode",
        12 => "instruction page fault",
        13 => "load page fault",
        15 => "store/AMO page fault",
        _ => "unknown exception",
    }
}
