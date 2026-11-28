//! Disassembly to GNU-style assembly text.

use crate::op::{Fmt, Inst, Op};
use crate::reg::{csr_name, reg_name};

/// Disassembly options.
#[derive(Clone, Copy, Debug)]
pub struct Style {
    /// Print pseudo-instructions (`li`, `mv`, `ret`, ...) where they apply.
    pub aliases: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style { aliases: true }
    }
}

fn csr(n: i64) -> String {
    match csr_name(n as u16) {
        Some(s) => s.to_string(),
        None => format!("{:#x}", n),
    }
}

fn fence_set(bits: i64) -> String {
    let mut s = String::new();
    for (b, c) in [(8, 'i'), (4, 'o'), (2, 'r'), (1, 'w')] {
        if bits & b != 0 {
            s.push(c);
        }
    }
    if s.is_empty() {
        s.push('0');
    }
    s
}

fn amo_suffix(aqrl: i64) -> &'static str {
    match aqrl & 3 {
        0 => "",
        1 => ".rl",
        2 => ".aq",
        _ => ".aqrl",
    }
}

fn target(pc: u64, off: i64) -> String {
    format!("{:#x}", pc.wrapping_add(off as u64))
}

fn join(m: &str, ops: &[String]) -> String {
    if ops.is_empty() {
        m.to_string()
    } else {
        format!("{:<7} {}", m, ops.join(","))
    }
}

/// Disassemble one instruction located at `pc`. Branch and jump targets
/// are printed as absolute addresses.
pub fn disasm(inst: &Inst, pc: u64, style: Style) -> String {
    let r = |x: u8| reg_name(x).to_string();
    let (rd, rs1, rs2, imm) = (inst.rd, inst.rs1, inst.rs2, inst.imm);
    let op = inst.op;
    if style.aliases {
        if let Some(s) = alias(inst, pc) {
            return s;
        }
    }
    let name = op.name();
    match op.fmt() {
        Fmt::R => join(name, &[r(rd), r(rs1), r(rs2)]),
        Fmt::I | Fmt::Shift32 | Fmt::Shift64 => join(name, &[r(rd), r(rs1), imm.to_string()]),
        Fmt::Load | Fmt::Jalr => join(name, &[r(rd), format!("{}({})", imm, r(rs1))]),
        Fmt::Store => join(name, &[r(rs2), format!("{}({})", imm, r(rs1))]),
        Fmt::Branch => join(name, &[r(rs1), r(rs2), target(pc, imm)]),
        Fmt::U => join(name, &[r(rd), format!("{:#x}", (imm >> 12) as u64 & 0xfffff)]),
        Fmt::J => join(name, &[r(rd), target(pc, imm)]),
        Fmt::Csr => join(name, &[r(rd), csr(imm), r(rs1)]),
        Fmt::CsrI => join(name, &[r(rd), csr(imm), rs1.to_string()]),
        Fmt::Amo => {
            let m = format!("{}{}", name, amo_suffix(imm));
            join(&m, &[r(rd), r(rs2), format!("({})", r(rs1))])
        }
        Fmt::Lr => {
            let m = format!("{}{}", name, amo_suffix(imm));
            join(&m, &[r(rd), format!("({})", r(rs1))])
        }
        Fmt::None => {
            if op == Op::Illegal {
                if inst.len == 2 {
                    format!(".half   {:#06x}", imm as u16)
                } else {
                    format!(".word   {:#010x}", imm as u32)
                }
            } else {
                name.to_string()
            }
        }
        Fmt::Fence => join(name, &[fence_set(imm >> 4), fence_set(imm & 15)]),
        Fmt::SfenceVma => join(name, &[r(rs1), r(rs2)]),
    }
}

