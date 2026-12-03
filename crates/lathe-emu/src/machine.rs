//! The machine: one hart, its bus and the main loop.

use crate::bus::Bus;
use crate::csr::{ip, status, Csrs};
use crate::dev::syscon::Request;
use crate::dev::uart::{Output, Uart};
use crate::dev::virtio::{Disk, VirtioBlk};
use crate::fdt::{machine_dtb, MachineInfo};
use crate::mmu::{Access, Tlb};
use crate::ram::{self, Ram};
use crate::trap::{cause, cause_name, Priv, Trap, INTERRUPT};
use lathe_isa::{decode16, decode32, Inst};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;

/// Timer ticks per second advertised in the device tree. `mtime` advances
/// by one per instruction, so this is also the nominal instruction rate.
pub const TIMEBASE: u32 = 10_000_000;

/// How often (in instructions) device input and interrupts are polled when
/// nothing else asks for a check.
const POLL_INTERVAL: u64 = 4096;

/// Architectural state of the hart.
#[derive(Clone, Debug)]
pub struct Hart {
    pub x: [u64; 32],
    pub pc: u64,
    pub prv: Priv,
    pub csr: Csrs,
    /// LR/SC reservation (physical address).
    pub reservation: Option<u64>,
}

/// Why [`Machine::run`] returned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Exit {
    /// The guest powered off through the test device with this code.
    Poweroff(u32),
    /// The guest asked for a reset.
    Reset,
    /// The instruction budget ran out.
    Limit,
    /// The hart cannot make progress.
    Halted(String),
    /// Execution reached a debugger breakpoint.
    Breakpoint,
    /// The stop flag was raised (Ctrl-C or debugger).
    Interrupted,
}

/// Machine configuration.
pub struct Config {
    pub ram_size: u64,
    pub disk: Option<Disk>,
    pub disk_read_only: bool,
    pub output: Output,
    pub bootargs: String,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            ram_size: 128 << 20,
            disk: None,
            disk_read_only: false,
            output: Output::Stdout,
            bootargs: String::new(),
        }
    }
}

/// Counters reported by `--stats`.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub exceptions: u64,
    pub interrupts: u64,
}

pub struct Machine {
    pub hart: Hart,
    pub bus: Bus,
    pub tlb: Tlb,
    /// Instructions executed (including ones that trapped).
    pub cycle: u64,
    next_event: u64,
    end: u64,
    fetch_vpage: u64,
    fetch_off: usize,
    wfi: bool,
    halt: Option<String>,
    pub trace: Option<Box<dyn Write + Send>>,
    pub dtb: Vec<u8>,
    pub dtb_addr: u64,
    pub input: Option<Receiver<u8>>,
    pub stop: Arc<AtomicBool>,
    pub breakpoints: Vec<u64>,
    at_breakpoint: bool,
    pub stats: Stats,
}

impl Machine {
    pub fn new(cfg: Config) -> Machine {
        let virtio = cfg.disk.map(|d| VirtioBlk::new(d, cfg.disk_read_only));
        let info = MachineInfo {
            ram_base: ram::BASE,
            ram_size: cfg.ram_size,
            timebase: TIMEBASE,
            bootargs: cfg.bootargs.clone(),
            has_disk: virtio.is_some(),
        };
        let dtb = machine_dtb(&info);
        let ram = Ram::new(cfg.ram_size as usize);
        let dtb_addr = (ram::BASE + ram.size() - dtb.len() as u64) & !0xfff;
        let mut m = Machine {
            hart: Hart { x: [0; 32], pc: ram::BASE, prv: Priv::Machine, csr: Csrs::new(), reservation: None },
            bus: Bus::new(ram, Uart::new(cfg.output), virtio),
            tlb: Tlb::default(),
            cycle: 0,
            next_event: 0,
            end: u64::MAX,
            fetch_vpage: 1,
            fetch_off: 0,
            wfi: false,
            halt: None,
            trace: None,
            dtb,
            dtb_addr,
            input: None,
            stop: Arc::new(AtomicBool::new(false)),
            breakpoints: Vec::new(),
            at_breakpoint: false,
            stats: Stats::default(),
        };
        let dtb = m.dtb.clone();
        m.bus.ram.write_bytes(dtb_addr, &dtb);
        m.hart.x[11] = dtb_addr;
        m
    }

