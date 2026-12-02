//! Instruction execution.

use crate::csr::status;
use crate::machine::Machine;
use crate::mmu::Access;
use crate::trap::{cause, Priv, Trap};
use lathe_isa::{Inst, Op};

#[inline(always)]
fn sext32(v: u64) -> u64 {
    v as i32 as i64 as u64
}

fn illegal() -> Result<(), Trap> {
    Err(Trap::new(cause::ILLEGAL_INST, 0))
}

impl Machine {
    #[inline(always)]
    fn x(&self, r: u8) -> u64 {
        self.hart.x[(r & 31) as usize]
    }

    #[inline(always)]
    fn set(&mut self, r: u8, v: u64) {
        self.hart.x[(r & 31) as usize] = v;
        self.hart.x[0] = 0;
    }

    /// Execute one decoded instruction located at the current pc.
    #[inline(always)]
    pub fn exec(&mut self, i: Inst) -> Result<(), Trap> {
        let pc = self.hart.pc;
        let next = pc.wrapping_add(i.len as u64);
        let a = self.x(i.rs1);
        let b = self.x(i.rs2);
        let imm = i.imm as u64;
        let rd = i.rd;
        macro_rules! alu {
            ($v:expr) => {{
                let v = $v;
                self.set(rd, v);
                self.hart.pc = next;
                return Ok(());
            }};
        }
        macro_rules! branch {
            ($c:expr) => {{
                if $c {
                    self.hart.pc = pc.wrapping_add(imm);
                } else {
                    self.hart.pc = next;
                }
                return Ok(());
            }};
        }
        macro_rules! load {
            ($size:expr, $conv:expr) => {{
                let v = self.load(a.wrapping_add(imm), $size)?;
                let f: fn(u64) -> u64 = $conv;
                self.set(rd, f(v));
                self.hart.pc = next;
                return Ok(());
            }};
        }
        macro_rules! store {
            ($size:expr) => {{
                self.store(a.wrapping_add(imm), $size, b)?;
                self.hart.pc = next;
                return Ok(());
            }};
        }
        match i.op {
            Op::Lui => alu!(imm),
            Op::Auipc => alu!(pc.wrapping_add(imm)),
            Op::Jal => {
                self.set(rd, next);
                self.hart.pc = pc.wrapping_add(imm);
                Ok(())
            }
            Op::Jalr => {
                let target = a.wrapping_add(imm) & !1;
                self.set(rd, next);
                self.hart.pc = target;
                Ok(())
            }
            Op::Beq => branch!(a == b),
            Op::Bne => branch!(a != b),
            Op::Blt => branch!((a as i64) < (b as i64)),
            Op::Bge => branch!((a as i64) >= (b as i64)),
            Op::Bltu => branch!(a < b),
            Op::Bgeu => branch!(a >= b),
            Op::Lb => load!(1, |v| v as i8 as i64 as u64),
            Op::Lh => load!(2, |v| v as i16 as i64 as u64),
            Op::Lw => load!(4, sext32),
            Op::Ld => load!(8, |v| v),
            Op::Lbu => load!(1, |v| v),
            Op::Lhu => load!(2, |v| v),
            Op::Lwu => load!(4, |v| v),
            Op::Sb => store!(1),
            Op::Sh => store!(2),
            Op::Sw => store!(4),
            Op::Sd => store!(8),
            Op::Addi => alu!(a.wrapping_add(imm)),
            Op::Slti => alu!(((a as i64) < (imm as i64)) as u64),
            Op::Sltiu => alu!((a < imm) as u64),
            Op::Xori => alu!(a ^ imm),
            Op::Ori => alu!(a | imm),
            Op::Andi => alu!(a & imm),
            Op::Slli => alu!(a << (imm & 63)),
            Op::Srli => alu!(a >> (imm & 63)),
            Op::Srai => alu!(((a as i64) >> (imm & 63)) as u64),
            Op::Add => alu!(a.wrapping_add(b)),
            Op::Sub => alu!(a.wrapping_sub(b)),
            Op::Sll => alu!(a << (b & 63)),
            Op::Slt => alu!(((a as i64) < (b as i64)) as u64),
            Op::Sltu => alu!((a < b) as u64),
            Op::Xor => alu!(a ^ b),
            Op::Srl => alu!(a >> (b & 63)),
            Op::Sra => alu!(((a as i64) >> (b & 63)) as u64),
            Op::Or => alu!(a | b),
            Op::And => alu!(a & b),
            Op::Addiw => alu!(sext32(a.wrapping_add(imm))),
            Op::Slliw => alu!(sext32(((a as u32) << (imm & 31)) as u64)),
            Op::Srliw => alu!(sext32(((a as u32) >> (imm & 31)) as u64)),
            Op::Sraiw => alu!(((a as i32) >> (imm & 31)) as i64 as u64),
            Op::Addw => alu!(sext32(a.wrapping_add(b))),
            Op::Subw => alu!(sext32(a.wrapping_sub(b))),
            Op::Sllw => alu!(sext32(((a as u32) << (b & 31)) as u64)),
            Op::Srlw => alu!(sext32(((a as u32) >> (b & 31)) as u64)),
            Op::Sraw => alu!(((a as i32) >> (b & 31)) as i64 as u64),
            Op::Mul => alu!(a.wrapping_mul(b)),
            Op::Mulh => alu!(((a as i64 as i128 * b as i64 as i128) >> 64) as u64),
            Op::Mulhsu => alu!(((a as i64 as i128).wrapping_mul(b as i128) >> 64) as u64),
            Op::Mulhu => alu!(((a as u128 * b as u128) >> 64) as u64),
            Op::Div => alu!(if b == 0 { u64::MAX } else { (a as i64).wrapping_div(b as i64) as u64 }),
            Op::Divu => alu!(a.checked_div(b).unwrap_or(u64::MAX)),
            Op::Rem => alu!(if b == 0 { a } else { (a as i64).wrapping_rem(b as i64) as u64 }),
            Op::Remu => alu!(if b == 0 { a } else { a % b }),
            Op::Mulw => alu!(sext32(a.wrapping_mul(b))),
            Op::Divw => {
                let (x, y) = (a as i32, b as i32);
                alu!(if y == 0 { u64::MAX } else { x.wrapping_div(y) as i64 as u64 })
            }
            Op::Divuw => {
                let (x, y) = (a as u32, b as u32);
                alu!(x.checked_div(y).map_or(u64::MAX, |q| sext32(q as u64)))
            }
            Op::Remw => {
                let (x, y) = (a as i32, b as i32);
                alu!(if y == 0 { x as i64 as u64 } else { x.wrapping_rem(y) as i64 as u64 })
            }
            Op::Remuw => {
                let (x, y) = (a as u32, b as u32);
                alu!(if y == 0 { sext32(x as u64) } else { sext32((x % y) as u64) })
            }
            Op::LrW | Op::LrD => {
                let size = if i.op == Op::LrW { 4 } else { 8 };
                let off = self.amo_offset(a, size, Access::Load)?;
                let v = self.bus.ram.read(off, size);
                self.hart.reservation = Some(off as u64);
                alu!(if size == 4 { sext32(v) } else { v })
            }
            Op::ScW | Op::ScD => {
                let size = if i.op == Op::ScW { 4 } else { 8 };
                let off = self.amo_offset(a, size, Access::Store)?;
                let ok = self.hart.reservation == Some(off as u64);
                self.hart.reservation = None;
                if ok {
                    self.bus.ram.write(off, size, b);
                }
                alu!(!ok as u64)
            }
            Op::AmoswapW
            | Op::AmoaddW
            | Op::AmoxorW
            | Op::AmoandW
            | Op::AmoorW
            | Op::AmominW
            | Op::AmomaxW
            | Op::AmominuW
            | Op::AmomaxuW => {
                let off = self.amo_offset(a, 4, Access::Store)?;
                let old = self.bus.ram.read(off, 4) as u32;
                let s = b as u32;
                let new = match i.op {
                    Op::AmoswapW => s,
                    Op::AmoaddW => old.wrapping_add(s),
                    Op::AmoxorW => old ^ s,
                    Op::AmoandW => old & s,
                    Op::AmoorW => old | s,
                    Op::AmominW => (old as i32).min(s as i32) as u32,
                    Op::AmomaxW => (old as i32).max(s as i32) as u32,
                    Op::AmominuW => old.min(s),
                    _ => old.max(s),
                };
                self.bus.ram.write(off, 4, new as u64);
                alu!(old as i32 as i64 as u64)
            }
            Op::AmoswapD
            | Op::AmoaddD
            | Op::AmoxorD
            | Op::AmoandD
            | Op::AmoorD
            | Op::AmominD
            | Op::AmomaxD
            | Op::AmominuD
            | Op::AmomaxuD => {
                let off = self.amo_offset(a, 8, Access::Store)?;
                let old = self.bus.ram.read(off, 8);
                let new = match i.op {
                    Op::AmoswapD => b,
                    Op::AmoaddD => old.wrapping_add(b),
                    Op::AmoxorD => old ^ b,
                    Op::AmoandD => old & b,
                    Op::AmoorD => old | b,
                    Op::AmominD => (old as i64).min(b as i64) as u64,
                    Op::AmomaxD => (old as i64).max(b as i64) as u64,
                    Op::AmominuD => old.min(b),
                    _ => old.max(b),
                };
                self.bus.ram.write(off, 8, new);
                alu!(old)
            }
            Op::Fence => {
                self.hart.pc = next;
                Ok(())
            }
            Op::FenceI => {
                self.bus.ram.flush_code();
                self.flush_fetch();
                self.hart.pc = next;
                Ok(())
            }
            Op::Ecall => {
                let c = match self.hart.prv {
                    Priv::User => cause::ECALL_U,
                    Priv::Supervisor => cause::ECALL_S,
                    Priv::Machine => cause::ECALL_M,
                };
                Err(Trap::new(c, 0))
            }
            Op::Ebreak => Err(Trap::new(cause::BREAKPOINT, pc)),
            Op::Mret => {
                if self.hart.prv != Priv::Machine {
                    return illegal();
                }
                let c = &mut self.hart.csr;
                let mpp = Priv::from_bits(c.mstatus >> status::MPP_SHIFT);
                let mut ms = c.mstatus & !(status::MIE | status::MPP);
                if c.mstatus & status::MPIE != 0 {
                    ms |= status::MIE;
                }
                ms |= status::MPIE;
                if mpp != Priv::Machine {
                    ms &= !status::MPRV;
                }
                c.mstatus = ms;
                self.hart.pc = c.mepc;
                self.hart.prv = mpp;
                self.hart.reservation = None;
                self.flush_fetch();
                self.request_check();
                Ok(())
            }
            Op::Sret => {
                let tsr = self.hart.csr.mstatus & status::TSR != 0;
                if self.hart.prv == Priv::User || (self.hart.prv == Priv::Supervisor && tsr) {
                    return illegal();
                }
                let c = &mut self.hart.csr;
                let spp = if c.mstatus & status::SPP != 0 { Priv::Supervisor } else { Priv::User };
                let mut ms = c.mstatus & !(status::SIE | status::SPP | status::MPRV);
                if c.mstatus & status::SPIE != 0 {
                    ms |= status::SIE;
                }
                ms |= status::SPIE;
                c.mstatus = ms;
                self.hart.pc = c.sepc;
                self.hart.prv = spp;
                self.hart.reservation = None;
                self.flush_fetch();
                self.request_check();
                Ok(())
            }
            Op::Wfi => {
                let tw = self.hart.csr.mstatus & status::TW != 0;
                if self.hart.prv == Priv::User || (self.hart.prv == Priv::Supervisor && tw) {
                    return illegal();
                }
                self.hart.pc = next;
                self.enter_wfi();
                Ok(())
            }
            Op::SfenceVma => {
                let tvm = self.hart.csr.mstatus & status::TVM != 0;
                if self.hart.prv == Priv::User || (self.hart.prv == Priv::Supervisor && tvm) {
                    return illegal();
                }
                self.flush_translation();
                self.hart.pc = next;
                Ok(())
            }
            Op::Csrrw | Op::Csrrs | Op::Csrrc | Op::Csrrwi | Op::Csrrsi | Op::Csrrci => {
                let csr = i.imm as u16;
                let src = match i.op {
                    Op::Csrrw | Op::Csrrs | Op::Csrrc => a,
                    _ => i.rs1 as u64,
                };
                match i.op {
                    Op::Csrrw | Op::Csrrwi => {
                        if rd != 0 {
                            let old = self.csr_read(csr)?;
                            self.csr_write(csr, src)?;
                            self.set(rd, old);
                        } else {
                            self.csr_write(csr, src)?;
                        }
                    }
                    _ => {
                        let old = self.csr_read(csr)?;
                        if i.rs1 != 0 {
                            let new = if matches!(i.op, Op::Csrrs | Op::Csrrsi) { old | src } else { old & !src };
                            self.csr_write(csr, new)?;
                        }
                        self.set(rd, old);
                    }
                }
                self.hart.pc = next;
                Ok(())
            }
            Op::Illegal => Err(Trap::new(cause::ILLEGAL_INST, i.imm as u64)),
        }
    }
}
