use lathe_emu::mmu::{pte, Access};
use lathe_emu::{Config, Exit, Machine, Output, Priv};

fn machine() -> Machine {
    Machine::new(Config { output: Output::Capture, ram_size: 8 << 20, ..Default::default() })
}

fn boot(src: &str) -> Machine {
    let out = lathe_asm::assemble_str("t.s", src, &Default::default()).unwrap_or_else(|e| panic!("{e:?}"));
    let mut m = machine();
    m.load_elf(&out.elf_bytes()).unwrap();
    m
}

const POWEROFF: &str = "li t0, 0x100000\n li t1, 0x5555\n sw t1, 0(t0)\n1: j 1b\n";

#[test]
fn boot_registers_and_dtb() {
    let m = machine();
    assert_eq!(m.hart.prv, Priv::Machine);
    assert_eq!(m.hart.x[10], 0);
    let dtb = m.hart.x[11];
    assert_eq!(dtb, m.dtb_addr);
    let mut magic = [0u8; 4];
    assert!(m.bus.ram.read_bytes(dtb, &mut magic));
    assert_eq!(magic, [0xd0, 0x0d, 0xfe, 0xed]);
    let tree = lathe_emu::fdt::parse(&m.dtb).unwrap();
    assert!(tree.find("/memory@80000000").is_some());
}

#[test]
fn uart_output_and_poweroff_code() {
    let mut m = boot(&format!(
        "li t0, 0x10000000\n li t1, 'o'\n sb t1, 0(t0)\n li t1, 'k'\n sb t1, 0(t0)\n li t0, 0x100000\n li t1, (3 << 16) | 0x3333\n sw t1, 0(t0)\n{POWEROFF}"
    ));
    assert_eq!(m.run(1000), Exit::Poweroff(3));
    assert_eq!(m.uart_output(), b"ok");
}

#[test]
fn instruction_limit() {
    let mut m = boot("1: addi a0, a0, 1\n j 1b");
    assert_eq!(m.run(1001), Exit::Limit);
    assert_eq!(m.hart.x[10], 501);
    assert_eq!(m.cycle, 1001);
    // Running again continues from where it stopped.
    assert_eq!(m.run(2), Exit::Limit);
    assert_eq!(m.hart.x[10], 502);
}

