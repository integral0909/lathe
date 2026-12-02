//! Platform-level interrupt controller with 31 sources and two contexts
//! (context 0 is M-mode, context 1 is S-mode on hart 0).

pub const BASE: u64 = 0x0c00_0000;
pub const SIZE: u64 = 0x0400_0000;
pub const NSOURCES: usize = 32;
pub const CONTEXTS: usize = 2;

#[derive(Clone, Debug, Default)]
pub struct Plic {
    pub priority: [u32; NSOURCES],
    /// Level of each interrupt line as driven by devices.
    pub level: u32,
    pub pending: u32,
    /// Sources claimed and not yet completed.
    pub in_service: u32,
    pub enable: [u32; CONTEXTS],
    pub threshold: [u32; CONTEXTS],
}

impl Plic {
    /// Drive interrupt line `irq` to `high`.
    pub fn set_level(&mut self, irq: u32, high: bool) {
        if irq == 0 || irq as usize >= NSOURCES {
            return;
        }
        let bit = 1 << irq;
        if high {
            self.level |= bit;
        } else {
            self.level &= !bit;
        }
        self.update();
    }

    fn update(&mut self) {
        // Level-triggered gateways: pending follows the line unless the
        // source is being serviced.
        self.pending = self.level & !self.in_service;
    }

    fn best(&self, ctx: usize) -> u32 {
        let mut best = 0;
        let mut best_prio = self.threshold[ctx];
        let cand = self.pending & self.enable[ctx];
        for (id, &prio) in self.priority.iter().enumerate().take(NSOURCES).skip(1) {
            if cand & (1 << id) != 0 && prio > best_prio {
                best = id as u32;
                best_prio = prio;
            }
        }
        best
    }

    /// Whether context `ctx` has an interrupt to deliver.
    pub fn irq(&self, ctx: usize) -> bool {
        self.best(ctx) != 0
    }

    fn claim(&mut self, ctx: usize) -> u32 {
        let id = self.best(ctx);
        if id != 0 {
            self.in_service |= 1 << id;
            self.update();
        }
        id
    }

    fn complete(&mut self, id: u32) {
        if (id as usize) < NSOURCES {
            self.in_service &= !(1 << id);
            self.update();
        }
    }

    pub fn read(&mut self, off: u64, size: u8) -> Option<u64> {
        if size != 4 {
            return if off < SIZE { Some(0) } else { None };
        }
        let v = match off {
            0..=0x7f => self.priority[(off / 4) as usize],
            0x1000 => self.pending,
            0x2000 => self.enable[0],
            0x2080 => self.enable[1],
            0x20_0000 => self.threshold[0],
            0x20_0004 => self.claim(0),
            0x20_1000 => self.threshold[1],
            0x20_1004 => self.claim(1),
            _ if off < SIZE => 0,
            _ => return None,
        };
        Some(v as u64)
    }

    pub fn write(&mut self, off: u64, size: u8, v: u64) -> Option<()> {
        if size != 4 {
            return if off < SIZE { Some(()) } else { None };
        }
        let v = v as u32;
        match off {
            4..=0x7f => self.priority[(off / 4) as usize] = v & 7,
            0x2000 => self.enable[0] = v & !1,
            0x2080 => self.enable[1] = v & !1,
            0x20_0000 => self.threshold[0] = v & 7,
            0x20_0004 => self.complete(v),
            0x20_1000 => self.threshold[1] = v & 7,
            0x20_1004 => self.complete(v),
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
    fn claim_complete() {
        let mut p = Plic::default();
        p.write(4 * 10, 4, 1).unwrap();
        p.write(4, 4, 2).unwrap();
        p.write(0x2080, 4, (1 << 10) | (1 << 1)).unwrap();
        assert!(!p.irq(1));
        p.set_level(10, true);
        p.set_level(1, true);
        assert!(p.irq(1));
        assert!(!p.irq(0));
        // Highest priority first.
        assert_eq!(p.read(0x20_1004, 4), Some(1));
        assert_eq!(p.read(0x20_1004, 4), Some(10));
        assert_eq!(p.read(0x20_1004, 4), Some(0));
        p.set_level(1, false);
        p.write(0x20_1004, 4, 1).unwrap();
        p.write(0x20_1004, 4, 10).unwrap();
        // Line 10 is still high, so it is pending again.
        assert_eq!(p.read(0x1000, 4), Some(1 << 10));
        // Threshold masks it.
        p.write(0x20_1000, 4, 1).unwrap();
        assert!(!p.irq(1));
    }
}