    /// Load an ELF executable into RAM and set the entry point.
    pub fn load_elf(&mut self, bytes: &[u8]) -> Result<u64, String> {
        let elf = lathe_elf::parse(bytes).map_err(|e| e.to_string())?;
        if elf.machine != lathe_elf::EM_RISCV {
            return Err(format!("ELF machine {} is not RISC-V", elf.machine));
        }
        for seg in &elf.segments {
            if seg.memsz == 0 {
                continue;
            }
            let end = seg.paddr.checked_add(seg.memsz).ok_or("segment wraps around")?;
            if self.bus.ram.offset(seg.paddr, seg.memsz).is_none() {
                return Err(format!(
                    "segment {:#x}..{:#x} is outside RAM {:#x}..{:#x}",
                    seg.paddr,
                    end,
                    ram::BASE,
                    ram::BASE + self.bus.ram.size()
                ));
            }
            if end > self.dtb_addr {
                return Err(format!("segment ending at {end:#x} overlaps the device tree at {:#x}", self.dtb_addr));
            }
            let mut data = seg.data.clone();
            data.resize(seg.memsz as usize, 0);
            self.bus.ram.write_bytes(seg.paddr, &data);
        }
        self.hart.pc = elf.entry;
        Ok(elf.entry)
    }

    /// Load a raw binary at `addr` and set the entry point to it.
    pub fn load_raw(&mut self, bytes: &[u8], addr: u64) -> Result<(), String> {
        if self.bus.ram.offset(addr, bytes.len() as u64).is_none() || addr + bytes.len() as u64 > self.dtb_addr {
            return Err(format!("{} bytes at {addr:#x} do not fit in RAM below the device tree", bytes.len()));
        }
        self.bus.ram.write_bytes(addr, bytes);
        self.hart.pc = addr;
        Ok(())
    }

    /// Captured UART output (when the output mode captures).
    pub fn uart_output(&self) -> &[u8] {
        &self.bus.uart.captured
    }

    pub fn mtime(&self) -> u64 {
        self.bus.clint.mtime(self.cycle)
    }

    /// Pending interrupt bits as seen in `mip`.
    pub fn mip(&self) -> u64 {
        let mut v = self.hart.csr.mip_sw;
        if self.bus.clint.msip {
            v |= ip::MSIP;
        }
        if self.mtime() >= self.bus.clint.mtimecmp {
            v |= ip::MTIP;
        }
        if self.bus.plic.irq(0) {
            v |= ip::MEIP;
        }
        if self.bus.plic.irq(1) {
            v |= ip::SEIP;
        }
        v
    }

    /// Make the main loop look at interrupts and devices before the next
    /// instruction.
    #[inline]
    pub fn request_check(&mut self) {
        self.next_event = self.cycle;
    }

    /// Invalidates the cached fetch-page translation, so the next fetch
    /// walks the page table again.
    #[inline]
    pub fn flush_fetch(&mut self) {
        self.fetch_vpage = 1;
    }

    /// The highest-priority interrupt that should be taken now.
    pub fn pending_interrupt(&self) -> Option<u64> {
        let c = &self.hart.csr;
        let pending = self.mip() & c.mie;
        if pending == 0 {
            return None;
        }
        let prv = self.hart.prv;
        let pick = |bits: u64| -> Option<u64> { [11u64, 3, 7, 9, 1, 5].into_iter().find(|&b| bits & (1 << b) != 0) };
        let m = pending & !c.mideleg;
        if m != 0 && (prv < Priv::Machine || c.mstatus & status::MIE != 0) {
            return pick(m);
        }
        let s = pending & c.mideleg;
        if s != 0 && (prv < Priv::Supervisor || (prv == Priv::Supervisor && c.mstatus & status::SIE != 0)) {
            return pick(s);
        }
        None
    }

