//! Operation codes, operand formats and the encoding table.

/// Operand layout of an instruction, as written in assembly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fmt {
    /// `rd, rs1, rs2`
    R,
    /// `rd, rs1, imm12`
    I,
    /// `rd, rs1, shamt6`
    Shift64,
    /// `rd, rs1, shamt5`
    Shift32,
    /// `rd, imm12(rs1)`
    Load,
    /// `rs2, imm12(rs1)`
    Store,
    /// `rs1, rs2, target`
    Branch,
    /// `rd, imm20`
    U,
    /// `rd, target`
    J,
    /// `rd, imm12(rs1)` or `rd, rs1, imm12`
    Jalr,
    /// `rd, csr, rs1`
    Csr,
    /// `rd, csr, uimm5`
    CsrI,
    /// `rd, rs2, (rs1)`
    Amo,
    /// `rd, (rs1)`
    Lr,
    /// no operands
    None,
    /// `pred, succ`
    Fence,
    /// `rs1, rs2`
    SfenceVma,
}

macro_rules! ops {
    ($( $v:ident = $name:literal, $fmt:ident, $bits:expr; )*) => {
        /// A decoded operation. `Illegal` stands for any encoding that is
        /// not part of RV64IMAC + Zicsr + Zifencei + the privileged set.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Op {
            $( $v, )*
            Illegal,
        }

        /// Every real operation (no `Illegal`) with its mnemonic, format and
        /// match bits (the encoding with all operand fields set to zero).
        pub const OPS: &[(Op, &str, Fmt, u32)] = &[
            $( (Op::$v, $name, Fmt::$fmt, $bits), )*
        ];
    };
}

const fn r(f7: u32, f3: u32, opc: u32) -> u32 {
    (f7 << 25) | (f3 << 12) | opc
}
const fn i(f3: u32, opc: u32) -> u32 {
    (f3 << 12) | opc
}
const fn amo(f5: u32, f3: u32) -> u32 {
    (f5 << 27) | (f3 << 12) | 0x2f
}

