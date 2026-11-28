//! Memory-mapped devices.

pub mod clint;
pub mod plic;
pub mod syscon;
pub mod uart;
pub mod virtio;

/// Read `size` bytes (1, 2, 4 or 8) at byte offset `off` of a little-endian value.
pub(crate) fn sub_read(value: u64, off: u64, size: u8) -> u64 {
    let v = value >> ((off & 7) * 8);
    match size {
        1 => v & 0xff,
        2 => v & 0xffff,
        4 => v & 0xffff_ffff,
        _ => v,
    }
}

/// Replace `size` bytes at byte offset `off` within a 64-bit value.
pub(crate) fn sub_write(old: u64, off: u64, size: u8, v: u64) -> u64 {
    let shift = (off & 7) * 8;
    let mask = match size {
        1 => 0xff,
        2 => 0xffff,
        4 => 0xffff_ffff,
        _ => u64::MAX,
    } << shift;
    (old & !mask) | ((v << shift) & mask)
}