#[test]
fn wfi_without_wake_source_halts() {
    let mut m = boot("wfi\n j .");
    match m.run(100) {
        Exit::Halted(why) => assert!(why.contains("wfi"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn unfetchable_trap_vector_halts() {
    // mtvec = 0 and an illegal instruction: the handler cannot be fetched.
    let mut m = boot(".word 0");
    match m.run(100) {
        Exit::Halted(why) => assert!(why.contains("trap handler"), "{why}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn decoded_cache_follows_stores() {
    // Overwrite the next instruction without fence.i: the store itself
    // invalidates the decoded page.
    let mut m = boot(
        "la t0, 1f\n la t1, 2f\n lw t2, 0(t1)\n sw t2, 0(t0)\n1: li a0, 1\n li t0, 0x100000\n li t1, 0x5555\n sw t1, 0(t0)\n2: li a0, 2",
    );
    assert_eq!(m.run(100), Exit::Poweroff(0));
    assert_eq!(m.hart.x[10], 2);
    assert!(m.bus.ram.cached_pages >= 1);
}

#[test]
fn external_interrupt_through_plic() {
    // Enable UART receive interrupts, route source 10 to context 0 and
    // wait for the machine external interrupt.
    let src = format!(
        "
        la t0, handler
        csrw mtvec, t0
        li t0, 0x10000001
        li t1, 1
        sb t1, 0(t0)          # IER: receive data available
        li t0, 0x0c000000 + 4 * 10
        li t1, 1
        sw t1, 0(t0)          # priority of source 10
        li t0, 0x0c002000
        li t1, 1 << 10
        sw t1, 0(t0)          # enable for context 0
        li t0, 1 << 11
        csrs mie, t0
        csrsi mstatus, 8
    1:  j 1b
        .align 2
    handler:
        csrr s0, mcause
        li t0, 0x0c200004
        lw s1, 0(t0)          # claim
        li t1, 0x10000000
        lbu s2, 0(t1)         # read the byte (clears the condition)
        sw s1, 0(t0)          # complete
        {POWEROFF}"
    );
    let mut m = boot(&src);
    assert_eq!(m.run(5000), Exit::Limit);
    m.bus.uart.push_input(b"Z");
    assert_eq!(m.run(10000), Exit::Poweroff(0));
    assert_eq!(m.hart.x[8], (1 << 63) | 11);
    assert_eq!(m.hart.x[9], 10);
    assert_eq!(m.hart.x[18], b'Z' as u64);
}

/// Build page tables by hand and check `translate` directly.
#[test]
fn sv39_translate() {
    let mut m = machine();
    let base = 0x8000_0000u64;
    let root = base + 0x10_0000;
    let l1 = root + 0x1000;
    let l0 = root + 0x2000;
    let page = root + 0x3000;
    let wr = |m: &mut Machine, a: u64, v: u64| assert!(m.bus.ram.write_bytes(a, &v.to_le_bytes()));
    let rd = |m: &Machine, a: u64| {
        let mut b = [0u8; 8];
        assert!(m.bus.ram.read_bytes(a, &mut b));
        u64::from_le_bytes(b)
    };
    let pteval = |pa: u64, flags: u64| ((pa >> 12) << 10) | flags;
    // VA 0x1000 -> page (R/W, not accessed yet); VA 0x40000000 gigapage -> base.
    wr(&mut m, root, pteval(l1, pte::V));
    wr(&mut m, l1, pteval(l0, pte::V));
    wr(&mut m, l0 + 8, pteval(page, pte::V | pte::R | pte::W));
    wr(&mut m, root + 8, pteval(base, pte::V | pte::R | pte::X | pte::A));
    m.hart.csr.satp = (8 << 60) | (root >> 12);
    m.hart.prv = Priv::Supervisor;

    assert_eq!(m.translate(0x1234, Access::Load), Ok(page + 0x234));
    assert_eq!(rd(&m, l0 + 8) & (pte::A | pte::D), pte::A);
    let misses = m.tlb.misses;
    assert_eq!(m.translate(0x1238, Access::Load), Ok(page + 0x238));
    assert_eq!(m.tlb.misses, misses, "second access should hit the TLB");
    // A store must set D even after a TLB hit for a load.
    assert_eq!(m.translate(0x1000, Access::Store), Ok(page));
    assert_eq!(rd(&m, l0 + 8) & pte::D, pte::D);
    // Gigapage: 0x40000000 + x -> base + x.
    assert_eq!(m.translate(0x4012_3456, Access::Fetch), Ok(base + 0x12_3456));
    // Not writable.
    assert_eq!(m.translate(0x4000_0000, Access::Store).unwrap_err().cause, 15);
    // Unmapped.
    let e = m.translate(0x2000, Access::Fetch).unwrap_err();
    assert_eq!((e.cause, e.tval), (12, 0x2000));
    // U-mode cannot use S pages.
    m.hart.prv = Priv::User;
    m.flush_translation();
    assert_eq!(m.translate(0x1000, Access::Load).unwrap_err().cause, 13);
    // M-mode bypasses translation.
    m.hart.prv = Priv::Machine;
    assert_eq!(m.translate(0x1000, Access::Load), Ok(0x1000));
    // debug_translate does not touch A/D or the TLB.
    m.hart.prv = Priv::Supervisor;
    wr(&mut m, l0 + 16, pteval(page, pte::V | pte::R));
    assert_eq!(m.debug_translate(0x2010, Access::Load), Some(page + 0x10));
    assert_eq!(rd(&m, l0 + 16) & pte::A, 0);
    // sfence.vma (flush) is needed to see a changed mapping after a hit.
    m.translate(0x1000, Access::Load).unwrap();
    wr(&mut m, l0 + 8, 0);
    assert!(m.translate(0x1000, Access::Load).is_ok());
    m.flush_translation();
    assert_eq!(m.translate(0x1000, Access::Load).unwrap_err().cause, 13);
    assert_eq!(m.tlb.valid(), 0);
}

#[test]
fn virtio_block_from_guest() {
    // A minimal driver: one request reading sector 1 into `buf`.
    let mut img = vec![0u8; 8 * 512];
    img[512..520].copy_from_slice(b"SECTOR-1");
    let src = format!(
        "
        .equ V, 0x10001000
        li s0, V
        lw t0, 0(s0)
        lw t1, 8(s0)          # device id
        mv s5, t1
        li t1, 1 | 2
        sw t1, 0x70(s0)
        li t1, 1
        sw t1, 0x24(s0)       # driver features word 1
        sw t1, 0x20(s0)       # VERSION_1
        li t1, 1 | 2 | 8
        sw t1, 0x70(s0)
        sw zero, 0x30(s0)
        li t1, 8
        sw t1, 0x38(s0)
        la t1, desc
        sw t1, 0x80(s0)
        srli t1, t1, 32
        sw t1, 0x84(s0)
        la t1, avail
        sw t1, 0x90(s0)
        la t1, used
        sw t1, 0xa0(s0)
        li t1, 1
        sw t1, 0x44(s0)
        li t1, 15
        sw t1, 0x70(s0)
        # descriptors
        la t0, desc
        la t1, hdr
        sd t1, 0(t0)
        li t1, 16
        sw t1, 8(t0)
        li t1, 1
        sh t1, 12(t0)
        sh t1, 14(t0)
        la t1, buf
        sd t1, 16(t0)
        li t1, 512
        sw t1, 24(t0)
        li t1, 3
        sh t1, 28(t0)
        li t1, 2
        sh t1, 30(t0)
        la t1, status
        sd t1, 32(t0)
        li t1, 1
        sw t1, 40(t0)
        li t1, 2
        sh t1, 44(t0)
        la t0, avail
        sh zero, 4(t0)
        li t1, 1
        sh t1, 2(t0)
        sw zero, 0x50(s0)     # notify
        la t0, used
        lhu s1, 2(t0)
        la t0, status
        lbu s2, 0(t0)
        la t0, buf
        ld s3, 0(t0)
        lw s4, 0x60(s0)       # interrupt status
        {POWEROFF}
        .data
        .align 4
    desc: .space 16 * 8
    avail: .space 64
        .align 4
    used: .space 128
    hdr: .word 0, 0
        .dword 1
    buf: .space 512
    status: .byte 0xff
    "
    );
    let out = lathe_asm::assemble_str("t.s", &src, &Default::default()).unwrap();
    let mut m = Machine::new(Config {
        output: Output::Capture,
        ram_size: 8 << 20,
        disk: Some(lathe_emu::Disk::Memory(img)),
        ..Default::default()
    });
    m.load_elf(&out.elf_bytes()).unwrap();
    assert_eq!(m.run(10_000), Exit::Poweroff(0));
    assert_eq!(m.hart.x[21], 2, "device id");
    assert_eq!(m.hart.x[9], 1, "used index");
    assert_eq!(m.hart.x[18], 0, "status");
    assert_eq!(m.hart.x[19], u64::from_le_bytes(*b"SECTOR-1"));
    assert_eq!(m.hart.x[20], 1, "interrupt status");
}

#[test]
fn breakpoints_stop_before_executing() {
    let out = lathe_asm::assemble_str("t.s", "_start: li a0, 1\n target: li a0, 2\n j .", &Default::default()).unwrap();
    let mut m = machine();
    m.load_elf(&out.elf_bytes()).unwrap();
    let target = out.symbol("target").unwrap();
    m.breakpoints.push(target);
    assert_eq!(m.run(100), Exit::Breakpoint);
    assert_eq!(m.hart.pc, target);
    assert_eq!(m.hart.x[10], 1);
}

#[test]
fn trace_output() {
    let mut m = boot(&format!("li a0, 5\n ecall\n{POWEROFF}"));
    let buf = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    struct W(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for W {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    m.trace = Some(Box::new(W(buf.clone())));
    m.run(3);
    let text = String::from_utf8(buf.lock().unwrap().clone()).unwrap();
    assert!(text.contains("li      a0,5"), "{text}");
    assert!(text.contains("trap: environment call from M-mode"), "{text}");
}

#[test]
fn csr_rules() {
    use lathe_emu::csr::addr;
    let mut m = machine();
    // M-mode: everything readable; read-only CSRs reject writes.
    assert!(m.csr_read(addr::MISA).is_ok());
    assert_eq!(m.csr_write(addr::MHARTID, 1).unwrap_err().cause, 2);
    assert_eq!(m.csr_read(0x7c0).unwrap_err().cause, 2);
    // mstatus keeps UXL/SXL and the S view hides M fields.
    m.csr_write(addr::MSTATUS, u64::MAX).unwrap();
    let ms = m.csr_read(addr::MSTATUS).unwrap();
    assert_eq!((ms >> 32) & 0xf, 0xa);
    let ss = m.csr_read(addr::SSTATUS).unwrap();
    assert_eq!(ss & (1 << 3), 0, "MIE is not visible in sstatus");
    assert_ne!(ss & (1 << 1), 0);
    // sie/sip follow mideleg.
    m.csr_write(addr::MIE, u64::MAX).unwrap();
    assert_eq!(m.csr_read(addr::SIE).unwrap(), 0);
    m.csr_write(addr::MIDELEG, u64::MAX).unwrap();
    assert_eq!(m.csr_read(addr::SIE).unwrap(), 0x222);
    m.csr_write(addr::SIP, u64::MAX).unwrap();
    assert_eq!(m.csr_read(addr::SIP).unwrap() & 0x222, 0x2, "only SSIP is writable through sip");
    // S-mode cannot see M CSRs; counters need mcounteren.
    m.hart.prv = Priv::Supervisor;
    assert_eq!(m.csr_read(addr::MSTATUS).unwrap_err().cause, 2);
    assert!(m.csr_read(addr::CYCLE).is_err());
    m.hart.csr.mcounteren = 1;
    assert!(m.csr_read(addr::CYCLE).is_ok());
    assert!(m.csr_read(addr::TIME).is_err());
    // TVM traps satp.
    m.hart.csr.mstatus |= 1 << 20;
    assert!(m.csr_read(addr::SATP).is_err());
    m.hart.csr.mstatus &= !(1 << 20);
    m.csr_write(addr::SATP, (8 << 60) | 0x1234).unwrap();
    assert_eq!(m.csr_read(addr::SATP).unwrap(), (8 << 60) | 0x1234);
    m.csr_write(addr::SATP, 9 << 60).unwrap();
    assert_eq!(m.csr_read(addr::SATP).unwrap(), (8 << 60) | 0x1234, "unsupported mode ignored");
    // U-mode needs scounteren as well.
    m.hart.prv = Priv::User;
    assert!(m.csr_read(addr::CYCLE).is_err());
    m.hart.csr.scounteren = 1;
    assert!(m.csr_read(addr::CYCLE).is_ok());
    assert!(m.csr_read(addr::SSTATUS).is_err());
}

#[test]
fn interrupt_priority_and_delegation() {
    use lathe_emu::csr::ip;
    let mut m = machine();
    m.hart.csr.mie = ip::ALL;
    m.hart.csr.mip_sw = ip::SSIP | ip::STIP;
    m.bus.clint.msip = true;
    // M-mode with MIE clear: nothing is taken.
    assert_eq!(m.pending_interrupt(), None);
    m.hart.csr.mstatus |= 1 << 3;
    assert_eq!(m.pending_interrupt(), Some(3), "MSI first");
    m.bus.clint.msip = false;
    assert_eq!(m.pending_interrupt(), Some(1), "then SSI before STI when not delegated");
    // Delegated S interrupts are not taken in M-mode.
    m.hart.csr.mideleg = ip::S_ALL;
    assert_eq!(m.pending_interrupt(), None);
    // In U-mode they are, regardless of SIE.
    m.hart.prv = Priv::User;
    assert_eq!(m.pending_interrupt(), Some(1));
    m.hart.prv = Priv::Supervisor;
    assert_eq!(m.pending_interrupt(), None, "S-mode with SIE clear");
    m.hart.csr.mstatus |= 1 << 1;
    assert_eq!(m.pending_interrupt(), Some(1));
    // The machine timer beats S interrupts in S-mode.
    m.bus.clint.mtimecmp = 0;
    assert_eq!(m.pending_interrupt(), Some(7));
}

#[test]
fn elf_loader_errors() {
    let mut m = machine();
    assert!(m.load_elf(b"not an elf").is_err());
    let out =
        lathe_asm::assemble_str("t.s", "nop", &lathe_asm::Options { base: 0x1000, ..Default::default() }).unwrap();
    let e = m.load_elf(&out.elf_bytes()).unwrap_err();
    assert!(e.contains("outside RAM"), "{e}");
    let e = m.load_raw(&[0; 16], 0x7000_0000).unwrap_err();
    assert!(e.contains("do not fit"), "{e}");
    m.load_raw(&[0x13, 0, 0, 0], 0x8000_0100).unwrap();
    assert_eq!(m.hart.pc, 0x8000_0100);
}
