//! virtio-mmio (version 2) block device backed by a file or a byte buffer.

use crate::ram::Ram;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Write};

pub const BASE: u64 = 0x1000_1000;
pub const SIZE: u64 = 0x1000;
pub const IRQ: u32 = 1;
pub const SECTOR: u64 = 512;
pub const QUEUE_MAX: u32 = 128;

const MAGIC: u32 = 0x7472_6976;
const VENDOR: u32 = 0x4854_414c; // "LATH"
const F_RO: u64 = 1 << 5;
const F_FLUSH: u64 = 1 << 9;
const F_VERSION_1: u64 = 1 << 32;

const DESC_NEXT: u16 = 1;
const DESC_WRITE: u16 = 2;

const T_IN: u32 = 0;
const T_OUT: u32 = 1;
const T_FLUSH: u32 = 4;
const T_GET_ID: u32 = 8;

const S_OK: u8 = 0;
const S_IOERR: u8 = 1;
const S_UNSUPP: u8 = 2;

/// Storage behind the device.
pub enum Disk {
    File(File),
    Memory(Vec<u8>),
}

impl Disk {
    pub fn len(&mut self) -> u64 {
        match self {
            Disk::File(f) => f.metadata().map(|m| m.len()).unwrap_or(0),
            Disk::Memory(v) => v.len() as u64,
        }
    }

    pub fn is_empty(&mut self) -> bool {
        self.len() == 0
    }

    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> bool {
        match self {
            Disk::File(f) => f.seek(SeekFrom::Start(off)).is_ok() && f.read_exact(buf).is_ok(),
            Disk::Memory(v) => match v.get(off as usize..off as usize + buf.len()) {
                Some(s) => {
                    buf.copy_from_slice(s);
                    true
                }
                None => false,
            },
        }
    }

    fn write_at(&mut self, off: u64, buf: &[u8]) -> bool {
        match self {
            Disk::File(f) => f.seek(SeekFrom::Start(off)).is_ok() && f.write_all(buf).is_ok(),
            Disk::Memory(v) => match v.get_mut(off as usize..off as usize + buf.len()) {
                Some(s) => {
                    s.copy_from_slice(buf);
                    true
                }
                None => false,
            },
        }
    }