fn alias(inst: &Inst, pc: u64) -> Option<String> {
    let r = |x: u8| reg_name(x).to_string();
    let (rd, rs1, rs2, imm) = (inst.rd, inst.rs1, inst.rs2, inst.imm);
    Some(match inst.op {
        Op::Addi if rd == 0 && rs1 == 0 && imm == 0 => "nop".into(),
        Op::Addi if rs1 == 0 => join("li", &[r(rd), imm.to_string()]),
        Op::Addi if imm == 0 => join("mv", &[r(rd), r(rs1)]),
        Op::Add if rs1 == 0 && rd != 0 => join("mv", &[r(rd), r(rs2)]),
        Op::Xori if imm == -1 => join("not", &[r(rd), r(rs1)]),
        Op::Sub if rs1 == 0 => join("neg", &[r(rd), r(rs2)]),
        Op::Subw if rs1 == 0 => join("negw", &[r(rd), r(rs2)]),
        Op::Addiw if imm == 0 => join("sext.w", &[r(rd), r(rs1)]),
        Op::Sltiu if imm == 1 => join("seqz", &[r(rd), r(rs1)]),
        Op::Sltu if rs1 == 0 => join("snez", &[r(rd), r(rs2)]),
        Op::Slt if rs2 == 0 => join("sltz", &[r(rd), r(rs1)]),
        Op::Slt if rs1 == 0 => join("sgtz", &[r(rd), r(rs2)]),
        Op::Beq if rs2 == 0 => join("beqz", &[r(rs1), target(pc, imm)]),
        Op::Bne if rs2 == 0 => join("bnez", &[r(rs1), target(pc, imm)]),
        Op::Blt if rs2 == 0 => join("bltz", &[r(rs1), target(pc, imm)]),
        Op::Bge if rs2 == 0 => join("bgez", &[r(rs1), target(pc, imm)]),
        Op::Blt if rs1 == 0 => join("bgtz", &[r(rs2), target(pc, imm)]),
        Op::Bge if rs1 == 0 => join("blez", &[r(rs2), target(pc, imm)]),
        Op::Jal if rd == 0 => join("j", &[target(pc, imm)]),
        Op::Jal if rd == 1 => join("jal", &[target(pc, imm)]),
        Op::Jalr if rd == 0 && rs1 == 1 && imm == 0 => "ret".into(),
        Op::Jalr if rd == 0 && imm == 0 => join("jr", &[r(rs1)]),
        Op::Jalr if rd == 1 && imm == 0 => join("jalr", &[r(rs1)]),
        Op::Csrrs if rs1 == 0 => match imm {
            0xc00 => join("rdcycle", &[r(rd)]),
            0xc01 => join("rdtime", &[r(rd)]),
            0xc02 => join("rdinstret", &[r(rd)]),
            _ => join("csrr", &[r(rd), csr(imm)]),
        },
        Op::Csrrw if rd == 0 => join("csrw", &[csr(imm), r(rs1)]),
        Op::Csrrs if rd == 0 => join("csrs", &[csr(imm), r(rs1)]),
        Op::Csrrc if rd == 0 => join("csrc", &[csr(imm), r(rs1)]),
        Op::Csrrwi if rd == 0 => join("csrwi", &[csr(imm), rs1.to_string()]),
        Op::Csrrsi if rd == 0 => join("csrsi", &[csr(imm), rs1.to_string()]),
        Op::Csrrci if rd == 0 => join("csrci", &[csr(imm), rs1.to_string()]),
        Op::Fence if imm == 0xff => "fence".into(),
        Op::SfenceVma if rs1 == 0 && rs2 == 0 => "sfence.vma".into(),
        Op::SfenceVma if rs2 == 0 => join("sfence.vma", &[r(rs1)]),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::{decode16, decode32};

    fn d(raw: u32) -> String {
        disasm(&decode32(raw), 0x8000_0000, Style::default())
    }

    #[test]
    fn samples() {
        assert_eq!(d(0x0000_0013), "nop");
        assert_eq!(d(0x0010_0513), "li      a0,1");
        assert_eq!(d(0x0000_8067), "ret");
        assert_eq!(d(0x1234_5537), "lui     a0,0x12345");
        assert_eq!(d(0x00b5_0533), "add     a0,a0,a1");
        assert_eq!(d(0x3000_2573), "csrr    a0,mstatus");
        assert_eq!(d(0x0000_006f), "j       0x80000000");
        let raw = disasm(&decode32(0x0010_0513), 0, Style { aliases: false });
        assert_eq!(raw, "addi    a0,zero,1");
        assert_eq!(disasm(&decode16(0x8082), 0, Style::default()), "ret");
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use crate::op::Inst;

    fn d(i: Inst) -> String {
        disasm(&i, 0x1000, Style::default())
    }

    fn raw(i: Inst) -> String {
        disasm(&i, 0x1000, Style { aliases: false })
    }

    #[test]
    fn formats() {
        assert_eq!(raw(Inst::new(Op::Ld, 10, 2, 0, -8)), "ld      a0,-8(sp)");
        assert_eq!(raw(Inst::new(Op::Sd, 0, 2, 1, 16)), "sd      ra,16(sp)");
        assert_eq!(raw(Inst::new(Op::Beq, 0, 10, 11, -4)), "beq     a0,a1,0xffc");
        assert_eq!(raw(Inst::new(Op::Csrrwi, 5, 3, 0, 0x340)), "csrrwi  t0,mscratch,3");
        assert_eq!(raw(Inst::new(Op::Csrrs, 5, 0, 0, 0x7c0)), "csrrs   t0,0x7c0,zero");
        assert_eq!(raw(Inst::new(Op::AmoaddW, 10, 12, 11, 3)), "amoadd.w.aqrl a0,a1,(a2)");
        assert_eq!(raw(Inst::new(Op::LrD, 10, 12, 0, 2)), "lr.d.aq a0,(a2)");
        assert_eq!(raw(Inst::new(Op::Fence, 0, 0, 0, 0x31)), "fence   rw,w");
        assert_eq!(raw(Inst::new(Op::SfenceVma, 0, 10, 11, 0)), "sfence.vma a0,a1");
        assert_eq!(raw(Inst::new(Op::Auipc, 10, 0, 0, -4096)), "auipc   a0,0xfffff");
        assert_eq!(raw(Inst::illegal(0xffff_ffff, 4)), ".word   0xffffffff");
        assert_eq!(raw(Inst::illegal(0, 2)), ".half   0x0000");
    }

    #[test]
    fn aliases() {
        assert_eq!(d(Inst::new(Op::Xori, 10, 11, 0, -1)), "not     a0,a1");
        assert_eq!(d(Inst::new(Op::Sub, 10, 0, 11, 0)), "neg     a0,a1");
        assert_eq!(d(Inst::new(Op::Sltiu, 10, 11, 0, 1)), "seqz    a0,a1");
        assert_eq!(d(Inst::new(Op::Bge, 0, 0, 11, 8)), "blez    a1,0x1008");
        assert_eq!(d(Inst::new(Op::Blt, 0, 0, 11, 8)), "bgtz    a1,0x1008");
        assert_eq!(d(Inst::new(Op::Jal, 1, 0, 0, 16)), "jal     0x1010");
        assert_eq!(d(Inst::new(Op::Jalr, 1, 5, 0, 0)), "jalr    t0");
        assert_eq!(d(Inst::new(Op::Csrrw, 0, 5, 0, 0x305)), "csrw    mtvec,t0");
        assert_eq!(d(Inst::new(Op::Csrrs, 10, 0, 0, 0xc01)), "rdtime  a0");
        assert_eq!(d(Inst::new(Op::Addiw, 10, 11, 0, 0)), "sext.w  a0,a1");
        assert_eq!(d(Inst::new(Op::Fence, 0, 0, 0, 0xff)), "fence");
    }
}
