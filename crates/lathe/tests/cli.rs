//! Runs the `lathe` binary.

use std::path::{Path, PathBuf};
use std::process::Command;

fn lathe() -> Command {
    Command::new(env!("CARGO_BIN_EXE_lathe"))
}

fn repo(p: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(p)
}

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("lathe-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn asm_run_and_disasm() {
    let elf = tmp("hello.elf");
    let st = lathe().args(["asm"]).arg(repo("examples/hello.s")).arg("-o").arg(&elf).status().unwrap();
    assert!(st.success());
    let out = lathe().arg("run").arg(&elf).output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "Hello from lathe!\n");
    let dis = lathe().arg("disasm").arg(&elf).output().unwrap();
    let text = String::from_utf8_lossy(&dis.stdout);
    assert!(text.contains("<_start>:"), "{text}");
    assert!(text.contains("auipc   a0,0x1"), "{text}");
    assert!(text.contains("beqz    t1,"), "{text}");
}

#[test]
fn flat_binary_runs_raw() {
    let bin = tmp("hello.bin");
    let st = lathe().arg("asm").arg(repo("examples/hello.s")).arg("--binary").arg("-o").arg(&bin).status().unwrap();
    assert!(st.success());
    let out = lathe().arg("run").arg(&bin).arg("--raw").output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "Hello from lathe!\n");
}

#[test]
fn exit_codes() {
    let fail = tmp("fail.s");
    std::fs::write(&fail, "li t0, 0x100000\n li t1, (42 << 16) | 0x3333\n sw t1, 0(t0)\n").unwrap();
    assert_eq!(lathe().arg("run").arg(&fail).status().unwrap().code(), Some(42));
    let spin = tmp("spin.s");
    std::fs::write(&spin, "1: j 1b\n").unwrap();
    let out = lathe().arg("run").arg(&spin).args(["-n", "1000"]).output().unwrap();
    assert_eq!(out.status.code(), Some(124));
    assert!(String::from_utf8_lossy(&out.stderr).contains("instruction limit"));
    let bad = tmp("bad.s");
    std::fs::write(&bad, "nop\naddi a0, a0\n").unwrap();
    let out = lathe().arg("asm").arg(&bad).output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("bad.s:2: error: `addi` expects 3 operands, got 2"), "{err}");
}

#[test]
fn trace_and_stats() {
    let out =
        lathe().arg("run").arg(repo("examples/hello.s")).args(["--trace", "--stats", "-n", "5"]).output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("auipc   a0,0x1"), "{err}");
    assert!(err.contains("instructions in"), "{err}");
}

#[test]
fn kernel_with_disk_file() {
    // The disk is opened read-only so the checked-in image is never written.
    let out = lathe()
        .arg("run")
        .arg(repo("kernel/kernel.s"))
        .arg("--disk")
        .arg(repo("kernel/disk.img"))
        .arg("--disk-ro")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    let expected = std::fs::read_to_string(repo("tests/kernel/expected.txt")).unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
}

#[test]
fn dtb_dump() {
    let out = lathe().args(["dtb", "--disk"]).output().unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("riscv,isa = \"rv64imac_zicsr_zifencei\";"), "{text}");
    assert!(text.contains("virtio_mmio@10001000"));
    let file = tmp("m.dtb");
    assert!(lathe().args(["dtb", "-o"]).arg(&file).status().unwrap().success());
    assert_eq!(&std::fs::read(&file).unwrap()[..4], &[0xd0, 0x0d, 0xfe, 0xed]);
}

#[test]
fn usage_errors() {
    assert_eq!(lathe().status().unwrap().code(), Some(2));
    let out = lathe().arg("frob").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("unknown command"));
    let out = lathe().args(["run", "x.s", "--mem", "12"]).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("memory size"));
}

#[test]
fn piped_stdin_reaches_the_uart() {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = lathe()
        .arg("run")
        .arg(repo("examples/upper.s"))
        .args(["--stdin", "-n", "100000000"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"abc xyz\n").unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ABC XYZ\nbytes: 8\n");
}

#[test]
fn listing_and_defines() {
    let out = lathe()
        .arg("asm")
        .arg(repo("examples/sieve.s"))
        .args(["-o"])
        .arg(tmp("s.elf"))
        .args(["--listing", "-D", "N=1000"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("<_start>:"), "{text}");
    assert!(text.contains("la      sp, stack_top"), "{text}");
    assert!(text.contains("(1000 bytes)"), "{text}");
    let out =
        lathe().arg("run").arg(repo("examples/sieve.s")).args(["-D", "N=1000", "-D", "ROUNDS=1"]).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout), "primes below 1000: 168\n");
    let out = lathe().arg("asm").arg(repo("examples/sieve.s")).args(["-D", "9x=1"]).output().unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).contains("bad symbol name"));
}
