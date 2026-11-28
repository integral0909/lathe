//! A GDB remote serial protocol stub for one lathe hart.
//!
//! Supported: register read and write (`g`, `G`, `p`, `P`), memory read
//! and write (`m`, `M`, `X`) through the current address translation,
//! software and hardware breakpoints (`Z0`/`Z1`), continue and single
//! step (`c`, `s`), interrupt with Ctrl-C, detach and kill, and the
//! `target.xml` description so GDB knows the register layout.

use lathe_emu::{Exit, Machine};
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

const TARGET_XML: &str = r#"<?xml version="1.0"?>
<!DOCTYPE target SYSTEM "gdb-target.dtd">
<target version="1.0">
  <architecture>riscv:rv64</architecture>
  <feature name="org.gnu.gdb.riscv.cpu">
    <reg name="zero" bitsize="64" type="int" regnum="0"/>
    <reg name="ra" bitsize="64" type="code_ptr" generic="ra"/>
    <reg name="sp" bitsize="64" type="data_ptr" generic="sp"/>
    <reg name="gp" bitsize="64" type="data_ptr"/>
    <reg name="tp" bitsize="64" type="data_ptr"/>
    <reg name="t0" bitsize="64" type="int"/>
    <reg name="t1" bitsize="64" type="int"/>
    <reg name="t2" bitsize="64" type="int"/>
    <reg name="fp" bitsize="64" type="data_ptr" generic="fp"/>
    <reg name="s1" bitsize="64" type="int"/>
    <reg name="a0" bitsize="64" type="int"/>
    <reg name="a1" bitsize="64" type="int"/>
    <reg name="a2" bitsize="64" type="int"/>
    <reg name="a3" bitsize="64" type="int"/>
    <reg name="a4" bitsize="64" type="int"/>
    <reg name="a5" bitsize="64" type="int"/>
    <reg name="a6" bitsize="64" type="int"/>
    <reg name="a7" bitsize="64" type="int"/>
    <reg name="s2" bitsize="64" type="int"/>
    <reg name="s3" bitsize="64" type="int"/>
    <reg name="s4" bitsize="64" type="int"/>
    <reg name="s5" bitsize="64" type="int"/>
    <reg name="s6" bitsize="64" type="int"/>
    <reg name="s7" bitsize="64" type="int"/>
    <reg name="s8" bitsize="64" type="int"/>
    <reg name="s9" bitsize="64" type="int"/>
    <reg name="s10" bitsize="64" type="int"/>
    <reg name="s11" bitsize="64" type="int"/>
    <reg name="t3" bitsize="64" type="int"/>
    <reg name="t4" bitsize="64" type="int"/>
    <reg name="t5" bitsize="64" type="int"/>
    <reg name="t6" bitsize="64" type="int"/>
    <reg name="pc" bitsize="64" type="code_ptr" generic="pc"/>
  </feature>
</target>
"#;

const ABI: [&str; 32] = [
    "zero", "ra", "sp", "gp", "tp", "t0", "t1", "t2", "fp", "s1", "a0", "a1", "a2", "a3", "a4", "a5", "a6", "a7", "s2",
    "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "t3", "t4", "t5", "t6",
];

/// Instructions run between checks for Ctrl-C from the debugger.
const SLICE: u64 = 100_000;

fn hex_u64_le(v: u64) -> String {
    v.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect()
}

fn parse_hex(s: &str) -> Option<u64> {
    u64::from_str_radix(s, 16).ok()
}