    /// Enter a trap handler.
    pub fn take_trap(&mut self, cause_val: u64, tval: u64) {
        let interrupt = cause_val & INTERRUPT != 0;
        let code = cause_val & !INTERRUPT;
        if interrupt {
            self.stats.interrupts += 1;
        } else {
            self.stats.exceptions += 1;
        }
        let pc = self.hart.pc;
        let prv = self.hart.prv;
        if let Some(t) = &mut self.trace {
            let _ = writeln!(
                t,
                "trap: {} (cause {:#x}) tval {:#x} at pc {:#x} from {}",
                cause_name(cause_val),
                cause_val,
                tval,
                pc,
                prv.letter()
            );
        }
        self.hart.reservation = None;
        let c = &mut self.hart.csr;
        let deleg = if interrupt { c.mideleg } else { c.medeleg };
        let (vec_base, mode_vectored) = if prv != Priv::Machine && (deleg >> code) & 1 != 0 {
            c.scause = cause_val;
            c.sepc = pc;
            c.stval = tval;
            let mut ms = c.mstatus & !(status::SPIE | status::SIE | status::SPP);
            if c.mstatus & status::SIE != 0 {
                ms |= status::SPIE;
            }
            if prv == Priv::Supervisor {
                ms |= status::SPP;
            }
            c.mstatus = ms;
            self.hart.prv = Priv::Supervisor;
            (c.stvec & !3, c.stvec & 1 == 1)
        } else {
            c.mcause = cause_val;
            c.mepc = pc;
            c.mtval = tval;
            let mut ms = c.mstatus & !(status::MPIE | status::MIE | status::MPP);
            if c.mstatus & status::MIE != 0 {
                ms |= status::MPIE;
            }
            ms |= (prv as u64) << status::MPP_SHIFT;
            c.mstatus = ms;
            self.hart.prv = Priv::Machine;
            (c.mtvec & !3, c.mtvec & 1 == 1)
        };
        self.hart.pc = if mode_vectored && interrupt { vec_base + 4 * code } else { vec_base };
        self.flush_fetch();
        self.request_check();
    }

    fn exception(&mut self, t: Trap) {
        self.take_trap(t.cause, t.tval);
        // A handler that cannot be fetched would trap forever.
        if matches!(t.cause, cause::INST_ACCESS | cause::INST_PAGE_FAULT) && self.hart.pc == t.tval {
            self.halt = Some(format!(
                "{} at {:#x}, which is also the trap handler address; the hart cannot make progress",
                cause_name(t.cause),
                t.tval
            ));
        }
    }

    /// Run until an exit condition or until `limit` more instructions ran.
    pub fn run(&mut self, limit: u64) -> Exit {
        self.end = self.cycle.saturating_add(limit);
        self.next_event = self.cycle;
        let exit = if self.breakpoints.is_empty() {
            self.at_breakpoint = false;
            self.run_fast()
        } else {
            self.run_debug()
        };
        self.bus.uart.flush();
        exit
    }

    fn run_fast(&mut self) -> Exit {
        loop {
            if self.cycle >= self.next_event {
                if let Some(e) = self.events() {
                    return e;
                }
                if self.wfi {
                    continue;
                }
            }
            self.step();
        }
    }

    /// The same loop with a breakpoint check before every instruction.
    fn run_debug(&mut self) -> Exit {
        // After stopping at a breakpoint, the next run executes that
        // instruction instead of stopping again.
        let mut skip_bp = std::mem::take(&mut self.at_breakpoint);
        loop {
            if self.cycle >= self.next_event {
                if let Some(e) = self.events() {
                    return e;
                }
                if self.wfi {
                    continue;
                }
            }
            if !skip_bp && self.breakpoints.contains(&self.hart.pc) {
                self.at_breakpoint = true;
                return Exit::Breakpoint;
            }
            skip_bp = false;
            self.step();
        }
    }

    /// Execute one instruction (or take one trap).
    #[inline(always)]
    pub fn step(&mut self) {
        let pc = self.hart.pc;
        // Fast path: same page as the last fetch and already decoded.
        let mut inst = ram::EMPTY;
        if pc & !0xfff == self.fetch_vpage {
            inst = self.bus.ram.cached_inst(self.fetch_off + (pc & 0xfff) as usize);
        }
        if inst.len == 0 {
            inst = match self.fetch_slow(pc) {
                Ok(i) => i,
                Err(t) => {
                    self.exception(t);
                    self.cycle += 1;
                    return;
                }
            };
        }
        if self.trace.is_some() {
            self.trace_inst(inst);
        }
        if let Err(t) = self.exec(inst) {
            self.exec_trap(t);
        }
        self.cycle += 1;
    }

    #[cold]
    #[inline(never)]
    fn exec_trap(&mut self, t: Trap) {
        let t = if t.cause == cause::ILLEGAL_INST && t.tval == 0 { Trap::new(t.cause, self.inst_bits()) } else { t };
        self.exception(t);
    }

    /// Raw bits of the instruction at pc (for illegal-instruction tval and traces).
    pub fn inst_bits(&mut self) -> u64 {
        let mut b = [0u8; 4];
        let n = self.debug_read(self.hart.pc, &mut b, Access::Fetch);
        if n < 2 {
            return 0;
        }
        let lo = u16::from_le_bytes([b[0], b[1]]);
        if lo & 3 != 3 {
            lo as u64
        } else if n == 4 {
            u32::from_le_bytes(b) as u64
        } else {
            0
        }
    }

