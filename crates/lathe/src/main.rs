//! `lathe`: run, assemble and disassemble RV64 programs.

use lathe_asm::Options;
use lathe_emu::{Config, Disk, Exit, Machine};
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "\
lathe - RISC-V RV64 system emulator and assembler

USAGE:
    lathe run <program> [options]      run an ELF, raw binary or assembly file
    lathe asm <file.s> [options]       assemble to an ELF executable
    lathe disasm <file> [options]      disassemble an ELF or raw binary
    lathe dtb [options]                write the machine's device tree

RUN OPTIONS:
    -m, --mem <size>         RAM size, e.g. 64M or 1G (default 128M)
    --disk <file>            attach a virtio block device backed by <file>
    --disk-ro                attach the disk read-only
    -n, --limit <count>      stop after this many instructions
    --trace                  print every instruction and trap to stderr
    --raw                    treat the program as a raw binary
    --load-addr <addr>       load address for raw binaries (default 0x80000000)
    --bootargs <text>        /chosen/bootargs in the device tree
    --gdb <port>             wait for a GDB connection on 127.0.0.1:<port>
    --stats                  print instruction count and speed on exit
    -c, --compress           when running a .s file, assemble with compression
    -D <name>[=<value>]      when running a .s file, define a symbol
    --stdin                  feed standard input to the UART even when it is
                             not a terminal (a terminal is used automatically);
                             end of input arrives as Ctrl-D (0x04)

ASM OPTIONS:
    -o <file>                output file (default: input with .elf)
    -c, --compress           use compressed instructions where possible
    --base <addr>            address of the first section (default 0x80000000)
    -I <dir>                 add an include directory
    --entry <symbol>         entry symbol (default _start)
    --binary                 write a flat binary instead of ELF
    -D <name>[=<value>]      define a symbol before reading the source
    --symbols                print the symbol table
    --listing                print addresses, bytes and source lines

DISASM OPTIONS:
    --no-aliases             print base instructions instead of pseudo-instructions
    --raw                    treat the input as a raw binary
    --base <addr>            address of a raw binary (default 0x80000000)

DTB OPTIONS:
    -o <file>                output file (default: print as text)
    -m, --mem <size>         RAM size to describe
    --disk                   include the virtio block device
";

fn parse_num(s: &str) -> Result<u64, String> {
    let t = s.replace('_', "");
    let r = if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        u64::from_str_radix(h, 16)
    } else {
        t.parse()
    };
    r.map_err(|_| format!("bad number `{s}`"))
}

fn parse_size(s: &str) -> Result<u64, String> {
    let (num, mul) = match s.chars().last() {
        Some('K') | Some('k') => (&s[..s.len() - 1], 1 << 10),
        Some('M') | Some('m') => (&s[..s.len() - 1], 1 << 20),
        Some('G') | Some('g') => (&s[..s.len() - 1], 1 << 30),
        _ => (s, 1),
    };
    let v = parse_num(num)?.checked_mul(mul).ok_or_else(|| format!("size `{s}` is too large"))?;
    if !(1 << 20..=16 << 30).contains(&v) {
        return Err(format!("memory size `{s}` must be between 1M and 16G"));
    }
    Ok(v)
}

struct Args {
    items: Vec<String>,
    pos: usize,
}

impl Args {
    fn next(&mut self) -> Option<String> {
        let a = self.items.get(self.pos).cloned();
        self.pos += 1;
        a
    }

    fn value(&mut self, flag: &str) -> Result<String, String> {
        self.next().ok_or_else(|| format!("`{flag}` needs a value"))
    }
}

