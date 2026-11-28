//! Runs every program under `tests/isa`. Each one reports through the test
//! device: exit code 0 is a pass, anything else is the failing case number
//! (or 0x1000 + mcause for an unexpected trap).

use lathe_emu::{Config, Exit, Machine, Output};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/isa")
}

fn programs(dir: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(root().join(dir))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "S"))
        .collect();
    v.sort();
    v
}

fn run(path: &Path) -> Result<(), String> {
    let out = lathe_asm::assemble_file(path, &Default::default())
        .map_err(|e| e.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n"))?;
    let mut m = Machine::new(Config { output: Output::Capture, ram_size: 16 << 20, ..Default::default() });
    m.load_elf(&out.elf_bytes())?;
    match m.run(20_000_000) {
        Exit::Poweroff(0) => Ok(()),
        Exit::Poweroff(c) if c >= 0x1000 => {
            Err(format!("unexpected trap, mcause {:#x}, mepc {:#x}", c - 0x1000, m.hart.csr.mepc))
        }
        Exit::Poweroff(c) => Err(format!("case {c} failed")),
        other => Err(format!("{other:?} at pc {:#x}", m.hart.pc)),
    }
}

fn suite(dir: &str) {
    let progs = programs(dir);
    assert!(!progs.is_empty(), "no programs in {dir}");
    let mut failures = Vec::new();
    for p in &progs {
        if let Err(e) = run(p) {
            failures.push(format!("{}: {e}", p.file_name().unwrap().to_string_lossy()));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} {dir} programs failed:\n{}",
        failures.len(),
        progs.len(),
        failures.join("\n")
    );
}

#[test]
fn rv64ui() {
    suite("rv64ui");
}

#[test]
fn rv64um() {
    suite("rv64um");
}

#[test]
fn rv64ua() {
    suite("rv64ua");
}

#[test]
fn rv64uc() {
    suite("rv64uc");
}

#[test]
fn rv64mi() {
    suite("rv64mi");
}

#[test]
fn rv64si() {
    suite("rv64si");
}

#[test]
fn vm() {
    suite("vm");
}
