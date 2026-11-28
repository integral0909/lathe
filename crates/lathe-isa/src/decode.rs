//! Instruction decoding for 32-bit and compressed (RVC) encodings.

use crate::op::{Inst, Op};

#[inline]
fn bits(x: u32, hi: u32, lo: u32) -> u32 {
    (x >> lo) & ((1u32 << (hi - lo + 1)) - 1)
}

#[inline]
fn sext(v: u64, width: u32) -> i64 {
    let shift = 64 - width;
    ((v << shift) as i64) >> shift
}

/// Length in bytes of the instruction whose low 16 bits are `lo16`.
/// Returns 2 or 4; longer encodings are not supported and report 4.
#[inline]
pub fn inst_len(lo16: u16) -> u8 {
    if lo16 & 3 == 3 {
        4
    } else {
        2
    }
}

/// Decode either a compressed or a 32-bit instruction. For compressed
/// instructions only the low 16 bits of `raw` are used.
#[inline]
pub fn decode(raw: u32) -> Inst {
    if raw & 3 == 3 {
        decode32(raw)
    } else {
        decode16(raw as u16)
    }
}

/// Decode a 32-bit instruction.
pub fn decode32(x: u32) -> Inst {
    let opcode = x & 0x7f;
    let rd = bits(x, 11, 7) as u8;
    let rs1 = bits(x, 19, 15) as u8;
    let rs2 = bits(x, 24, 20) as u8;
    let f3 = bits(x, 14, 12);
    let f7 = bits(x, 31, 25);
    let imm_i = sext((x >> 20) as u64, 12);
    let imm_s = sext(((bits(x, 31, 25) << 5) | bits(x, 11, 7)) as u64, 12);
    let imm_b = sext(
        ((bits(x, 31, 31) << 12) | (bits(x, 7, 7) << 11) | (bits(x, 30, 25) << 5) | (bits(x, 11, 8) << 1)) as u64,
        13,
    );
    let imm_u = (x & 0xffff_f000) as i32 as i64;
    let imm_j = sext(
        ((bits(x, 31, 31) << 20) | (bits(x, 19, 12) << 12) | (bits(x, 20, 20) << 11) | (bits(x, 30, 21) << 1)) as u64,
        21,
    );
    let ill = Inst::illegal(x, 4);
    let mk = |op: Op, imm: i64| Inst::new(op, rd, rs1, rs2, imm);
    let mk_i = |op: Op| Inst::new(op, rd, rs1, 0, imm_i);
    match opcode {
        0x37 => Inst::new(Op::Lui, rd, 0, 0, imm_u),
        0x17 => Inst::new(Op::Auipc, rd, 0, 0, imm_u),
        0x6f => Inst::new(Op::Jal, rd, 0, 0, imm_j),
        0x67 if f3 == 0 => mk_i(Op::Jalr),
        0x63 => {
            let op = match f3 {
                0 => Op::Beq,
                1 => Op::Bne,
                4 => Op::Blt,
                5 => Op::Bge,
                6 => Op::Bltu,
                7 => Op::Bgeu,
                _ => return ill,
            };
            Inst::new(op, 0, rs1, rs2, imm_b)
        }
        0x03 => {
            let op = match f3 {
                0 => Op::Lb,
                1 => Op::Lh,
                2 => Op::Lw,
                3 => Op::Ld,
                4 => Op::Lbu,
                5 => Op::Lhu,
                6 => Op::Lwu,
                _ => return ill,
            };
            mk_i(op)
        }
        0x23 => {
            let op = match f3 {
                0 => Op::Sb,
                1 => Op::Sh,
                2 => Op::Sw,
                3 => Op::Sd,
                _ => return ill,
            };
            Inst::new(op, 0, rs1, rs2, imm_s)
        }
        0x13 => match f3 {
            0 => mk_i(Op::Addi),
            2 => mk_i(Op::Slti),
            3 => mk_i(Op::Sltiu),
            4 => mk_i(Op::Xori),
            6 => mk_i(Op::Ori),
            7 => mk_i(Op::Andi),
            1 | 5 => {
                let shamt = bits(x, 25, 20) as i64;
                let op = match (f3, bits(x, 31, 26)) {
                    (1, 0) => Op::Slli,
                    (5, 0) => Op::Srli,
                    (5, 0x10) => Op::Srai,
                    _ => return ill,
                };
                Inst::new(op, rd, rs1, 0, shamt)
            }
            _ => ill,
        },
        0x1b => match f3 {
            0 => mk_i(Op::Addiw),
            1 | 5 => {
                let shamt = bits(x, 24, 20) as i64;
                let op = match (f3, f7) {
                    (1, 0) => Op::Slliw,
                    (5, 0) => Op::Srliw,
                    (5, 0x20) => Op::Sraiw,
                    _ => return ill,
                };
                Inst::new(op, rd, rs1, 0, shamt)
            }
            _ => ill,
        },
        0x33 => {
            let op = match (f7, f3) {
                (0, 0) => Op::Add,
                (0x20, 0) => Op::Sub,
                (0, 1) => Op::Sll,
                (0, 2) => Op::Slt,
                (0, 3) => Op::Sltu,
                (0, 4) => Op::Xor,
                (0, 5) => Op::Srl,
                (0x20, 5) => Op::Sra,
                (0, 6) => Op::Or,
                (0, 7) => Op::And,
                (1, 0) => Op::Mul,
                (1, 1) => Op::Mulh,
                (1, 2) => Op::Mulhsu,
                (1, 3) => Op::Mulhu,
                (1, 4) => Op::Div,
                (1, 5) => Op::Divu,
                (1, 6) => Op::Rem,
                (1, 7) => Op::Remu,
                _ => return ill,
            };
            mk(op, 0)
        }
        0x3b => {
            let op = match (f7, f3) {
                (0, 0) => Op::Addw,
                (0x20, 0) => Op::Subw,
                (0, 1) => Op::Sllw,
                (0, 5) => Op::Srlw,
                (0x20, 5) => Op::Sraw,
                (1, 0) => Op::Mulw,
                (1, 4) => Op::Divw,
                (1, 5) => Op::Divuw,
                (1, 6) => Op::Remw,
                (1, 7) => Op::Remuw,
                _ => return ill,
            };
            mk(op, 0)
        }
        0x2f => {
            let f5 = bits(x, 31, 27);
            let aqrl = bits(x, 26, 25) as i64;
            let op = match (f3, f5) {
                (2, 0x02) if rs2 == 0 => Op::LrW,
                (2, 0x03) => Op::ScW,
                (2, 0x01) => Op::AmoswapW,
                (2, 0x00) => Op::AmoaddW,
                (2, 0x04) => Op::AmoxorW,
                (2, 0x0c) => Op::AmoandW,
                (2, 0x08) => Op::AmoorW,
                (2, 0x10) => Op::AmominW,
                (2, 0x14) => Op::AmomaxW,
                (2, 0x18) => Op::AmominuW,
                (2, 0x1c) => Op::AmomaxuW,
                (3, 0x02) if rs2 == 0 => Op::LrD,
                (3, 0x03) => Op::ScD,
                (3, 0x01) => Op::AmoswapD,
                (3, 0x00) => Op::AmoaddD,
                (3, 0x04) => Op::AmoxorD,
                (3, 0x0c) => Op::AmoandD,
                (3, 0x08) => Op::AmoorD,
                (3, 0x10) => Op::AmominD,
                (3, 0x14) => Op::AmomaxD,
                (3, 0x18) => Op::AmominuD,
                (3, 0x1c) => Op::AmomaxuD,
                _ => return ill,
            };
            mk(op, aqrl)
        }
        0x0f => match f3 {
            // FENCE ignores rd/rs1 and fm as the base spec allows.
            0 => Inst::new(Op::Fence, 0, 0, 0, ((x >> 20) & 0xff) as i64),
            1 => Inst::new(Op::FenceI, 0, 0, 0, 0),
            _ => ill,
        },
        0x73 => match f3 {
            0 => match x {
                0x0000_0073 => Inst::new(Op::Ecall, 0, 0, 0, 0),
                0x0010_0073 => Inst::new(Op::Ebreak, 0, 0, 0, 0),
                0x1020_0073 => Inst::new(Op::Sret, 0, 0, 0, 0),
                0x3020_0073 => Inst::new(Op::Mret, 0, 0, 0, 0),
                0x1050_0073 => Inst::new(Op::Wfi, 0, 0, 0, 0),
                _ if f7 == 0x09 && rd == 0 => Inst::new(Op::SfenceVma, 0, rs1, rs2, 0),
                _ => ill,
            },
            1..=3 | 5..=7 => {
                let op = match f3 {
                    1 => Op::Csrrw,
                    2 => Op::Csrrs,
                    3 => Op::Csrrc,
                    5 => Op::Csrrwi,
                    6 => Op::Csrrsi,
                    _ => Op::Csrrci,
                };
                Inst::new(op, rd, rs1, 0, (x >> 20) as i64)
            }
            _ => ill,
        },
        _ => ill,
    }
}

