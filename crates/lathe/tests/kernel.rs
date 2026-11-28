//! Boots the teaching kernel and compares its console output with the
//! transcript in tests/kernel/expected.txt.

use lathe_emu::{Config, Disk, Exit, Machine, Output};
use std::path::Path;

fn repo(p: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(p)
}

fn boot(compress: bool, disk: Option<Vec<u8>>) -> (Exit, String, Machine) {
    let opts = lathe_asm::Options { compress, ..Default::default() };
    let out = lathe_asm::assemble_file(&repo("kernel/kernel.s"), &opts)
        .unwrap_or_else(|e| panic!("{}", e.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")));
    let mut m = Machine::new(Config {
        output: Output::Capture,
        ram_size: 16 << 20,
        disk: disk.map(Disk::Memory),
        ..Default::default()
    });
    m.load_elf(&out.elf_bytes()).unwrap();
    let exit = m.run(50_000_000);
    let text = String::from_utf8_lossy(m.uart_output()).into_owned();
    (exit, text, m)
}

fn disk_image() -> Vec<u8> {
    std::fs::read(repo("kernel/disk.img")).unwrap()
}

#[test]
fn transcript_matches() {
    let (exit, text, m) = boot(false, Some(disk_image()));
    let expected = std::fs::read_to_string(repo("tests/kernel/expected.txt")).unwrap();
    assert_eq!(exit, Exit::Poweroff(0), "output so far:\n{text}");
    assert_eq!(text, expected);
    // Preemption happened: the timer interrupted user code many times.
    assert!(m.stats.interrupts >= 20, "{} interrupts", m.stats.interrupts);
}

#[test]
fn compressed_build_behaves_the_same() {
    let (exit, text, _) = boot(true, Some(disk_image()));
    assert_eq!(exit, Exit::Poweroff(0), "output so far:\n{text}");
    let expected = std::fs::read_to_string(repo("tests/kernel/expected.txt")).unwrap();
    // Everything except the faulting pc, which depends on code size.
    let strip = |s: &str| s.lines().filter(|l| !l.contains("killed")).map(str::to_string).collect::<Vec<_>>();
    assert_eq!(strip(&text), strip(&expected));
    assert!(text.contains("pid 5 (fault) killed: load page fault at 0x80000000"));
}

#[test]
fn runs_without_a_disk() {
    let (exit, text, _) = boot(false, None);
    assert_eq!(exit, Exit::Poweroff(0), "output so far:\n{text}");
    assert!(text.contains("[kernel] no virtio disk"));
    assert!(text.contains("disk: read failed"));
    assert!(text.contains("pid 4 (disk) exited with code 1"));
    assert!(text.contains("all processes finished"));
}