    #[cold]
    #[inline(never)]
    fn trace_inst(&mut self, inst: Inst) {
        let pc = self.hart.pc;
        let raw = self.inst_bits();
        let text = lathe_isa::disasm(&inst, pc, lathe_isa::Style::default());
        let width = if inst.len == 2 { format!("    {:04x}", raw) } else { format!("{:08x}", raw) };
        let prv = self.hart.prv.letter();
        let cycle = self.cycle;
        if let Some(t) = &mut self.trace {
            let _ = writeln!(t, "{cycle:>10} {prv} {pc:016x}: {width}  {text}");
        }
    }

    /// Handle everything that is not an instruction. Returns an exit reason
    /// when the run should stop.
    fn events(&mut self) -> Option<Exit> {
        if let Some(req) = self.bus.request.take() {
            return Some(match req {
                Request::Poweroff(code) => Exit::Poweroff(code),
                Request::Reset => Exit::Reset,
            });
        }
        if let Some(h) = self.halt.take() {
            return Some(Exit::Halted(h));
        }
        if self.cycle >= self.end {
            return Some(Exit::Limit);
        }
        if self.stop.swap(false, Ordering::Relaxed) {
            return Some(Exit::Interrupted);
        }
        if let Some(rx) = &self.input {
            let mut got = Vec::new();
            while let Ok(b) = rx.try_recv() {
                got.push(b);
            }
            if !got.is_empty() {
                self.bus.uart.push_input(&got);
            }
        }
        self.bus.update_irqs();
        if self.wfi {
            if self.mip() & self.hart.csr.mie != 0 {
                self.wfi = false;
            } else {
                let now = self.mtime();
                let cmp = self.bus.clint.mtimecmp;
                if self.hart.csr.mie & ip::MTIP != 0 && cmp != u64::MAX && cmp > now {
                    // Nothing else can happen before the timer fires: skip ahead.
                    self.bus.clint.skew = self.bus.clint.skew.wrapping_add(cmp - now);
                    self.next_event = self.cycle;
                    return None;
                }
                if self.input.is_some() && self.hart.csr.mie & (ip::MEIP | ip::SEIP) != 0 {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                    self.bus.clint.skew = self.bus.clint.skew.wrapping_add(TIMEBASE as u64 / 1000);
                    self.next_event = self.cycle;
                    return None;
                }
                return Some(Exit::Halted(format!(
                    "wfi at {:#x} with no enabled interrupt that could wake the hart",
                    self.hart.pc.wrapping_sub(4)
                )));
            }
        }
        if let Some(code) = self.pending_interrupt() {
            self.wfi = false;
            self.take_trap(code | INTERRUPT, 0);
        }
        let mut next = self.end.min(self.cycle + POLL_INTERVAL);
        let now = self.mtime();
        let cmp = self.bus.clint.mtimecmp;
        if cmp > now {
            next = next.min(self.cycle.saturating_add(cmp - now));
        }
        self.next_event = next;
        None
    }

    /// Enter the wait-for-interrupt state.
    pub(crate) fn enter_wfi(&mut self) {
        self.wfi = true;
        self.request_check();
    }

    /// Whether the hart is waiting in `wfi`.
    pub fn waiting(&self) -> bool {
        self.wfi
    }

    /// Translate pc, then return the cached decoding or decode and cache it.
    #[cold]
    #[inline(never)]
    fn fetch_slow(&mut self, pc: u64) -> Result<Inst, Trap> {
        let off = if pc & !0xfff == self.fetch_vpage {
            self.fetch_off + (pc & 0xfff) as usize
        } else {
            self.fetch_translate(pc)?
        };
        let inst = self.bus.ram.cached_inst(off);
        if inst.len != 0 {
            return Ok(inst);
        }
        self.decode_at(pc, off)
    }

    #[cold]
    fn fetch_translate(&mut self, pc: u64) -> Result<usize, Trap> {
        let pa = self.translate(pc, Access::Fetch)?;
        let page = self.bus.ram.offset(pa & !0xfff, 4096).ok_or(Trap::new(cause::INST_ACCESS, pc))?;
        self.fetch_vpage = pc & !0xfff;
        self.fetch_off = page;
        Ok(page + (pc & 0xfff) as usize)
    }

