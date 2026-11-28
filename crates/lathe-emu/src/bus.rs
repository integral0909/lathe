//! Physical address map and MMIO dispatch.
//!
//! | Range                       | Device            |
//! |-----------------------------|-------------------|
//! | `0x0010_0000..0x0010_1000`  | test/poweroff     |
//! | `0x0200_0000..0x0201_0000`  | CLINT             |
//! | `0x0c00_0000..0x1000_0000`  | PLIC              |
//! | `0x1000_0000..0x1000_0100`  | UART (16550)      |
//! | `0x1000_1000..0x1000_2000`  | virtio-mmio block |
//! | `0x8000_0000..`             | RAM               |

use crate::dev::clint::{self, Clint};
use crate::dev::plic::{self, Plic};
use crate::dev::syscon::{self, Request};
use crate::dev::uart::{self, Uart};
use crate::dev::virtio::{self, VirtioBlk};
use crate::ram::Ram;

pub struct Bus {
    pub ram: Ram,
    pub clint: Clint,
    pub plic: Plic,
    pub uart: Uart,
    pub virtio: Option<VirtioBlk>,
    /// A poweroff or reset request from the test device.
    pub request: Option<Request>,
}

impl Bus {
    pub fn new(ram: Ram, uart: Uart, virtio: Option<VirtioBlk>) -> Bus {
        Bus { ram, clint: Clint::default(), plic: Plic::default(), uart, virtio, request: None }
    }

    /// Recompute the PLIC input lines from device state.
    pub fn update_irqs(&mut self) {
        let u = self.uart.irq();
        self.plic.set_level(uart::IRQ, u);
        let v = self.virtio.as_ref().is_some_and(|v| v.irq());
        self.plic.set_level(virtio::IRQ, v);
    }

    /// Read from a device. `None` means no device answers (access fault).
    pub fn mmio_read(&mut self, pa: u64, size: u8, cycle: u64) -> Option<u64> {
        let r = if (clint::BASE..clint::BASE + clint::SIZE).contains(&pa) {
            self.clint.read(pa - clint::BASE, size, cycle)
        } else if (plic::BASE..plic::BASE + plic::SIZE).contains(&pa) {
            self.plic.read(pa - plic::BASE, size)
        } else if (uart::BASE..uart::BASE + uart::SIZE).contains(&pa) {
            let off = pa - uart::BASE;
            if off < 8 {
                Some(self.uart.read(off) as u64)
            } else {
                Some(0)
            }
        } else if (virtio::BASE..virtio::BASE + virtio::SIZE).contains(&pa) {
            match &mut self.virtio {
                Some(v) => v.read(pa - virtio::BASE, size),
                // No disk attached: an empty virtio slot (device id 0).
                None => Some(if pa - virtio::BASE == 0 && size == 4 { 0x7472_6976 } else { 0 }),
            }
        } else if (syscon::BASE..syscon::BASE + syscon::SIZE).contains(&pa) {
            Some(0)
        } else {
            None
        };
        self.update_irqs();
        r
    }

    /// Write to a device. `None` means no device answers (access fault).
    pub fn mmio_write(&mut self, pa: u64, size: u8, v: u64, cycle: u64) -> Option<()> {
        let r = if (clint::BASE..clint::BASE + clint::SIZE).contains(&pa) {
            self.clint.write(pa - clint::BASE, size, v, cycle)
        } else if (plic::BASE..plic::BASE + plic::SIZE).contains(&pa) {
            self.plic.write(pa - plic::BASE, size, v)
        } else if (uart::BASE..uart::BASE + uart::SIZE).contains(&pa) {
            let off = pa - uart::BASE;
            if off < 8 {
                self.uart.write(off, v as u8);
            }
            Some(())
        } else if (virtio::BASE..virtio::BASE + virtio::SIZE).contains(&pa) {
            match &mut self.virtio {
                Some(dev) => {
                    let r = dev.write(pa - virtio::BASE, size, v);
                    if dev.notified {
                        dev.process(&mut self.ram);
                    }
                    r
                }
                None => Some(()),
            }
        } else if (syscon::BASE..syscon::BASE + syscon::SIZE).contains(&pa) {
            if let Some(req) = syscon::write(pa - syscon::BASE, v) {
                self.request = Some(req);
            }
            Some(())
        } else {
            None
        };
        self.update_irqs();
        r
    }
}
