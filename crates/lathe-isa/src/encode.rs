//! Instruction encoding: 32-bit forms and compression to RVC.

use crate::op::{Fmt, Inst, Op};
use std::fmt;

/// Why an instruction could not be encoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EncodeError {
    /// An immediate does not fit its field.
    ImmRange { what: &'static str, value: i64, min: i64, max: i64 },
    /// An immediate has bits set below the required alignment.
    ImmAlign { what: &'static str, value: i64, align: i64 },
    /// A register number above 31.
    BadReg(u8),
    /// `Illegal` cannot be encoded.
    Illegal,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EncodeError::ImmRange { what, value, min, max } => {
                write!(f, "{what} {value} out of range [{min}, {max}]")
            }
            EncodeError::ImmAlign { what, value, align } => {
                write!(f, "{what} {value} is not a multiple of {align}")
            }
            EncodeError::BadReg(r) => write!(f, "bad register number {r}"),
            EncodeError::Illegal => write!(f, "cannot encode an illegal instruction"),
        }
    }
}

impl std::error::Error for EncodeError {}

fn check(what: &'static str, v: i64, min: i64, max: i64) -> Result<u32, EncodeError> {
    if v < min || v > max {
        Err(EncodeError::ImmRange { what, value: v, min, max })
    } else {
        Ok(v as u32)
    }
}

fn align(what: &'static str, v: i64, a: i64) -> Result<(), EncodeError> {
    if v % a != 0 {
        Err(EncodeError::ImmAlign { what, value: v, align: a })
    } else {
        Ok(())
    }
}

/// Encode an instruction to its 32-bit form.
pub fn encode32(inst: &Inst) -> Result<u32, EncodeError> {
    for r in [inst.rd, inst.rs1, inst.rs2] {
        if r > 31 {
            return Err(EncodeError::BadReg(r));
        }
    }
    let op = inst.op;
    if op == Op::Illegal {
        return Err(EncodeError::Illegal);
    }
    let m = op.match_bits();
    let rd = (inst.rd as u32) << 7;
    let rs1 = (inst.rs1 as u32) << 15;
    let rs2 = (inst.rs2 as u32) << 20;
    let imm = inst.imm;
    Ok(match op.fmt() {
        Fmt::R => m | rd | rs1 | rs2,
        Fmt::I | Fmt::Load | Fmt::Jalr => {
            let v = check("immediate", imm, -2048, 2047)?;
            m | rd | rs1 | (v << 20)
        }
        Fmt::Shift64 => m | rd | rs1 | (check("shift amount", imm, 0, 63)? << 20),
        Fmt::Shift32 => m | rd | rs1 | (check("shift amount", imm, 0, 31)? << 20),
        Fmt::Store => {
            let v = check("offset", imm, -2048, 2047)?;
            m | rs1 | rs2 | ((v & 0x1f) << 7) | (((v >> 5) & 0x7f) << 25)
        }
        Fmt::Branch => {
            align("branch offset", imm, 2)?;
            let v = check("branch offset", imm, -4096, 4094)?;
            m | rs1
                | rs2
                | (((v >> 11) & 1) << 7)
                | (((v >> 1) & 0xf) << 8)
                | (((v >> 5) & 0x3f) << 25)
                | (((v >> 12) & 1) << 31)
        }
        Fmt::U => {
            align("upper immediate", imm, 4096)?;
            // Accept both the sign-extended form and the zero-extended 32-bit form.
            let v = if (0..=0xffff_ffff).contains(&imm) { imm as u32 as i32 as i64 } else { imm };
            check("upper immediate", v, -(1 << 31), (1 << 31) - 1)?;
            m | rd | (v as u32 & 0xffff_f000)
        }
        Fmt::J => {
            align("jump offset", imm, 2)?;
            let v = check("jump offset", imm, -(1 << 20), (1 << 20) - 2)?;
            m | rd
                | (((v >> 12) & 0xff) << 12)
                | (((v >> 11) & 1) << 20)
                | (((v >> 1) & 0x3ff) << 21)
                | (((v >> 20) & 1) << 31)
        }
        Fmt::Csr => m | rd | rs1 | (check("CSR number", imm, 0, 4095)? << 20),
        Fmt::CsrI => m | rd | rs1 | (check("CSR number", imm, 0, 4095)? << 20),
        Fmt::Amo => m | rd | rs1 | rs2 | ((imm as u32 & 3) << 25),
        Fmt::Lr => m | rd | rs1 | ((imm as u32 & 3) << 25),
        Fmt::None => m,
        Fmt::Fence => m | (check("fence set", imm, 0, 255)? << 20),
        Fmt::SfenceVma => m | rs1 | rs2,
    })
}