fn main() -> ExitCode {
    let mut args = Args { items: std::env::args().skip(1).collect(), pos: 0 };
    let cmd = match args.next() {
        Some(c) => c,
        None => {
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let r = match cmd.as_str() {
        "run" => cmd_run(&mut args),
        "asm" => cmd_asm(&mut args),
        "disasm" => cmd_disasm(&mut args),
        "dtb" => cmd_dtb(&mut args),
        "help" | "-h" | "--help" => {
            print!("{USAGE}");
            Ok(0)
        }
        "version" | "-V" | "--version" => {
            println!("lathe {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        other => Err(format!("unknown command `{other}` (try `lathe help`)")),
    };
    match r {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("lathe: {e}");
            ExitCode::from(2)
        }
    }
}

fn report_asm_errors(errs: &[lathe_asm::AsmError]) -> String {
    for e in errs.iter().take(20) {
        eprintln!("{e}");
    }
    if errs.len() > 20 {
        eprintln!("... and {} more errors", errs.len() - 20);
    }
    format!("assembly failed with {} error{}", errs.len(), if errs.len() == 1 { "" } else { "s" })
}

fn cmd_asm(args: &mut Args) -> Result<u8, String> {
    let mut input = None;
    let mut output = None;
    let mut opts = Options::default();
    let mut binary = false;
    let mut symbols = false;
    let mut listing = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" => output = Some(PathBuf::from(args.value("-o")?)),
            "-c" | "--compress" => opts.compress = true,
            "--base" => opts.base = parse_num(&args.value("--base")?)?,
            "-I" => opts.include_dirs.push(PathBuf::from(args.value("-I")?)),
            "--entry" => opts.entry = Some(args.value("--entry")?),
            "--binary" => binary = true,
            "--symbols" => symbols = true,
            "--listing" => listing = true,
            "-D" => opts.defines.push(lathe_asm::parse_define(&args.value("-D")?)?),
            f if f.starts_with('-') => return Err(format!("unknown option `{f}`")),
            f => input = Some(PathBuf::from(f)),
        }
    }
    let input = input.ok_or("asm needs an input file")?;
    let out = lathe_asm::assemble_file(&input, &opts).map_err(|e| report_asm_errors(&e))?;
    let output = output.unwrap_or_else(|| input.with_extension(if binary { "bin" } else { "elf" }));
    let bytes = if binary { out.flat_binary() } else { out.elf_bytes() };
    std::fs::write(&output, bytes).map_err(|e| format!("cannot write {}: {e}", output.display()))?;
    if listing {
        print!("{}", out.render_listing(&mut |f| std::fs::read_to_string(f).ok()));
    }
    if symbols {
        let mut syms = out.symbols.clone();
        syms.sort_by_key(|s| s.1);
        for (name, v) in syms {
            println!("{v:016x} {name}");
        }
    }
    Ok(0)
}

fn load_program(path: &Path, raw: bool, opts: &Options) -> Result<Vec<u8>, String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !raw && (ext == "s" || ext == "S" || ext == "asm") {
        let opts = opts.clone();
        let out = lathe_asm::assemble_file(path, &opts).map_err(|e| report_asm_errors(&e))?;
        return Ok(out.elf_bytes());
    }
    std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))
}

fn cmd_run(args: &mut Args) -> Result<u8, String> {
    let mut program = None;
    let mut cfg = Config::default();
    let mut limit = u64::MAX;
    let mut trace = false;
    let mut raw = false;
    let mut load_addr = 0x8000_0000u64;
    let mut stats = false;
    let mut asm_opts = Options::default();
    let mut gdb_port: Option<u16> = None;
    let mut force_stdin = false;
    let mut disk_path = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "-m" | "--mem" => cfg.ram_size = parse_size(&args.value("--mem")?)?,
            "--disk" => disk_path = Some(PathBuf::from(args.value("--disk")?)),
            "--disk-ro" => cfg.disk_read_only = true,
            "-n" | "--limit" => limit = parse_num(&args.value("--limit")?)?,
            "--trace" => trace = true,
            "--raw" => raw = true,
            "--load-addr" => load_addr = parse_num(&args.value("--load-addr")?)?,
            "--bootargs" => cfg.bootargs = args.value("--bootargs")?,
            "--gdb" => gdb_port = Some(args.value("--gdb")?.parse().map_err(|_| "bad port number")?),
            "--stats" => stats = true,
            "-c" | "--compress" => asm_opts.compress = true,
            "-D" => asm_opts.defines.push(lathe_asm::parse_define(&args.value("-D")?)?),
            "--stdin" => force_stdin = true,
            f if f.starts_with('-') => return Err(format!("unknown option `{f}`")),
            f => program = Some(PathBuf::from(f)),
        }
    }
    let program = program.ok_or("run needs a program")?;
    if let Some(p) = &disk_path {
        let f = std::fs::OpenOptions::new()
            .read(true)
            .write(!cfg.disk_read_only)
            .open(p)
            .map_err(|e| format!("cannot open disk {}: {e}", p.display()))?;
        cfg.disk = Some(Disk::File(f));
    }
    let bytes = load_program(&program, raw, &asm_opts)?;
    let mut m = Machine::new(cfg);
    if raw || !lathe_elf::is_elf(&bytes) {
        m.load_raw(&bytes, load_addr)?;
    } else {
        m.load_elf(&bytes)?;
    }
    if trace {
        m.trace = Some(Box::new(std::io::BufWriter::new(std::io::stderr())));
    }
    if force_stdin || std::io::stdin().is_terminal() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut stdin = std::io::stdin();
            let mut b = [0u8; 1];
            while let Ok(1) = stdin.read(&mut b) {
                if tx.send(b[0]).is_err() {
                    return;
                }
            }
            // End of input reaches the guest as Ctrl-D.
            let _ = tx.send(0x04);
        });
        m.input = Some(rx);
    }
    let start = Instant::now();
    let exit = match gdb_port {
        Some(port) => lathe_gdb::serve(&mut m, port, limit).map_err(|e| format!("gdb stub: {e}"))?,
        None => m.run(limit),
    };
    let elapsed = start.elapsed();
    if let Some(t) = &mut m.trace {
        let _ = t.flush();
    }
    if stats {
        let secs = elapsed.as_secs_f64();
        eprintln!(
            "lathe: {} instructions in {:.3}s ({:.1} MIPS), {} exceptions, {} interrupts, {} TLB misses",
            m.cycle,
            secs,
            m.cycle as f64 / secs.max(1e-9) / 1e6,
            m.stats.exceptions,
            m.stats.interrupts,
            m.tlb.misses
        );
    }
    Ok(match exit {
        Exit::Poweroff(code) => code.min(255) as u8,
        Exit::Reset => {
            eprintln!("lathe: guest requested a reset; stopping");
            0
        }
        Exit::Limit => {
            eprintln!("lathe: instruction limit reached at pc {:#x}", m.hart.pc);
            124
        }
        Exit::Halted(why) => {
            eprintln!("lathe: halted: {why}");
            125
        }
        Exit::Breakpoint | Exit::Interrupted => {
            eprintln!("lathe: stopped at pc {:#x}", m.hart.pc);
            0
        }
    })
}

