//! 16550-compatible UART. Output goes to stdout and/or a capture buffer;
//! input comes from a byte queue that the host side fills.

use std::collections::VecDeque;
use std::io::Write;

pub const BASE: u64 = 0x1000_0000;
pub const SIZE: u64 = 0x100;
pub const IRQ: u32 = 10;

const IER_RDI: u8 = 1;
const IER_THRI: u8 = 2;
const LSR_DR: u8 = 1;
const LSR_THRE: u8 = 0x20;
const LSR_TEMT: u8 = 0x40;
const LCR_DLAB: u8 = 0x80;

/// Where transmitted bytes go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Stdout,
    Capture,
    Both,
}

#[derive(Debug)]
pub struct Uart {
    pub ier: u8,
    pub lcr: u8,
    pub mcr: u8,
    pub scr: u8,
    pub fcr: u8,
    pub dll: u8,
    pub dlm: u8,
    /// THR-empty interrupt condition (cleared by reading IIR or writing THR).
    thre_ip: bool,
    pub rx: VecDeque<u8>,
    pub output: Output,
    pub captured: Vec<u8>,
    pending_out: Vec<u8>,
}

impl Uart {
    pub fn new(output: Output) -> Uart {
        Uart {
            ier: 0,
            lcr: 0,
            mcr: 0,
            scr: 0,
            fcr: 0,
            dll: 0,
            dlm: 0,
            thre_ip: false,
            rx: VecDeque::new(),
            output,
            captured: Vec::new(),
            pending_out: Vec::new(),
        }
    }

    /// Interrupt line level.
    pub fn irq(&self) -> bool {
        (self.ier & IER_RDI != 0 && !self.rx.is_empty()) || (self.ier & IER_THRI != 0 && self.thre_ip)
    }

    pub fn push_input(&mut self, bytes: &[u8]) {
        self.rx.extend(bytes);
    }

    fn transmit(&mut self, b: u8) {
        if self.output != Output::Stdout {
            self.captured.push(b);
        }
        if self.output != Output::Capture {
            self.pending_out.push(b);
            if b == b'\n' || self.pending_out.len() >= 256 {
                self.flush();
            }
        }
        self.thre_ip = true;
    }

    /// Write buffered output to stdout.
    pub fn flush(&mut self) {
        if !self.pending_out.is_empty() {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(&self.pending_out);
            let _ = out.flush();
            self.pending_out.clear();
        }
    }

    pub fn read(&mut self, off: u64) -> u8 {
        let dlab = self.lcr & LCR_DLAB != 0;
        match off {
            0 if dlab => self.dll,
            0 => self.rx.pop_front().unwrap_or(0),
            1 if dlab => self.dlm,
            1 => self.ier,
            2 => {
                let fifo = if self.fcr & 1 != 0 { 0xc0 } else { 0 };
                let id = if self.ier & IER_RDI != 0 && !self.rx.is_empty() {
                    0x04
                } else if self.ier & IER_THRI != 0 && self.thre_ip {
                    self.thre_ip = false;
                    0x02
                } else {
                    0x01
                };
                fifo | id
            }
            3 => self.lcr,
            4 => self.mcr,
            5 => LSR_THRE | LSR_TEMT | if self.rx.is_empty() { 0 } else { LSR_DR },
            // CTS, DSR and DCD asserted.
            6 => 0xb0,
            7 => self.scr,
            _ => 0,
        }
    }

    pub fn write(&mut self, off: u64, v: u8) {
        let dlab = self.lcr & LCR_DLAB != 0;
        match off {
            0 if dlab => self.dll = v,
            0 => self.transmit(v),
            1 if dlab => self.dlm = v,
            1 => {
                // Enabling the THR-empty interrupt raises it at once.
                if v & IER_THRI != 0 && self.ier & IER_THRI == 0 {
                    self.thre_ip = true;
                }
                self.ier = v & 0x0f;
            }
            2 => {
                self.fcr = v;
                if v & 2 != 0 {
                    self.rx.clear();
                }
            }
            3 => self.lcr = v,
            4 => self.mcr = v,
            7 => self.scr = v,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transmit_and_receive() {
        let mut u = Uart::new(Output::Capture);
        for b in b"hi" {
            u.write(0, *b);
        }
        assert_eq!(u.captured, b"hi");
        assert_eq!(u.read(5) & LSR_DR, 0);
        u.push_input(b"x");
        assert_eq!(u.read(5) & LSR_DR, 1);
        assert!(!u.irq());
        u.write(1, IER_RDI);
        assert!(u.irq());
        assert_eq!(u.read(2) & 0x0f, 0x04);
        assert_eq!(u.read(0), b'x');
        assert!(!u.irq());
        // Divisor latch.
        u.write(3, LCR_DLAB);
        u.write(0, 3);
        assert_eq!(u.read(0), 3);
        u.write(3, 3);
        assert_eq!(u.read(3), 3);
    }

    #[test]
    fn thre_interrupt() {
        let mut u = Uart::new(Output::Capture);
        u.write(1, IER_THRI);
        assert!(u.irq());
        assert_eq!(u.read(2) & 0x0f, 0x02);
        assert!(!u.irq());
        u.write(0, b'a');
        assert!(u.irq());
    }
}
