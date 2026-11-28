//! RISC-V RV64IMAC instruction set definitions shared by the assembler,
//! the disassembler and the emulator.
//!
//! The crate covers RV64I, M, A, C, Zicsr, Zifencei and the privileged
//! instructions (`mret`, `sret`, `wfi`, `sfence.vma`).

pub mod decode;
pub mod disasm;
pub mod encode;
pub mod op;
pub mod reg;

pub use decode::{decode, decode16, decode32, inst_len};
pub use disasm::{disasm, Style};
pub use encode::{compress, encode, encode32, EncodeError};
pub use op::{Fmt, Inst, Op, OPS};
pub use reg::{csr_name, parse_csr, parse_reg, reg_name};
