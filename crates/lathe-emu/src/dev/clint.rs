//! Core-local interruptor: `msip`, `mtimecmp` and `mtime` for one hart.

use super::{sub_read, sub_write};

pub const BASE: u64 = 0x0200_0000;
pub const SIZE: u64 = 0x1_0000;

#[derive(Clone, Debug)]
pub struct Clint {
    pub msip: bool,
    pub mtimecmp: u64,
    /// `mtime = instructions retired + skew`. The skew moves time forward
    /// while the hart waits in `wfi`, and absorbs writes to `mtime`.
    pub skew: u64,
}

impl Default for Clint {
    fn default() -> Self {
        Clint { msip: false, mtimecmp: u64::MAX, skew: 0 }
    }
}

impl Clint {
    pub fn mtime(&self, cycle: u64) -> u64 {
        cycle.wrapping_add(self.skew)
    }

    pub fn read(&self, off: u64, size: u8, cycle: u64) -> Option<u64> {
        Some(match off {
            0..=3 => sub_read(self.msip as u64, off, size),
            0x4000..=0x4007 => sub_read(self.mtimecmp, off, size),
            0xbff8..=0xbfff => sub_read(self.mtime(cycle), off, size),
            _ if off < SIZE => 0,
            _ => return None,
        })
    }

    pub fn write(&mut self, off: u64, size: u8, v: u64, cycle: u64) -> Option<()> {
        match off {
            0..=3 => self.msip = sub_write(self.msip as u64, off, size, v) & 1 != 0,
            0x4000..=0x4007 => self.mtimecmp = sub_write(self.mtimecmp, off, size, v),
            0xbff8..=0xbfff => {
                let t = sub_write(self.mtime(cycle), off, size, v);
                self.skew = t.wrapping_sub(cycle);
            }
            _ if off < SIZE => {}
            _ => return None,
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers() {
        let mut c = Clint::default();
        assert_eq!(c.read(0xbff8, 8, 100), Some(100));
        c.write(0xbff8, 8, 1000, 100).unwrap();
        assert_eq!(c.read(0xbff8, 8, 150), Some(1050));
        c.write(0x4000, 4, 0x1234, 0).unwrap();
        c.write(0x4004, 4, 0, 0).unwrap();
        assert_eq!(c.mtimecmp, 0x1234);
        c.write(0, 4, 1, 0).unwrap();
        assert!(c.msip);
        assert_eq!(c.read(0, 4, 0), Some(1));
        assert_eq!(c.read(SIZE, 4, 0), None);
    }
}