fn cmd_disasm(args: &mut Args) -> Result<u8, String> {
    let mut input = None;
    let mut style = lathe_isa::Style::default();
    let mut raw = false;
    let mut base = 0x8000_0000u64;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--no-aliases" => style.aliases = false,
            "--raw" => raw = true,
            "--base" => base = parse_num(&args.value("--base")?)?,
            f if f.starts_with('-') => return Err(format!("unknown option `{f}`")),
            f => input = Some(PathBuf::from(f)),
        }
    }
    let input = input.ok_or("disasm needs an input file")?;
    let bytes = std::fs::read(&input).map_err(|e| format!("cannot read {}: {e}", input.display()))?;
    let mut regions: Vec<(String, u64, Vec<u8>)> = Vec::new();
    let mut labels: Vec<(u64, String)> = Vec::new();
    if !raw && lathe_elf::is_elf(&bytes) {
        let elf = lathe_elf::parse(&bytes).map_err(|e| e.to_string())?;
        for s in &elf.sections {
            if s.flags & lathe_elf::SHF_EXECINSTR != 0 && s.kind == lathe_elf::SHT_PROGBITS {
                let data = elf.section_data(&bytes, &s.name).unwrap_or(&[]).to_vec();
                regions.push((s.name.clone(), s.addr, data));
            }
        }
        for sym in &elf.symbols {
            if !sym.name.is_empty() {
                labels.push((sym.value, sym.name.clone()));
            }
        }
    } else {
        regions.push(("raw".into(), base, bytes));
    }
    labels.sort();
    for (name, addr, data) in regions {
        println!("Disassembly of {name}:");
        let mut off = 0usize;
        while off + 2 <= data.len() {
            let pc = addr + off as u64;
            for (_, l) in labels.iter().filter(|(v, _)| *v == pc) {
                println!("\n{pc:016x} <{l}>:");
            }
            let lo = u16::from_le_bytes([data[off], data[off + 1]]);
            let (inst, text_raw) = if lo & 3 == 3 {
                if off + 4 > data.len() {
                    break;
                }
                let w = u32::from_le_bytes(data[off..off + 4].try_into().unwrap());
                (lathe_isa::decode32(w), format!("{w:08x}"))
            } else {
                (lathe_isa::decode16(lo), format!("    {lo:04x}"))
            };
            let mut text = lathe_isa::disasm(&inst, pc, style);
            if inst.op.is_control() && matches!(inst.op.fmt(), lathe_isa::Fmt::Branch | lathe_isa::Fmt::J) {
                let target = pc.wrapping_add(inst.imm as u64);
                if let Some((_, l)) = labels.iter().find(|(v, _)| *v == target) {
                    text.push_str(&format!(" <{l}>"));
                }
            }
            println!("{:>10x}:  {}  {}", pc & 0xffff_ffff, text_raw, text);
            off += inst.len as usize;
        }
    }
    Ok(0)
}

fn cmd_dtb(args: &mut Args) -> Result<u8, String> {
    let mut output = None;
    let mut info = lathe_emu::fdt::MachineInfo {
        ram_base: 0x8000_0000,
        ram_size: 128 << 20,
        timebase: lathe_emu::TIMEBASE,
        bootargs: String::new(),
        has_disk: false,
    };
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" => output = Some(PathBuf::from(args.value("-o")?)),
            "-m" | "--mem" => info.ram_size = parse_size(&args.value("--mem")?)?,
            "--disk" => info.has_disk = true,
            "--bootargs" => info.bootargs = args.value("--bootargs")?,
            f => return Err(format!("unknown option `{f}`")),
        }
    }
    let blob = lathe_emu::fdt::machine_dtb(&info);
    match output {
        Some(p) => std::fs::write(&p, blob).map_err(|e| format!("cannot write {}: {e}", p.display()))?,
        None => {
            let root = lathe_emu::fdt::parse(&blob)?;
            let mut s = String::new();
            root.to_text(0, &mut s);
            print!("{s}");
        }
    }
    Ok(0)
}
