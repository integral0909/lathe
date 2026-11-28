//! Runs the example programs (with smaller sizes) and checks their output.

use lathe_emu::{Config, Exit, Machine, Output};
use std::path::Path;

fn run_example(file: &str, defines: &[(&str, i64)]) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(file);
    let opts = lathe_asm::Options {
        defines: defines.iter().map(|(n, v)| (n.to_string(), *v)).collect(),
        ..Default::default()
    };
    let out = lathe_asm::assemble_file(&path, &opts).unwrap_or_else(|e| panic!("{e:?}"));
    let mut m = Machine::new(Config { output: Output::Capture, ram_size: 16 << 20, ..Default::default() });
    m.load_elf(&out.elf_bytes()).unwrap();
    assert_eq!(m.run(500_000_000), Exit::Poweroff(0));
    String::from_utf8(m.uart_output().to_vec()).unwrap()
}

#[test]
fn hello() {
    assert_eq!(run_example("hello.s", &[]), "Hello from lathe!\n");
}

#[test]
fn sieve() {
    let out = run_example("sieve.s", &[("N", 100_000), ("ROUNDS", 1)]);
    assert_eq!(out, "primes below 100000: 9592\n");
}

#[test]
fn crc32() {
    // zlib.crc32 of the same 64 KiB xorshift buffer.
    let out = run_example("crc32.s", &[("ROUNDS", 1)]);
    assert_eq!(out, "crc32: 1747828570\n");
}

#[test]
fn countdown_loop() {
    assert_eq!(run_example("loop.s", &[("COUNT", 1000)]), "");
}
