//! Register and CSR names.

/// ABI names of the integer registers, indexed by register number.
pub const ABI_NAMES: [&str; 32] = [
    "zero", "ra", "sp", "gp", "tp", "t0", "t1", "t2", "s0", "s1", "a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "s2",
    "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "t3", "t4", "t5", "t6",
];

/// ABI name of register `r`.
pub fn reg_name(r: u8) -> &'static str {
    ABI_NAMES[(r & 31) as usize]
}

/// Parse a register name: `x0`..`x31`, ABI names, or `fp`.
pub fn parse_reg(s: &str) -> Option<u8> {
    if let Some(n) = s.strip_prefix('x') {
        if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && (n.len() == 1 || !n.starts_with('0')) {
            let v: u32 = n.parse().ok()?;
            return if v < 32 { Some(v as u8) } else { None };
        }
    }
    if s == "fp" {
        return Some(8);
    }
    ABI_NAMES.iter().position(|&n| n == s).map(|p| p as u8)
}

/// Known CSR names and numbers.
pub const CSRS: &[(&str, u16)] = &[
    // Unprivileged counters
    ("cycle", 0xc00),
    ("time", 0xc01),
    ("instret", 0xc02),
    // Supervisor
    ("sstatus", 0x100),
    ("sie", 0x104),
    ("stvec", 0x105),
    ("scounteren", 0x106),
    ("senvcfg", 0x10a),
    ("sscratch", 0x140),
    ("sepc", 0x141),
    ("scause", 0x142),
    ("stval", 0x143),
    ("sip", 0x144),
    ("satp", 0x180),
    // Machine information
    ("mvendorid", 0xf11),
    ("marchid", 0xf12),
    ("mimpid", 0xf13),
    ("mhartid", 0xf14),
    ("mconfigptr", 0xf15),
    // Machine trap setup
    ("mstatus", 0x300),
    ("misa", 0x301),
    ("medeleg", 0x302),
    ("mideleg", 0x303),
    ("mie", 0x304),
    ("mtvec", 0x305),
    ("mcounteren", 0x306),
    ("menvcfg", 0x30a),
    ("mcountinhibit", 0x320),
    // Machine trap handling
    ("mscratch", 0x340),
    ("mepc", 0x341),
    ("mcause", 0x342),
    ("mtval", 0x343),
    ("mip", 0x344),
    // Physical memory protection (accepted, not enforced)
    ("pmpcfg0", 0x3a0),
    ("pmpcfg2", 0x3a2),
    ("pmpaddr0", 0x3b0),
    ("pmpaddr1", 0x3b1),
    ("pmpaddr2", 0x3b2),
    ("pmpaddr3", 0x3b3),
    // Machine counters
    ("mcycle", 0xb00),
    ("minstret", 0xb02),
];

/// Name of CSR `n`, if known.
pub fn csr_name(n: u16) -> Option<&'static str> {
    CSRS.iter().find(|e| e.1 == n).map(|e| e.0)
}

/// Number of CSR `name`, if known.
pub fn parse_csr(name: &str) -> Option<u16> {
    CSRS.iter().find(|e| e.0 == name).map(|e| e.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regs() {
        assert_eq!(parse_reg("x0"), Some(0));
        assert_eq!(parse_reg("x31"), Some(31));
        assert_eq!(parse_reg("x32"), None);
        assert_eq!(parse_reg("x01"), None);
        assert_eq!(parse_reg("a0"), Some(10));
        assert_eq!(parse_reg("fp"), Some(8));
        assert_eq!(parse_reg("s11"), Some(27));
        assert_eq!(parse_reg("t6"), Some(31));
        assert_eq!(parse_reg("q1"), None);
        for r in 0..32u8 {
            assert_eq!(parse_reg(reg_name(r)), Some(r));
        }
    }

    #[test]
    fn csrs() {
        assert_eq!(parse_csr("mstatus"), Some(0x300));
        assert_eq!(csr_name(0x180), Some("satp"));
        for (n, v) in CSRS {
            assert_eq!(csr_name(*v), Some(*n));
        }
    }
}