ops! {
    Lui = "lui", U, 0x37;
    Auipc = "auipc", U, 0x17;
    Jal = "jal", J, 0x6f;
    Jalr = "jalr", Jalr, i(0, 0x67);
    Beq = "beq", Branch, i(0, 0x63);
    Bne = "bne", Branch, i(1, 0x63);
    Blt = "blt", Branch, i(4, 0x63);
    Bge = "bge", Branch, i(5, 0x63);
    Bltu = "bltu", Branch, i(6, 0x63);
    Bgeu = "bgeu", Branch, i(7, 0x63);
    Lb = "lb", Load, i(0, 0x03);
    Lh = "lh", Load, i(1, 0x03);
    Lw = "lw", Load, i(2, 0x03);
    Ld = "ld", Load, i(3, 0x03);
    Lbu = "lbu", Load, i(4, 0x03);
    Lhu = "lhu", Load, i(5, 0x03);
    Lwu = "lwu", Load, i(6, 0x03);
    Sb = "sb", Store, i(0, 0x23);
    Sh = "sh", Store, i(1, 0x23);
    Sw = "sw", Store, i(2, 0x23);
    Sd = "sd", Store, i(3, 0x23);
    Addi = "addi", I, i(0, 0x13);
    Slti = "slti", I, i(2, 0x13);
    Sltiu = "sltiu", I, i(3, 0x13);
    Xori = "xori", I, i(4, 0x13);
    Ori = "ori", I, i(6, 0x13);
    Andi = "andi", I, i(7, 0x13);
    Slli = "slli", Shift64, i(1, 0x13);
    Srli = "srli", Shift64, i(5, 0x13);
    Srai = "srai", Shift64, r(0x20, 5, 0x13);
    Add = "add", R, r(0, 0, 0x33);
    Sub = "sub", R, r(0x20, 0, 0x33);
    Sll = "sll", R, r(0, 1, 0x33);
    Slt = "slt", R, r(0, 2, 0x33);
    Sltu = "sltu", R, r(0, 3, 0x33);
    Xor = "xor", R, r(0, 4, 0x33);
    Srl = "srl", R, r(0, 5, 0x33);
    Sra = "sra", R, r(0x20, 5, 0x33);
    Or = "or", R, r(0, 6, 0x33);
    And = "and", R, r(0, 7, 0x33);
    Addiw = "addiw", I, i(0, 0x1b);
    Slliw = "slliw", Shift32, i(1, 0x1b);
    Srliw = "srliw", Shift32, i(5, 0x1b);
    Sraiw = "sraiw", Shift32, r(0x20, 5, 0x1b);
    Addw = "addw", R, r(0, 0, 0x3b);
    Subw = "subw", R, r(0x20, 0, 0x3b);
    Sllw = "sllw", R, r(0, 1, 0x3b);
    Srlw = "srlw", R, r(0, 5, 0x3b);
    Sraw = "sraw", R, r(0x20, 5, 0x3b);
    Mul = "mul", R, r(1, 0, 0x33);
    Mulh = "mulh", R, r(1, 1, 0x33);
    Mulhsu = "mulhsu", R, r(1, 2, 0x33);
    Mulhu = "mulhu", R, r(1, 3, 0x33);
    Div = "div", R, r(1, 4, 0x33);
    Divu = "divu", R, r(1, 5, 0x33);
    Rem = "rem", R, r(1, 6, 0x33);
    Remu = "remu", R, r(1, 7, 0x33);
    Mulw = "mulw", R, r(1, 0, 0x3b);
    Divw = "divw", R, r(1, 4, 0x3b);
    Divuw = "divuw", R, r(1, 5, 0x3b);
    Remw = "remw", R, r(1, 6, 0x3b);
    Remuw = "remuw", R, r(1, 7, 0x3b);
    LrW = "lr.w", Lr, amo(0x02, 2);
    ScW = "sc.w", Amo, amo(0x03, 2);
    AmoswapW = "amoswap.w", Amo, amo(0x01, 2);
    AmoaddW = "amoadd.w", Amo, amo(0x00, 2);
    AmoxorW = "amoxor.w", Amo, amo(0x04, 2);
    AmoandW = "amoand.w", Amo, amo(0x0c, 2);
    AmoorW = "amoor.w", Amo, amo(0x08, 2);
    AmominW = "amomin.w", Amo, amo(0x10, 2);
    AmomaxW = "amomax.w", Amo, amo(0x14, 2);
    AmominuW = "amominu.w", Amo, amo(0x18, 2);
    AmomaxuW = "amomaxu.w", Amo, amo(0x1c, 2);
    LrD = "lr.d", Lr, amo(0x02, 3);
    ScD = "sc.d", Amo, amo(0x03, 3);
    AmoswapD = "amoswap.d", Amo, amo(0x01, 3);
    AmoaddD = "amoadd.d", Amo, amo(0x00, 3);
    AmoxorD = "amoxor.d", Amo, amo(0x04, 3);
    AmoandD = "amoand.d", Amo, amo(0x0c, 3);
    AmoorD = "amoor.d", Amo, amo(0x08, 3);
    AmominD = "amomin.d", Amo, amo(0x10, 3);
    AmomaxD = "amomax.d", Amo, amo(0x14, 3);
    AmominuD = "amominu.d", Amo, amo(0x18, 3);
    AmomaxuD = "amomaxu.d", Amo, amo(0x1c, 3);
    Fence = "fence", Fence, i(0, 0x0f);
    FenceI = "fence.i", None, i(1, 0x0f);
    Ecall = "ecall", None, 0x0000_0073;
    Ebreak = "ebreak", None, 0x0010_0073;
    Sret = "sret", None, 0x1020_0073;
    Mret = "mret", None, 0x3020_0073;
    Wfi = "wfi", None, 0x1050_0073;
    SfenceVma = "sfence.vma", SfenceVma, 0x1200_0073;
    Csrrw = "csrrw", Csr, i(1, 0x73);
    Csrrs = "csrrs", Csr, i(2, 0x73);
    Csrrc = "csrrc", Csr, i(3, 0x73);
    Csrrwi = "csrrwi", CsrI, i(5, 0x73);
    Csrrsi = "csrrsi", CsrI, i(6, 0x73);
    Csrrci = "csrrci", CsrI, i(7, 0x73);
}