    #[cold]
    fn decode_at(&mut self, pc: u64, off: usize) -> Result<Inst, Trap> {
        let lo = self.bus.ram.read(off, 2) as u16;
        let inst = if lo & 3 != 3 {
            decode16(lo)
        } else if pc & 0xfff <= 0xffc {
            decode32(self.bus.ram.read(off, 4) as u32)
        } else {
            // A 32-bit instruction that crosses into the next page is not cached.
            let pa2 = self.translate(pc + 2, Access::Fetch)?;
            let off2 = self.bus.ram.offset(pa2, 2).ok_or(Trap::new(cause::INST_ACCESS, pc + 2))?;
            let hi = self.bus.ram.read(off2, 2) as u32;
            return Ok(decode32(lo as u32 | (hi << 16)));
        };
        self.bus.ram.code_page(off)[((pc & 0xfff) >> 1) as usize] = inst;
        Ok(inst)
    }

    /// Load `size` bytes from a virtual address.
    #[inline(always)]
    pub fn load(&mut self, va: u64, size: u8) -> Result<u64, Trap> {
        if va & (size as u64 - 1) != 0 {
            return self.load_misaligned(va, size);
        }
        let pa = self.translate(va, Access::Load)?;
        if let Some(off) = self.bus.ram.offset(pa, size as u64) {
            return Ok(self.bus.ram.read(off, size));
        }
        self.mmio_load(pa, va, size)
    }

    #[cold]
    fn mmio_load(&mut self, pa: u64, va: u64, size: u8) -> Result<u64, Trap> {
        self.request_check();
        self.bus.mmio_read(pa, size, self.cycle).ok_or(Trap::new(cause::LOAD_ACCESS, va))
    }

    #[cold]
    fn load_misaligned(&mut self, va: u64, size: u8) -> Result<u64, Trap> {
        let mut v = 0u64;
        for i in 0..size as u64 {
            v |= self.load(va.wrapping_add(i), 1)? << (8 * i);
        }
        Ok(v)
    }

    /// Store `size` bytes to a virtual address.
    #[inline(always)]
    pub fn store(&mut self, va: u64, size: u8, v: u64) -> Result<(), Trap> {
        if va & (size as u64 - 1) != 0 {
            return self.store_misaligned(va, size, v);
        }
        let pa = self.translate(va, Access::Store)?;
        if let Some(off) = self.bus.ram.offset(pa, size as u64) {
            self.bus.ram.write(off, size, v);
            return Ok(());
        }
        self.mmio_store(pa, va, size, v)
    }

    #[cold]
    fn mmio_store(&mut self, pa: u64, va: u64, size: u8, v: u64) -> Result<(), Trap> {
        self.request_check();
        self.bus.mmio_write(pa, size, v, self.cycle).ok_or(Trap::new(cause::STORE_ACCESS, va))
    }

    #[cold]
    fn store_misaligned(&mut self, va: u64, size: u8, v: u64) -> Result<(), Trap> {
        // Check every byte first so a fault leaves memory unchanged.
        for i in 0..size as u64 {
            let pa = self.translate(va.wrapping_add(i), Access::Store)?;
            if self.bus.ram.offset(pa, 1).is_none() {
                return Err(Trap::new(cause::STORE_ACCESS, va));
            }
        }
        for i in 0..size as u64 {
            self.store(va.wrapping_add(i), 1, (v >> (8 * i)) & 0xff)?;
        }
        Ok(())
    }

    /// Physical RAM offset for an atomic access (must be aligned and in RAM).
    pub(crate) fn amo_offset(&mut self, va: u64, size: u8, acc: Access) -> Result<usize, Trap> {
        if va & (size as u64 - 1) != 0 {
            let c = if acc == Access::Load { cause::LOAD_MISALIGNED } else { cause::STORE_MISALIGNED };
            return Err(Trap::new(c, va));
        }
        let pa = self.translate(va, acc)?;
        self.bus.ram.offset(pa, size as u64).ok_or(Trap::new(acc.access_fault(), va))
    }

    /// Read guest memory through the current translation without side
    /// effects. Device memory reads as zero. Returns bytes read.
    pub fn debug_read(&mut self, va: u64, buf: &mut [u8], acc: Access) -> usize {
        for (i, b) in buf.iter_mut().enumerate() {
            let Some(pa) = self.debug_translate(va.wrapping_add(i as u64), acc) else { return i };
            let mut one = [0u8];
            if !self.bus.ram.read_bytes(pa, &mut one) {
                return i;
            }
            *b = one[0];
        }
        buf.len()
    }

    /// Write guest memory through the current translation (RAM only).
    pub fn debug_write(&mut self, va: u64, buf: &[u8]) -> usize {
        for (i, b) in buf.iter().enumerate() {
            let Some(pa) = self.debug_translate(va.wrapping_add(i as u64), Access::Load) else { return i };
            if !self.bus.ram.write_bytes(pa, &[*b]) {
                return i;
            }
        }
        buf.len()
    }
}