/// Decode a 16-bit compressed instruction into its 32-bit equivalent.
pub fn decode16(h: u16) -> Inst {
    let x = h as u32;
    let ill = Inst::illegal(x, 2);
    let q = x & 3;
    let f3 = bits(x, 15, 13);
    let rd = bits(x, 11, 7) as u8;
    let rs2 = bits(x, 6, 2) as u8;
    let rdp = (bits(x, 4, 2) + 8) as u8;
    let rs1p = (bits(x, 9, 7) + 8) as u8;
    let imm6 = sext(((bits(x, 12, 12) << 5) | bits(x, 6, 2)) as u64, 6);
    let c = |op: Op, rd: u8, rs1: u8, rs2: u8, imm: i64| Inst { op, rd, rs1, rs2, len: 2, imm };
    match (q, f3) {
        (0, 0) => {
            let nzuimm = (bits(x, 12, 11) << 4) | (bits(x, 10, 7) << 6) | (bits(x, 6, 6) << 2) | (bits(x, 5, 5) << 3);
            if nzuimm == 0 {
                return ill;
            }
            c(Op::Addi, rdp, 2, 0, nzuimm as i64)
        }
        (0, 2) => {
            let off = (bits(x, 12, 10) << 3) | (bits(x, 6, 6) << 2) | (bits(x, 5, 5) << 6);
            c(Op::Lw, rdp, rs1p, 0, off as i64)
        }
        (0, 3) => {
            let off = (bits(x, 12, 10) << 3) | (bits(x, 6, 5) << 6);
            c(Op::Ld, rdp, rs1p, 0, off as i64)
        }
        (0, 6) => {
            let off = (bits(x, 12, 10) << 3) | (bits(x, 6, 6) << 2) | (bits(x, 5, 5) << 6);
            c(Op::Sw, 0, rs1p, rdp, off as i64)
        }
        (0, 7) => {
            let off = (bits(x, 12, 10) << 3) | (bits(x, 6, 5) << 6);
            c(Op::Sd, 0, rs1p, rdp, off as i64)
        }
        (1, 0) => c(Op::Addi, rd, rd, 0, imm6),
        (1, 1) => {
            if rd == 0 {
                return ill;
            }
            c(Op::Addiw, rd, rd, 0, imm6)
        }
        (1, 2) => c(Op::Addi, rd, 0, 0, imm6),
        (1, 3) => {
            if rd == 2 {
                let imm = sext(
                    ((bits(x, 12, 12) << 9)
                        | (bits(x, 6, 6) << 4)
                        | (bits(x, 5, 5) << 6)
                        | (bits(x, 4, 3) << 7)
                        | (bits(x, 2, 2) << 5)) as u64,
                    10,
                );
                if imm == 0 {
                    return ill;
                }
                c(Op::Addi, 2, 2, 0, imm)
            } else {
                if imm6 == 0 {
                    return ill;
                }
                c(Op::Lui, rd, 0, 0, imm6 << 12)
            }
        }
        (1, 4) => {
            let shamt = ((bits(x, 12, 12) << 5) | bits(x, 6, 2)) as i64;
            match bits(x, 11, 10) {
                0 => c(Op::Srli, rs1p, rs1p, 0, shamt),
                1 => c(Op::Srai, rs1p, rs1p, 0, shamt),
                2 => c(Op::Andi, rs1p, rs1p, 0, imm6),
                _ => {
                    let op = match (bits(x, 12, 12), bits(x, 6, 5)) {
                        (0, 0) => Op::Sub,
                        (0, 1) => Op::Xor,
                        (0, 2) => Op::Or,
                        (0, 3) => Op::And,
                        (1, 0) => Op::Subw,
                        (1, 1) => Op::Addw,
                        _ => return ill,
                    };
                    c(op, rs1p, rs1p, rdp, 0)
                }
            }
        }
        (1, 5) => {
            let imm = sext(
                ((bits(x, 12, 12) << 11)
                    | (bits(x, 11, 11) << 4)
                    | (bits(x, 10, 9) << 8)
                    | (bits(x, 8, 8) << 10)
                    | (bits(x, 7, 7) << 6)
                    | (bits(x, 6, 6) << 7)
                    | (bits(x, 5, 3) << 1)
                    | (bits(x, 2, 2) << 5)) as u64,
                12,
            );
            c(Op::Jal, 0, 0, 0, imm)
        }
        (1, 6) | (1, 7) => {
            let imm = sext(
                ((bits(x, 12, 12) << 8)
                    | (bits(x, 11, 10) << 3)
                    | (bits(x, 6, 5) << 6)
                    | (bits(x, 4, 3) << 1)
                    | (bits(x, 2, 2) << 5)) as u64,
                9,
            );
            let op = if f3 == 6 { Op::Beq } else { Op::Bne };
            c(op, 0, rs1p, 0, imm)
        }
        (2, 0) => {
            let shamt = ((bits(x, 12, 12) << 5) | bits(x, 6, 2)) as i64;
            c(Op::Slli, rd, rd, 0, shamt)
        }
        (2, 2) => {
            if rd == 0 {
                return ill;
            }
            let off = (bits(x, 12, 12) << 5) | (bits(x, 6, 4) << 2) | (bits(x, 3, 2) << 6);
            c(Op::Lw, rd, 2, 0, off as i64)
        }
        (2, 3) => {
            if rd == 0 {
                return ill;
            }
            let off = (bits(x, 12, 12) << 5) | (bits(x, 6, 5) << 3) | (bits(x, 4, 2) << 6);
            c(Op::Ld, rd, 2, 0, off as i64)
        }
        (2, 4) => {
            let hi = bits(x, 12, 12);
            match (hi, rd, rs2) {
                (0, 0, 0) => ill,
                (0, _, 0) => c(Op::Jalr, 0, rd, 0, 0),
                (0, _, _) => c(Op::Add, rd, 0, rs2, 0),
                (_, 0, 0) => c(Op::Ebreak, 0, 0, 0, 0),
                (_, _, 0) => c(Op::Jalr, 1, rd, 0, 0),
                _ => c(Op::Add, rd, rd, rs2, 0),
            }
        }
        (2, 6) => {
            let off = (bits(x, 12, 9) << 2) | (bits(x, 8, 7) << 6);
            c(Op::Sw, 0, 2, rs2, off as i64)
        }
        (2, 7) => {
            let off = (bits(x, 12, 10) << 3) | (bits(x, 9, 7) << 6);
            c(Op::Sd, 0, 2, rs2, off as i64)
        }
        _ => ill,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_encodings() {
        assert_eq!(decode32(0x0000_0013), Inst::new(Op::Addi, 0, 0, 0, 0));
        assert_eq!(decode32(0x0010_0513), Inst::new(Op::Addi, 10, 0, 0, 1));
        assert_eq!(decode32(0x1234_5537), Inst::new(Op::Lui, 10, 0, 0, 0x1234_5000));
        assert_eq!(decode32(0x0000_8067), Inst::new(Op::Jalr, 0, 1, 0, 0));
        assert_eq!(decode32(0xfff0_0513), Inst::new(Op::Addi, 10, 0, 0, -1));
        assert_eq!(decode32(0x00b5_0533), Inst::new(Op::Add, 10, 10, 11, 0));
        assert_eq!(decode32(0x4000_0033).op, Op::Sub);
        assert_eq!(decode32(0x0000_0073).op, Op::Ecall);
        assert_eq!(decode32(0x3020_0073).op, Op::Mret);
        assert_eq!(decode32(0x3000_2573), Inst::new(Op::Csrrs, 10, 0, 0, 0x300));
        assert_eq!(decode32(0xffff_ffff).op, Op::Illegal);
        assert_eq!(decode32(0).op, Op::Illegal);
    }

    #[test]
    fn known_compressed() {
        let li = decode16(0x4505);
        assert_eq!((li.op, li.rd, li.rs1, li.imm, li.len), (Op::Addi, 10, 0, 1, 2));
        let ret = decode16(0x8082);
        assert_eq!((ret.op, ret.rd, ret.rs1, ret.imm), (Op::Jalr, 0, 1, 0));
        assert_eq!(decode16(0x0001).op, Op::Addi); // c.nop
        assert_eq!(decode16(0x9002).op, Op::Ebreak);
        assert_eq!(decode16(0x0000).op, Op::Illegal);
        // c.addi16sp sp, -16 => 0x7139 is addi sp,sp,-64
        let a = decode16(0x7139);
        assert_eq!((a.op, a.rd, a.rs1, a.imm), (Op::Addi, 2, 2, -64));
        // c.sdsp ra, 8(sp) => 0xe406
        let s = decode16(0xe406);
        assert_eq!((s.op, s.rs1, s.rs2, s.imm), (Op::Sd, 2, 1, 8));
    }
}