#[inline]
fn is_c_reg(r: u8) -> bool {
    (8..16).contains(&r)
}

#[inline]
fn cr(r: u8) -> u16 {
    (r - 8) as u16
}

fn fits(v: i64, lo: i64, hi: i64) -> bool {
    (lo..=hi).contains(&v)
}

fn imm6(v: i64) -> u16 {
    let v = v as u16;
    (((v >> 5) & 1) << 12) | ((v & 0x1f) << 2)
}

fn cj_imm(v: i64) -> u16 {
    let v = v as u16;
    (((v >> 11) & 1) << 12)
        | (((v >> 4) & 1) << 11)
        | (((v >> 8) & 3) << 9)
        | (((v >> 10) & 1) << 8)
        | (((v >> 6) & 1) << 7)
        | (((v >> 7) & 1) << 6)
        | (((v >> 1) & 7) << 3)
        | (((v >> 5) & 1) << 2)
}

fn cb_imm(v: i64) -> u16 {
    let v = v as u16;
    (((v >> 8) & 1) << 12)
        | (((v >> 3) & 3) << 10)
        | (((v >> 6) & 3) << 5)
        | (((v >> 1) & 3) << 3)
        | (((v >> 5) & 1) << 2)
}

/// Try to find a 16-bit encoding with the same effect as `inst`.
pub fn compress(inst: &Inst) -> Option<u16> {
    let (rd, rs1, rs2, imm) = (inst.rd, inst.rs1, inst.rs2, inst.imm);
    match inst.op {
        Op::Addi => {
            if rd == 0 && rs1 == 0 && imm == 0 {
                return Some(0x0001); // c.nop
            }
            if rd == 0 {
                return None;
            }
            if rs1 == 2 && is_c_reg(rd) && imm > 0 && imm < 1024 && imm % 4 == 0 {
                let v = imm as u16;
                return Some(
                    (((v >> 4) & 3) << 11)
                        | (((v >> 6) & 0xf) << 7)
                        | (((v >> 2) & 1) << 6)
                        | (((v >> 3) & 1) << 5)
                        | (cr(rd) << 2),
                );
            }
            if rd == 2 && rs1 == 2 && imm != 0 && imm % 16 == 0 && fits(imm, -512, 496) {
                let v = imm as u16;
                return Some(
                    0x6101
                        | (((v >> 9) & 1) << 12)
                        | (((v >> 4) & 1) << 6)
                        | (((v >> 6) & 1) << 5)
                        | (((v >> 7) & 3) << 3)
                        | (((v >> 5) & 1) << 2),
                );
            }
            if rd == rs1 && imm != 0 && fits(imm, -32, 31) {
                return Some(0x0001 | ((rd as u16) << 7) | imm6(imm));
            }
            if rs1 == 0 && fits(imm, -32, 31) {
                return Some(0x4001 | ((rd as u16) << 7) | imm6(imm));
            }
            if rs1 != 0 && rs1 != rd && imm == 0 {
                return Some(0x8002 | ((rd as u16) << 7) | ((rs1 as u16) << 2)); // c.mv
            }
            None
        }
        Op::Addiw => {
            if rd != 0 && rd == rs1 && fits(imm, -32, 31) {
                Some(0x2001 | ((rd as u16) << 7) | imm6(imm))
            } else {
                None
            }
        }
        Op::Lui => {
            if rd == 0 || rd == 2 || imm % 4096 != 0 {
                return None;
            }
            let hi = imm >> 12;
            if hi != 0 && fits(hi, -32, 31) {
                Some(0x6001 | ((rd as u16) << 7) | imm6(hi))
            } else {
                None
            }
        }
        Op::Slli => {
            if rd != 0 && rd == rs1 && imm > 0 && imm < 64 {
                Some(0x0002 | ((rd as u16) << 7) | imm6(imm))
            } else {
                None
            }
        }
        Op::Srli | Op::Srai => {
            if is_c_reg(rd) && rd == rs1 && imm > 0 && imm < 64 {
                let f = if inst.op == Op::Srli { 0x8001 } else { 0x8401 };
                Some(f | (cr(rd) << 7) | imm6(imm))
            } else {
                None
            }
        }
        Op::Andi => {
            if is_c_reg(rd) && rd == rs1 && fits(imm, -32, 31) {
                Some(0x8801 | (cr(rd) << 7) | imm6(imm))
            } else {
                None
            }
        }
        Op::Add => {
            if rd == 0 {
                return None;
            }
            if rs1 == 0 && rs2 != 0 {
                return Some(0x8002 | ((rd as u16) << 7) | ((rs2 as u16) << 2));
            }
            if rs2 == 0 && rs1 != 0 {
                return Some(0x8002 | ((rd as u16) << 7) | ((rs1 as u16) << 2));
            }
            if rd == rs1 && rs2 != 0 {
                return Some(0x9002 | ((rd as u16) << 7) | ((rs2 as u16) << 2));
            }
            if rd == rs2 && rs1 != 0 {
                return Some(0x9002 | ((rd as u16) << 7) | ((rs1 as u16) << 2));
            }
            None
        }
        Op::Sub | Op::Xor | Op::Or | Op::And | Op::Subw | Op::Addw => {
            let commutes = matches!(inst.op, Op::Xor | Op::Or | Op::And | Op::Addw);
            let other = if rd == rs1 {
                rs2
            } else if commutes && rd == rs2 {
                rs1
            } else {
                return None;
            };
            if !is_c_reg(rd) || !is_c_reg(other) {
                return None;
            }
            let (b12, f2) = match inst.op {
                Op::Sub => (0, 0),
                Op::Xor => (0, 1),
                Op::Or => (0, 2),
                Op::And => (0, 3),
                Op::Subw => (1, 0),
                _ => (1, 1),
            };
            Some(0x8c01 | (b12 << 12) | (cr(rd) << 7) | (f2 << 5) | (cr(other) << 2))
        }
        Op::Jal => {
            if rd == 0 && imm % 2 == 0 && fits(imm, -2048, 2046) {
                Some(0xa001 | cj_imm(imm))
            } else {
                None
            }
        }
        Op::Jalr => {
            if rs1 != 0 && imm == 0 && (rd == 0 || rd == 1) {
                Some(if rd == 0 { 0x8002 } else { 0x9002 } | ((rs1 as u16) << 7))
            } else {
                None
            }
        }
        Op::Beq | Op::Bne => {
            let r = if rs2 == 0 {
                rs1
            } else if rs1 == 0 {
                rs2
            } else {
                return None;
            };
            if is_c_reg(r) && imm % 2 == 0 && fits(imm, -256, 254) {
                let f = if inst.op == Op::Beq { 0xc001 } else { 0xe001 };
                Some(f | (cr(r) << 7) | cb_imm(imm))
            } else {
                None
            }
        }
        Op::Lw | Op::Ld | Op::Sw | Op::Sd => {
            let is_load = matches!(inst.op, Op::Lw | Op::Ld);
            let wide = matches!(inst.op, Op::Ld | Op::Sd);
            let data = if is_load { rd } else { rs2 };
            if rs1 == 2 {
                if is_load && data == 0 {
                    return None;
                }
                let v = imm as u16;
                return match (is_load, wide) {
                    (true, false) if imm % 4 == 0 && fits(imm, 0, 252) => Some(
                        0x4002
                            | ((data as u16) << 7)
                            | (((v >> 5) & 1) << 12)
                            | (((v >> 2) & 7) << 4)
                            | (((v >> 6) & 3) << 2),
                    ),
                    (true, true) if imm % 8 == 0 && fits(imm, 0, 504) => Some(
                        0x6002
                            | ((data as u16) << 7)
                            | (((v >> 5) & 1) << 12)
                            | (((v >> 3) & 3) << 5)
                            | (((v >> 6) & 7) << 2),
                    ),
                    (false, false) if imm % 4 == 0 && fits(imm, 0, 252) => {
                        Some(0xc002 | ((data as u16) << 2) | (((v >> 2) & 0xf) << 9) | (((v >> 6) & 3) << 7))
                    }
                    (false, true) if imm % 8 == 0 && fits(imm, 0, 504) => {
                        Some(0xe002 | ((data as u16) << 2) | (((v >> 3) & 7) << 10) | (((v >> 6) & 7) << 7))
                    }
                    _ => None,
                };
            }
            if !is_c_reg(rs1) || !is_c_reg(data) {
                return None;
            }
            let v = imm as u16;
            let base = (cr(rs1) << 7) | (cr(data) << 2);
            if wide {
                if imm % 8 != 0 || !fits(imm, 0, 248) {
                    return None;
                }
                let f = if is_load { 0x6000 } else { 0xe000 };
                Some(f | base | (((v >> 3) & 7) << 10) | (((v >> 6) & 3) << 5))
            } else {
                if imm % 4 != 0 || !fits(imm, 0, 124) {
                    return None;
                }
                let f = if is_load { 0x4000 } else { 0xc000 };
                Some(f | base | (((v >> 3) & 7) << 10) | (((v >> 2) & 1) << 6) | (((v >> 6) & 1) << 5))
            }
        }
        Op::Ebreak => Some(0x9002),
        _ => None,
    }
}