    fn flush(&mut self) -> bool {
        match self {
            Disk::File(f) => f.flush().is_ok() && f.sync_data().is_ok(),
            Disk::Memory(_) => true,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Queue {
    num: u32,
    ready: bool,
    desc: u64,
    driver: u64,
    device: u64,
    last_avail: u16,
}

pub struct VirtioBlk {
    disk: Disk,
    capacity: u64,
    read_only: bool,
    status: u32,
    dev_features_sel: u32,
    drv_features: u64,
    drv_features_sel: u32,
    queue_sel: u32,
    queue: Queue,
    pub interrupt_status: u32,
    config_generation: u32,
    /// Set by a queue notification; the bus then calls [`VirtioBlk::process`].
    pub notified: bool,
    /// Requests served (for statistics and tests).
    pub requests: u64,
}

impl VirtioBlk {
    pub fn new(mut disk: Disk, read_only: bool) -> VirtioBlk {
        let capacity = disk.len() / SECTOR;
        VirtioBlk {
            disk,
            capacity,
            read_only,
            status: 0,
            dev_features_sel: 0,
            drv_features: 0,
            drv_features_sel: 0,
            queue_sel: 0,
            queue: Queue::default(),
            interrupt_status: 0,
            config_generation: 0,
            notified: false,
            requests: 0,
        }
    }

    fn features(&self) -> u64 {
        F_VERSION_1 | F_FLUSH | if self.read_only { F_RO } else { 0 }
    }

    pub fn irq(&self) -> bool {
        self.interrupt_status != 0
    }

    fn reset(&mut self) {
        self.status = 0;
        self.drv_features = 0;
        self.queue = Queue::default();
        self.interrupt_status = 0;
        self.queue_sel = 0;
    }

    pub fn read(&mut self, off: u64, size: u8) -> Option<u64> {
        if off >= 0x100 {
            // Config space: capacity (le64) followed by zeros.
            let cfg = self.capacity.to_le_bytes();
            let mut v = 0u64;
            for i in 0..size as u64 {
                let idx = off - 0x100 + i;
                let b = if idx < 8 { cfg[idx as usize] } else { 0 };
                v |= (b as u64) << (8 * i);
            }
            return if off < SIZE { Some(v) } else { None };
        }
        if size != 4 {
            return Some(0);
        }
        let q = &self.queue;
        let qsel0 = self.queue_sel == 0;
        let v: u32 = match off {
            0x000 => MAGIC,
            0x004 => 2,
            0x008 => 2,
            0x00c => VENDOR,
            0x010 => (self.features() >> (32 * (self.dev_features_sel & 1))) as u32,
            0x034 => {
                if qsel0 {
                    QUEUE_MAX
                } else {
                    0
                }
            }
            0x038 if qsel0 => q.num,
            0x044 if qsel0 => q.ready as u32,
            0x060 => self.interrupt_status,
            0x070 => self.status,
            0x080 if qsel0 => q.desc as u32,
            0x084 if qsel0 => (q.desc >> 32) as u32,
            0x090 if qsel0 => q.driver as u32,
            0x094 if qsel0 => (q.driver >> 32) as u32,
            0x0a0 if qsel0 => q.device as u32,
            0x0a4 if qsel0 => (q.device >> 32) as u32,
            0x0fc => self.config_generation,
            _ => 0,
        };
        Some(v as u64)
    }

    pub fn write(&mut self, off: u64, size: u8, v: u64) -> Option<()> {
        if off >= SIZE {
            return None;
        }
        if size != 4 || off >= 0x100 {
            return Some(());
        }
        let v = v as u32;
        let lo = |old: u64| (old & !0xffff_ffff) | v as u64;
        let hi = |old: u64| (old & 0xffff_ffff) | ((v as u64) << 32);
        let qsel0 = self.queue_sel == 0;
        match off {
            0x014 => self.dev_features_sel = v,
            0x020 => {
                let shift = 32 * (self.drv_features_sel & 1);
                self.drv_features = (self.drv_features & !(0xffff_ffffu64 << shift)) | ((v as u64) << shift);
            }
            0x024 => self.drv_features_sel = v,
            0x030 => self.queue_sel = v,
            0x038 if qsel0 => self.queue.num = v.min(QUEUE_MAX),
            0x044 if qsel0 => self.queue.ready = v & 1 != 0,
            0x050 => {
                if v == 0 {
                    self.notified = true;
                }
            }
            0x064 => self.interrupt_status &= !v,
            0x070 => {
                if v == 0 {
                    self.reset();
                } else {
                    self.status = v;
                }
            }
            0x080 if qsel0 => self.queue.desc = lo(self.queue.desc),
            0x084 if qsel0 => self.queue.desc = hi(self.queue.desc),
            0x090 if qsel0 => self.queue.driver = lo(self.queue.driver),
            0x094 if qsel0 => self.queue.driver = hi(self.queue.driver),
            0x0a0 if qsel0 => self.queue.device = lo(self.queue.device),
            0x0a4 if qsel0 => self.queue.device = hi(self.queue.device),
            _ => {}
        }
        Some(())
    }

    /// Serve every request the driver has made available.
    pub fn process(&mut self, ram: &mut Ram) {
        self.notified = false;
        let q = self.queue.clone();
        if !q.ready || q.num == 0 || self.status & 4 == 0 {
            return;
        }
        let rd16 = |ram: &Ram, a: u64| -> Option<u16> {
            let mut b = [0u8; 2];
            ram.read_bytes(a, &mut b).then(|| u16::from_le_bytes(b))
        };
        let Some(avail_idx) = rd16(ram, q.driver + 2) else { return };
        let mut last = q.last_avail;
        let mut served = false;
        while last != avail_idx {
            let Some(head) = rd16(ram, q.driver + 4 + 2 * (last as u64 % q.num as u64)) else { break };
            let written = self.request(ram, &q, head);
            let Some(used_idx) = rd16(ram, q.device + 2) else { break };
            let slot = q.device + 4 + 8 * (used_idx as u64 % q.num as u64);
            let mut elem = [0u8; 8];
            elem[..4].copy_from_slice(&(head as u32).to_le_bytes());
            elem[4..].copy_from_slice(&written.to_le_bytes());
            ram.write_bytes(slot, &elem);
            ram.write_bytes(q.device + 2, &used_idx.wrapping_add(1).to_le_bytes());
            last = last.wrapping_add(1);
            served = true;
            self.requests += 1;
        }
        self.queue.last_avail = last;
        if served {
            self.interrupt_status |= 1;
        }
    }

    /// Handle one descriptor chain; returns bytes written into guest buffers.
    fn request(&mut self, ram: &mut Ram, q: &Queue, head: u16) -> u32 {
        // Gather the chain into readable bytes and writable regions.
        let mut readable = Vec::new();
        let mut writable: Vec<(u64, u32)> = Vec::new();
        let mut idx = head;
        for _ in 0..q.num {
            let mut d = [0u8; 16];
            if idx as u32 >= q.num || !ram.read_bytes(q.desc + 16 * idx as u64, &mut d) {
                return 0;
            }
            let addr = u64::from_le_bytes(d[0..8].try_into().unwrap());
            let len = u32::from_le_bytes(d[8..12].try_into().unwrap());
            let flags = u16::from_le_bytes([d[12], d[13]]);
            let next = u16::from_le_bytes([d[14], d[15]]);
            if flags & DESC_WRITE != 0 {
                writable.push((addr, len));
            } else {
                let mut buf = vec![0u8; len as usize];
                if !ram.read_bytes(addr, &mut buf) {
                    return 0;
                }
                readable.extend_from_slice(&buf);
            }
            if flags & DESC_NEXT == 0 {
                break;
            }
            idx = next;
        }
        let total_w: u64 = writable.iter().map(|w| w.1 as u64).sum();
        if readable.len() < 16 || total_w == 0 {
            return 0;
        }
        let ty = u32::from_le_bytes(readable[0..4].try_into().unwrap());
        let sector = u64::from_le_bytes(readable[8..16].try_into().unwrap());
        let mut out: Vec<u8> = Vec::new();
        let data_w = total_w - 1; // the last writable byte is the status
        let status = match ty {
            T_IN => {
                let len = data_w - data_w % SECTOR;
                let mut buf = vec![0u8; len as usize];
                if sector.checked_add(len / SECTOR).is_some_and(|end| end <= self.capacity)
                    && self.disk.read_at(sector * SECTOR, &mut buf)
                {
                    out = buf;
                    S_OK
                } else {
                    S_IOERR
                }
            }
            T_OUT => {
                let data = &readable[16..];
                if self.read_only {
                    S_IOERR
                } else if sector.checked_add(data.len() as u64 / SECTOR).is_some_and(|end| end <= self.capacity)
                    && self.disk.write_at(sector * SECTOR, data)
                {
                    S_OK
                } else {
                    S_IOERR
                }
            }
            T_FLUSH => {
                if self.disk.flush() {
                    S_OK
                } else {
                    S_IOERR
                }
            }
            T_GET_ID => {
                let mut id = b"lathe-virtio-blk".to_vec();
                id.resize(20.min(data_w as usize), 0);
                out = id;
                S_OK
            }
            _ => S_UNSUPP,
        };
        out.push(status);
        // Scatter `out` into the writable regions; the status byte must land
        // in the very last writable byte.
        let status_pos = total_w - 1;
        let mut pos = 0u64;
        let data_len = out.len() as u64 - 1;
        for (addr, len) in writable {
            for i in 0..len as u64 {
                let p = pos + i;
                let byte = if p == status_pos {
                    Some(status)
                } else if p < data_len {
                    Some(out[p as usize])
                } else {
                    None
                };
                if let Some(b) = byte {
                    ram.write_bytes(addr + i, &[b]);
                }
            }
            pos += len as u64;
        }
        (data_len + 1) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ram::BASE;

    fn w32(ram: &mut Ram, a: u64, v: u32) {
        ram.write_bytes(a, &v.to_le_bytes());
    }

    fn setup(dev: &mut VirtioBlk, ram: &mut Ram) -> (u64, u64, u64) {
        let (desc, avail, used) = (BASE, BASE + 0x1000, BASE + 0x2000);
        assert_eq!(dev.read(0, 4), Some(MAGIC as u64));
        assert_eq!(dev.read(8, 4), Some(2));
        dev.write(0x70, 4, 1 | 2 | 8).unwrap();
        dev.write(0x30, 4, 0).unwrap();
        dev.write(0x38, 4, 8).unwrap();
        dev.write(0x80, 4, desc).unwrap();
        dev.write(0x84, 4, desc >> 32).unwrap();
        dev.write(0x90, 4, avail).unwrap();
        dev.write(0xa0, 4, used).unwrap();
        dev.write(0x44, 4, 1).unwrap();
        dev.write(0x70, 4, 15).unwrap();
        let _ = ram;
        (desc, avail, used)
    }

    fn desc(ram: &mut Ram, base: u64, i: u64, addr: u64, len: u32, flags: u16, next: u16) {
        let mut d = [0u8; 16];
        d[0..8].copy_from_slice(&addr.to_le_bytes());
        d[8..12].copy_from_slice(&len.to_le_bytes());
        d[12..14].copy_from_slice(&flags.to_le_bytes());
        d[14..16].copy_from_slice(&next.to_le_bytes());
        ram.write_bytes(base + 16 * i, &d);
    }

    #[test]
    fn read_and_write_sectors() {
        let mut img = vec![0u8; 4 * 512];
        img[512..517].copy_from_slice(b"hello");
        let mut dev = VirtioBlk::new(Disk::Memory(img), false);
        let mut ram = Ram::new(1 << 16);
        let (d, avail, used) = setup(&mut dev, &mut ram);
        assert_eq!(dev.read(0x100, 4), Some(4));
        // Read sector 1.
        let hdr = BASE + 0x3000;
        let buf = BASE + 0x4000;
        let st = BASE + 0x5000;
        ram.write_bytes(hdr, &[0; 8]);
        ram.write_bytes(hdr + 8, &1u64.to_le_bytes());
        desc(&mut ram, d, 0, hdr, 16, DESC_NEXT, 1);
        desc(&mut ram, d, 1, buf, 512, DESC_NEXT | DESC_WRITE, 2);
        desc(&mut ram, d, 2, st, 1, DESC_WRITE, 0);
        ram.write_bytes(avail + 4, &0u16.to_le_bytes());
        ram.write_bytes(avail + 2, &1u16.to_le_bytes());
        ram.write_bytes(st, &[0xff]);
        dev.write(0x50, 4, 0).unwrap();
        assert!(dev.notified);
        dev.process(&mut ram);
        let mut got = [0u8; 5];
        ram.read_bytes(buf, &mut got);
        assert_eq!(&got, b"hello");
        let mut s = [0u8];
        ram.read_bytes(st, &mut s);
        assert_eq!(s[0], S_OK);
        let mut u = [0u8; 2];
        ram.read_bytes(used + 2, &mut u);
        assert_eq!(u16::from_le_bytes(u), 1);
        assert!(dev.irq());
        dev.write(0x64, 4, 1).unwrap();
        assert!(!dev.irq());

        // Write sector 3, then read it back.
        w32(&mut ram, hdr, T_OUT);
        ram.write_bytes(hdr + 8, &3u64.to_le_bytes());
        ram.write_bytes(buf, &[7u8; 512]);
        desc(&mut ram, d, 1, buf, 512, DESC_NEXT, 2);
        ram.write_bytes(avail + 6, &0u16.to_le_bytes());
        ram.write_bytes(avail + 2, &2u16.to_le_bytes());
        dev.write(0x50, 4, 0).unwrap();
        dev.process(&mut ram);
        ram.read_bytes(st, &mut s);
        assert_eq!(s[0], S_OK);
        if let Disk::Memory(v) = &dev.disk {
            assert_eq!(v[3 * 512], 7);
        }
        // Out of range sector fails.
        w32(&mut ram, hdr, T_IN);
        ram.write_bytes(hdr + 8, &9u64.to_le_bytes());
        desc(&mut ram, d, 1, buf, 512, DESC_NEXT | DESC_WRITE, 2);
        ram.write_bytes(avail + 8, &0u16.to_le_bytes());
        ram.write_bytes(avail + 2, &3u16.to_le_bytes());
        dev.process(&mut ram);
        ram.read_bytes(st, &mut s);
        assert_eq!(s[0], S_IOERR);
        assert_eq!(dev.requests, 3);
    }
}
