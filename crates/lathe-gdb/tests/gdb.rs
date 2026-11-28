//! Drives the stub over TCP the way GDB does.

use lathe_emu::{Config, Exit, Machine, Output};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

struct Client {
    s: TcpStream,
}

impl Client {
    fn read_byte(&mut self) -> u8 {
        let mut b = [0u8];
        self.s.read_exact(&mut b).expect("read from stub");
        b[0]
    }

    fn send_raw(&mut self, body: &str) {
        let sum = body.bytes().fold(0u8, |a, b| a.wrapping_add(b));
        write!(self.s, "${body}#{sum:02x}").unwrap();
        self.s.flush().unwrap();
    }

    fn recv(&mut self) -> String {
        while self.read_byte() != b'$' {}
        let mut body = Vec::new();
        loop {
            match self.read_byte() {
                b'#' => break,
                b => body.push(b),
            }
        }
        let cs = [self.read_byte(), self.read_byte()];
        let sum = body.iter().fold(0u8, |a, &b| a.wrapping_add(b));
        assert_eq!(u8::from_str_radix(std::str::from_utf8(&cs).unwrap(), 16).unwrap(), sum, "checksum");
        self.s.write_all(b"+").unwrap();
        String::from_utf8(body).unwrap()
    }

    fn cmd(&mut self, body: &str) -> String {
        self.send_raw(body);
        assert_eq!(self.read_byte(), b'+', "ack for {body}");
        self.recv()
    }
}

fn le(v: u64) -> String {
    v.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

const PROGRAM: &str = "
_start:
    li      a0, 1
    li      a1, 2
target:
    add     a2, a0, a1
    la      t0, word
    sw      a2, 0(t0)
loop_head:
    addi    a3, a3, 1
    li      t1, 0x100000
    li      t2, 0x5555
    sw      t2, 0(t1)
    j       .
    .data
word: .word 0
";

#[test]
fn gdb_session() {
    let out = lathe_asm::assemble_str("t.s", PROGRAM, &Default::default()).unwrap();
    let target = out.symbol("target").unwrap();
    let word = out.symbol("word").unwrap();
    let elf = out.elf_bytes();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let mut m = Machine::new(Config { output: Output::Capture, ram_size: 4 << 20, ..Default::default() });
        m.load_elf(&elf).unwrap();
        lathe_gdb::serve_listener(&mut m, listener, 1_000_000).unwrap()
    });
    let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut c = Client { s };

    assert!(c.cmd("qSupported:multiprocess+;swbreak+").contains("qXfer:features:read+"));
    let xml = c.cmd("qXfer:features:read:target.xml:0,ffff");
    assert!(xml.starts_with('l') && xml.contains("riscv:rv64"));
    assert_eq!(c.cmd("?"), "S05");
    // LLDB extensions.
    assert!(c.cmd("qHostInfo").starts_with("triple:7269736376"));
    assert!(c.cmd("qRegisterInfo20").contains("name:pc;"));
    assert!(c.cmd("qRegisterInfoa").contains("alt-name:a0;"));
    assert_eq!(c.cmd("qRegisterInfo21"), "E45");
    assert_eq!(c.cmd("Hg0"), "OK");

    // Registers: 33 values, pc last.
    let regs = c.cmd("g");
    assert_eq!(regs.len(), 33 * 16);
    assert_eq!(&regs[32 * 16..], le(0x8000_0000));
    assert_eq!(c.cmd("p20"), le(0x8000_0000));

    // Memory: the first instruction is `li a0, 1` = 0x00100513.
    assert_eq!(c.cmd("m80000000,4"), "13051000");
    assert!(c.cmd("m0,4").starts_with('E'));

    // Breakpoint, continue, and the registers at the stop.
    assert_eq!(c.cmd(&format!("Z0,{target:x},4")), "OK");
    let stop = c.cmd("c");
    assert!(stop.starts_with("T05"), "{stop}");
    assert_eq!(c.cmd("p20"), le(target));
    assert_eq!(c.cmd("pa"), le(1));
    assert_eq!(c.cmd("pb"), le(2));

    // Change a1, then single-step the add.
    assert_eq!(c.cmd(&format!("Pb={}", le(40))), "OK");
    assert_eq!(c.cmd("s"), "S05");
    assert_eq!(c.cmd("pc"), le(41));
    assert_eq!(c.cmd("p20"), le(target + 4));

    // Write memory, read it back.
    assert_eq!(c.cmd(&format!("M{word:x},4:78563412")), "OK");
    assert_eq!(c.cmd(&format!("m{word:x},4")), "78563412");
    // Binary write with an escaped byte (0x7d = '}').
    let body = format!("X{word:x},2:}}]\x01");
    c.send_raw(&body);
    assert_eq!(c.read_byte(), b'+');
    assert_eq!(c.recv(), "OK");
    assert_eq!(c.cmd(&format!("m{word:x},2")), "7d01");

    // Remove the breakpoint and run to the end: the guest powers off.
    assert_eq!(c.cmd(&format!("z0,{target:x},4")), "OK");
    assert_eq!(c.cmd("c"), "W00");
    drop(c);
    assert_eq!(server.join().unwrap(), Exit::Poweroff(0));
}

#[test]
fn ctrl_c_interrupts_a_running_target() {
    let out = lathe_asm::assemble_str("t.s", "_start: j _start", &Default::default()).unwrap();
    let elf = out.elf_bytes();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let mut m = Machine::new(Config { output: Output::Capture, ram_size: 4 << 20, ..Default::default() });
        m.load_elf(&elf).unwrap();
        lathe_gdb::serve_listener(&mut m, listener, u64::MAX).unwrap()
    });
    let s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let mut c = Client { s };
    assert_eq!(c.cmd("QStartNoAckMode"), "OK");
    // In no-ack mode there are no '+' bytes.
    c.send_raw("c");
    std::thread::sleep(Duration::from_millis(50));
    c.s.write_all(&[0x03]).unwrap();
    assert_eq!(c.recv(), "S05");
    c.send_raw("k");
    drop(c);
    assert_eq!(server.join().unwrap(), Exit::Interrupted);
}