impl Op {
    /// Number of real operations (excluding `Illegal`).
    pub const COUNT: usize = OPS.len();

    /// Assembly mnemonic.
    pub fn name(self) -> &'static str {
        match self {
            Op::Illegal => "unimp",
            op => OPS[op as usize].1,
        }
    }

    /// Operand format.
    pub fn fmt(self) -> Fmt {
        match self {
            Op::Illegal => Fmt::None,
            op => OPS[op as usize].2,
        }
    }

    /// Match bits of the 32-bit encoding.
    pub fn match_bits(self) -> u32 {
        match self {
            Op::Illegal => 0,
            op => OPS[op as usize].3,
        }
    }

    /// Look up an operation by mnemonic. Ordering suffixes on atomics
    /// (`.aq`, `.rl`, `.aqrl`) are not handled here.
    pub fn from_name(name: &str) -> Option<Op> {
        OPS.iter().find(|e| e.1 == name).map(|e| e.0)
    }

    /// True for loads and stores and AMOs (anything touching data memory).
    pub fn is_mem(self) -> bool {
        matches!(self.fmt(), Fmt::Load | Fmt::Store | Fmt::Amo | Fmt::Lr)
    }

    /// True for control transfers (branches and jumps).
    pub fn is_control(self) -> bool {
        matches!(self.fmt(), Fmt::Branch | Fmt::J | Fmt::Jalr)
    }
}

/// One decoded instruction.
///
/// Field use by format:
/// - `imm` holds the sign-extended immediate. For `lui`/`auipc` it is the
///   full value (`imm20 << 12`). For CSR instructions it is the CSR number
///   and, for the `*i` forms, `rs1` holds the 5-bit unsigned immediate.
///   For atomics it holds the ordering bits (`aq << 1 | rl`). For `fence` it
///   holds `pred << 4 | succ`. For `Illegal` it holds the raw bits.
/// - `len` is 2 for compressed encodings and 4 otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inst {
    pub op: Op,
    pub rd: u8,
    pub rs1: u8,
    pub rs2: u8,
    pub len: u8,
    pub imm: i64,
}

impl Inst {
    pub const fn new(op: Op, rd: u8, rs1: u8, rs2: u8, imm: i64) -> Inst {
        Inst { op, rd, rs1, rs2, len: 4, imm }
    }

    pub const fn illegal(raw: u32, len: u8) -> Inst {
        Inst { op: Op::Illegal, rd: 0, rs1: 0, rs2: 0, len, imm: raw as i64 }
    }

    /// Copy of this instruction with operand fields that the format does
    /// not use cleared, so two decodings of equivalent bits compare equal.
    pub fn normalized(mut self) -> Inst {
        match self.op.fmt() {
            Fmt::R | Fmt::SfenceVma => {
                self.imm = 0;
                if self.op == Op::SfenceVma {
                    self.rd = 0;
                }
            }
            Fmt::I | Fmt::Shift32 | Fmt::Shift64 | Fmt::Load | Fmt::Jalr => self.rs2 = 0,
            Fmt::Store | Fmt::Branch => self.rd = 0,
            Fmt::U | Fmt::J => {
                self.rs1 = 0;
                self.rs2 = 0;
            }
            Fmt::Csr | Fmt::CsrI => self.rs2 = 0,
            Fmt::Amo => {}
            Fmt::Lr => self.rs2 = 0,
            Fmt::None => {
                if self.op != Op::Illegal {
                    self.rd = 0;
                    self.rs1 = 0;
                    self.rs2 = 0;
                    self.imm = 0;
                }
            }
            Fmt::Fence => {
                self.rd = 0;
                self.rs1 = 0;
                self.rs2 = 0;
                self.imm &= 0xff;
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_order_matches_enum() {
        for (idx, e) in OPS.iter().enumerate() {
            assert_eq!(e.0 as usize, idx, "{}", e.1);
        }
    }

    #[test]
    fn names_are_unique() {
        for (a, ea) in OPS.iter().enumerate() {
            for eb in &OPS[a + 1..] {
                assert_ne!(ea.1, eb.1);
            }
            assert_eq!(Op::from_name(ea.1), Some(ea.0));
        }
    }
}