/// Encode with compression when possible. Returns the bytes in memory order.
pub fn encode(inst: &Inst, allow_compressed: bool) -> Result<Vec<u8>, EncodeError> {
    if allow_compressed {
        if let Some(h) = compress(inst) {
            return Ok(h.to_le_bytes().to_vec());
        }
    }
    Ok(encode32(inst)?.to_le_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::{decode16, decode32};

    #[test]
    fn encode_known() {
        assert_eq!(encode32(&Inst::new(Op::Addi, 10, 0, 0, 1)).unwrap(), 0x0010_0513);
        assert_eq!(encode32(&Inst::new(Op::Lui, 10, 0, 0, 0x1234_5000)).unwrap(), 0x1234_5537);
        assert_eq!(encode32(&Inst::new(Op::Jalr, 0, 1, 0, 0)).unwrap(), 0x0000_8067);
        assert!(encode32(&Inst::new(Op::Addi, 10, 0, 0, 2048)).is_err());
        assert!(encode32(&Inst::new(Op::Beq, 0, 1, 2, 3)).is_err());
    }

    /// Every valid 32-bit decoding re-encodes to the same bits, apart from
    /// fields the decoder ignores.
    #[test]
    fn decode_encode_roundtrip_32() {
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut checked = 0;
        for _ in 0..400_000 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let raw = (seed as u32) | 3;
            let inst = decode32(raw);
            if inst.op == Op::Illegal {
                continue;
            }
            let enc = encode32(&inst).unwrap();
            let again = decode32(enc);
            assert_eq!(again, inst, "raw {raw:#010x}");
            if !matches!(inst.op, Op::Fence | Op::FenceI) {
                assert_eq!(enc, raw, "{inst:?}");
            }
            checked += 1;
        }
        assert!(checked > 10_000);
    }

    /// Every valid 16-bit encoding, once expanded, compresses back to an
    /// encoding with the same meaning.
    #[test]
    fn decode_compress_roundtrip_16() {
        for h in 0..=u16::MAX {
            if h & 3 == 3 {
                continue;
            }
            let inst = decode16(h);
            if inst.op == Op::Illegal {
                continue;
            }
            // HINT encodings (rd = x0 or zero shifts) do not have to compress.
            let Some(c) = compress(&inst) else {
                let hint = inst.rd == 0
                    || (matches!(inst.op, Op::Slli | Op::Srli | Op::Srai) && inst.imm == 0)
                    || (inst.op == Op::Addi && inst.imm == 0 && inst.rs1 == inst.rd);
                assert!(hint, "{h:#06x} {inst:?} did not compress");
                continue;
            };
            let back = decode16(c);
            assert_eq!(back, inst, "{h:#06x} -> {c:#06x}");
            // And the 32-bit form decodes to the same thing.
            let wide = decode32(encode32(&inst).unwrap());
            assert_eq!(Inst { len: 2, ..wide }, inst);
        }
    }
}