fn decode_hex_bytes(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn le_hex_to_u64(s: &str) -> Option<u64> {
    let b = decode_hex_bytes(s)?;
    if b.len() != 8 {
        return None;
    }
    Some(u64::from_le_bytes(b.try_into().ok()?))
}

/// Packet framing over a byte stream.
struct Conn {
    stream: TcpStream,
    no_ack: bool,
    /// Print every packet to stderr (set LATHE_GDB_LOG=1).
    log: bool,
    /// Bytes received but not consumed yet.
    pending: Vec<u8>,
}

impl Conn {
    fn byte(&mut self) -> io::Result<u8> {
        if !self.pending.is_empty() {
            return Ok(self.pending.remove(0));
        }
        let mut b = [0u8; 1];
        loop {
            match self.stream.read(&mut b) {
                Ok(0) => return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "debugger disconnected")),
                Ok(_) => return Ok(b[0]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
    }

    /// Read the next packet. Ctrl-C outside a packet is returned as "\x03".
    fn packet(&mut self) -> io::Result<String> {
        loop {
            match self.byte()? {
                b'$' => break,
                0x03 => return Ok("\x03".into()),
                _ => {} // acks and noise
            }
        }
        let mut data = Vec::new();
        loop {
            match self.byte()? {
                b'#' => break,
                b => data.push(b),
            }
        }
        let c1 = self.byte()?;
        let c2 = self.byte()?;
        let want = u8::from_str_radix(&format!("{}{}", c1 as char, c2 as char), 16).unwrap_or(0);
        let sum = data.iter().fold(0u8, |a, &b| a.wrapping_add(b));
        if !self.no_ack {
            self.stream.write_all(if sum == want { b"+" } else { b"-" })?;
        }
        // The X packet carries binary data; keep bytes as Latin-1 chars.
        let pkt: String = data.into_iter().map(|b| b as char).collect();
        if self.log {
            eprintln!("gdb <- {}", pkt.escape_debug());
        }
        Ok(pkt)
    }

    fn send(&mut self, body: &str) -> io::Result<()> {
        if self.log {
            eprintln!("gdb -> {}", body.escape_debug());
        }
        let mut out = Vec::with_capacity(body.len() + 4);
        out.push(b'$');
        let mut sum = 0u8;
        for ch in body.chars() {
            let b = ch as u32 as u8;
            // Escape the framing characters.
            if matches!(b, b'$' | b'#' | b'}' | b'*') {
                out.push(b'}');
                out.push(b ^ 0x20);
                sum = sum.wrapping_add(b'}').wrapping_add(b ^ 0x20);
            } else {
                out.push(b);
                sum = sum.wrapping_add(b);
            }
        }
        out.extend_from_slice(format!("#{sum:02x}").as_bytes());
        self.stream.write_all(&out)?;
        self.stream.flush()?;
        if !self.no_ack {
            // Wait for the acknowledgement; a '-' asks for a resend.
            loop {
                match self.byte()? {
                    b'+' => break,
                    b'-' => self.stream.write_all(&out)?,
                    0x03 => {
                        self.pending.push(0x03);
                        break;
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    /// Non-blocking check for a Ctrl-C from the debugger.
    fn interrupted(&mut self) -> io::Result<bool> {
        self.stream.set_nonblocking(true)?;
        let mut buf = [0u8; 64];
        let r = self.stream.read(&mut buf);
        self.stream.set_nonblocking(false)?;
        match r {
            Ok(0) => Err(io::Error::new(io::ErrorKind::UnexpectedEof, "debugger disconnected")),
            Ok(n) => {
                if buf[..n].contains(&0x03) {
                    return Ok(true);
                }
                self.pending.extend_from_slice(&buf[..n]);
                Ok(false)
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(false),
            Err(e) => Err(e),
        }
    }
}

/// What happened when the target resumed.
enum Stop {
    Trap,
    Exited(u32),
    Halted,
}

/// Bind to 127.0.0.1:`port`, wait for one debugger, and serve it.
/// `limit` caps the number of instructions run in total.
pub fn serve(m: &mut Machine, port: u16, limit: u64) -> io::Result<Exit> {
    let listener = TcpListener::bind(("127.0.0.1", port))?;
    eprintln!("lathe: waiting for GDB on 127.0.0.1:{}", listener.local_addr()?.port());
    serve_listener(m, listener, limit)
}

/// Serve one debugger connection accepted from `listener`.
pub fn serve_listener(m: &mut Machine, listener: TcpListener, limit: u64) -> io::Result<Exit> {
    let (stream, _) = listener.accept()?;
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(Duration::from_secs(3600)))?;
    let log = std::env::var_os("LATHE_GDB_LOG").is_some_and(|v| v != "0");
    let mut c = Conn { stream, no_ack: false, log, pending: Vec::new() };
    let end = m.cycle.saturating_add(limit);
    let mut last_exit: Option<Exit> = None;
    loop {
        let pkt = match c.packet() {
            Ok(p) => p,
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                return Ok(last_exit.unwrap_or(Exit::Interrupted));
            }
            Err(e) => return Err(e),
        };
        let reply = match pkt.as_bytes().first().copied().unwrap_or(0) {
            0x03 => "S02".to_string(),
            b'?' => "S05".into(),
            b'q' => query(&pkt),
            b'Q' if pkt == "QStartNoAckMode" => {
                c.send("OK")?;
                c.no_ack = true;
                continue;
            }
            b'H' => "OK".into(),
            b'T' => "OK".into(),
            b'g' => {
                let mut s: String = m.hart.x.iter().map(|&v| hex_u64_le(v)).collect();
                s.push_str(&hex_u64_le(m.hart.pc));
                s
            }
            b'G' => {
                let body = &pkt[1..];
                let mut ok = body.len() >= 33 * 16;
                if ok {
                    for i in 0..33 {
                        match le_hex_to_u64(&body[i * 16..i * 16 + 16]) {
                            Some(v) if i < 32 => m.hart.x[i] = v,
                            Some(v) => m.hart.pc = v,
                            None => ok = false,
                        }
                    }
                    m.hart.x[0] = 0;
                }
                if ok {
                    "OK".into()
                } else {
                    "E01".into()
                }
            }
            b'p' => match parse_hex(&pkt[1..]) {
                Some(n) if n < 32 => hex_u64_le(m.hart.x[n as usize]),
                Some(32) => hex_u64_le(m.hart.pc),
                _ => "E01".into(),
            },
            b'P' => {
                let r = pkt[1..].split_once('=').and_then(|(n, v)| Some((parse_hex(n)?, le_hex_to_u64(v)?)));
                match r {
                    Some((n, v)) if n < 32 => {
                        if n != 0 {
                            m.hart.x[n as usize] = v;
                        }
                        "OK".into()
                    }
                    Some((32, v)) => {
                        m.hart.pc = v;
                        "OK".into()
                    }
                    _ => "E01".into(),
                }
            }
            b'm' => {
                let r = pkt[1..].split_once(',').and_then(|(a, l)| Some((parse_hex(a)?, parse_hex(l)?)));
                match r {
                    Some((addr, len)) if len <= 0x10000 => {
                        let mut buf = vec![0u8; len as usize];
                        let n = m.debug_read(addr, &mut buf, lathe_emu::mmu::Access::Load);
                        if n == 0 && len > 0 {
                            "E14".into()
                        } else {
                            buf[..n].iter().map(|b| format!("{b:02x}")).collect()
                        }
                    }
                    _ => "E01".into(),
                }
            }
            b'M' => {
                let r = pkt[1..].split_once(':').and_then(|(head, data)| {
                    let (a, l) = head.split_once(',')?;
                    Some((parse_hex(a)?, parse_hex(l)?, decode_hex_bytes(data)?))
                });
                match r {
                    Some((addr, len, data)) if data.len() as u64 == len => {
                        if m.debug_write(addr, &data) == data.len() {
                            "OK".into()
                        } else {
                            "E14".into()
                        }
                    }
                    _ => "E01".into(),
                }
            }
            b'X' => {
                let r = pkt[1..].split_once(':').and_then(|(head, data)| {
                    let (a, l) = head.split_once(',')?;
                    Some((parse_hex(a)?, parse_hex(l)?, data))
                });
                match r {
                    Some((addr, len, data)) => {
                        let mut bytes = Vec::new();
                        let mut esc = false;
                        for ch in data.chars() {
                            let b = ch as u32 as u8;
                            if esc {
                                bytes.push(b ^ 0x20);
                                esc = false;
                            } else if b == b'}' {
                                esc = true;
                            } else {
                                bytes.push(b);
                            }
                        }
                        if bytes.len() as u64 != len {
                            "E01".into()
                        } else if m.debug_write(addr, &bytes) == bytes.len() {
                            "OK".into()
                        } else {
                            "E14".into()
                        }
                    }
                    None => "E01".into(),
                }
            }
            b'Z' | b'z' => {
                let parts: Vec<&str> = pkt[1..].split(',').collect();
                match (parts.first(), parts.get(1).and_then(|a| parse_hex(a))) {
                    (Some(&"0"), Some(addr)) | (Some(&"1"), Some(addr)) => {
                        if pkt.starts_with('Z') {
                            if !m.breakpoints.contains(&addr) {
                                m.breakpoints.push(addr);
                            }
                        } else {
                            m.breakpoints.retain(|&b| b != addr);
                        }
                        "OK".into()
                    }
                    _ => String::new(), // watchpoints are not supported
                }
            }
            b'c' => {
                if let Some(a) = parse_hex(&pkt[1..]) {
                    m.hart.pc = a;
                }
                let stop = resume(m, &mut c, end, None)?;
                stop_reply(m, stop, &mut last_exit)
            }
            b's' => {
                if let Some(a) = parse_hex(&pkt[1..]) {
                    m.hart.pc = a;
                }
                let stop = resume(m, &mut c, end, Some(1))?;
                stop_reply(m, stop, &mut last_exit)
            }
            b'v' => {
                if pkt.starts_with("vKill") {
                    c.send("OK")?;
                    return Ok(Exit::Interrupted);
                }
                String::new()
            }
            b'D' => {
                c.send("OK")?;
                m.breakpoints.clear();
                let left = end.saturating_sub(m.cycle);
                return Ok(m.run(left));
            }
            b'k' => return Ok(last_exit.unwrap_or(Exit::Interrupted)),
            _ => String::new(),
        };
        c.send(&reply)?;
    }
}

fn query(pkt: &str) -> String {
    if pkt.starts_with("qSupported") {
        return "PacketSize=4000;qXfer:features:read+;swbreak+;hwbreak+;QStartNoAckMode+".into();
    }
    if let Some(rest) = pkt.strip_prefix("qXfer:features:read:target.xml:") {
        let Some((off, len)) = rest.split_once(',') else { return "E01".into() };
        let (Some(off), Some(len)) = (parse_hex(off), parse_hex(len)) else { return "E01".into() };
        let xml = TARGET_XML.as_bytes();
        let off = (off as usize).min(xml.len());
        let end = (off + len as usize).min(xml.len());
        let chunk = String::from_utf8_lossy(&xml[off..end]).into_owned();
        return if end == xml.len() { format!("l{chunk}") } else { format!("m{chunk}") };
    }
    // LLDB asks for these instead of (or before) target.xml.
    if let Some(n) = pkt.strip_prefix("qRegisterInfo") {
        let Some(n) = parse_hex(n) else { return "E45".into() };
        if n > 32 {
            return "E45".into();
        }
        let (name, alt) = if n == 32 { ("pc".to_string(), "pc") } else { (format!("x{n}"), ABI[n as usize]) };
        let generic = match n {
            32 => "generic:pc;",
            1 => "generic:ra;",
            2 => "generic:sp;",
            8 => "generic:fp;",
            10..=17 => [
                "generic:arg1;",
                "generic:arg2;",
                "generic:arg3;",
                "generic:arg4;",
                "generic:arg5;",
                "generic:arg6;",
                "generic:arg7;",
                "generic:arg8;",
            ][n as usize - 10],
            _ => "",
        };
        return format!(
            "name:{name};alt-name:{alt};bitsize:64;offset:{};encoding:uint;format:hex;set:General Purpose Registers;dwarf:{n};{generic}",
            n * 8
        );
    }
    match pkt {
        // "riscv64-unknown-elf" in hex.
        "qHostInfo" => {
            let triple: String = "riscv64-unknown-elf".bytes().map(|b| format!("{b:02x}")).collect();
            format!("triple:{triple};ptrsize:8;endian:little;")
        }
        "qAttached" => "1".into(),
        "qC" => "QC1".into(),
        "qfThreadInfo" => "m1".into(),
        "qsThreadInfo" => "l".into(),
        "qOffsets" => "Text=0;Data=0;Bss=0".into(),
        _ => String::new(),
    }
}

fn stop_reply(m: &Machine, stop: Stop, last: &mut Option<Exit>) -> String {
    match stop {
        Stop::Trap => {
            if m.breakpoints.contains(&m.hart.pc) {
                "T05swbreak:;".into()
            } else {
                "S05".into()
            }
        }
        Stop::Exited(code) => {
            *last = Some(Exit::Poweroff(code));
            format!("W{:02x}", code & 0xff)
        }
        Stop::Halted => "S05".into(),
    }
}

fn resume(m: &mut Machine, c: &mut Conn, end: u64, steps: Option<u64>) -> io::Result<Stop> {
    if let Some(n) = steps {
        return Ok(match m.run(n) {
            Exit::Poweroff(code) => Stop::Exited(code),
            Exit::Halted(why) => {
                eprintln!("lathe: halted: {why}");
                Stop::Halted
            }
            _ => Stop::Trap,
        });
    }
    loop {
        if m.cycle >= end {
            return Ok(Stop::Halted);
        }
        let slice = SLICE.min(end - m.cycle);
        match m.run(slice) {
            Exit::Limit => {
                if c.interrupted()? {
                    return Ok(Stop::Trap);
                }
            }
            Exit::Poweroff(code) => return Ok(Stop::Exited(code)),
            Exit::Halted(why) => {
                eprintln!("lathe: halted: {why}");
                return Ok(Stop::Halted);
            }
            Exit::Reset | Exit::Breakpoint | Exit::Interrupted => return Ok(Stop::Trap),
        }
    }
}
