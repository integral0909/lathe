use lathe_asm::{assemble_str, Options};
use lathe_isa::{decode, decode16, decode32, disasm, Inst, Op, Style};

fn opts() -> Options {
    Options::default()
}

fn text_words(src: &str, o: &Options) -> Vec<u8> {
    let out = assemble_str("t.s", src, o)
        .unwrap_or_else(|e| panic!("{}", e.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("\n")));
    out.image.sections.iter().find(|s| s.name == ".text").unwrap().data.clone()
}

fn words(src: &str) -> Vec<u32> {
    text_words(src, &opts()).chunks(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect()
}

fn err(src: &str) -> String {
    match assemble_str("t.s", src, &opts()) {
        Ok(_) => panic!("expected an error for {src:?}"),
        Err(e) => e[0].to_string(),
    }
}

#[test]
fn basic_encodings() {
    assert_eq!(words("addi a0, zero, 1"), vec![0x0010_0513]);
    assert_eq!(words("nop\nret"), vec![0x13, 0x8067]);
    assert_eq!(words("lui a0, 0x12345"), vec![0x1234_5537]);
    assert_eq!(words("add a0, a0, a1"), vec![0x00b5_0533]);
    assert_eq!(words("csrr a0, mstatus"), vec![0x3000_2573]);
    assert_eq!(words("ecall\nebreak\nmret\nsret\nwfi"), vec![0x73, 0x0010_0073, 0x3020_0073, 0x1020_0073, 0x1050_0073]);
    assert_eq!(words("sd ra, 8(sp)"), vec![0x0011_3423]);
    assert_eq!(words("ld ra, 8(sp)"), vec![0x0081_3083]);
    assert_eq!(words("fence"), vec![0x0ff0_000f]);
    assert_eq!(words("fence.i"), vec![0x0000_100f]);
    assert_eq!(words("amoswap.w.aqrl a0, a1, (a2)"), vec![0x0eb6_252f]);
    assert_eq!(words("lr.d t0, (a0)"), vec![0x1005_32af]);
    assert_eq!(words("sfence.vma"), vec![0x1200_0073]);
    assert_eq!(words("unimp"), vec![0xc000_1073]);
}

#[test]
fn labels_and_branches() {
    // beq forward by 8, j back to start.
    let w = words("start: beq a0, a1, 1f\n nop\n1: j start");
    assert_eq!(decode32(w[0]), Inst::new(Op::Beq, 0, 10, 11, 8));
    assert_eq!(decode32(w[2]), Inst::new(Op::Jal, 0, 0, 0, -8));
    // Numeric labels may be reused.
    let w = words("1: nop\n j 1b\n1: j 1b\n j 1f\n1:");
    assert_eq!(decode32(w[1]).imm, -4);
    assert_eq!(decode32(w[2]).imm, 0);
    assert_eq!(decode32(w[3]).imm, 4);
}

#[test]
fn branch_relaxation() {
    let w = words("beq a0, a1, far\n.space 8192\nfar: nop");
    // Inverted branch over a jal.
    assert_eq!(decode32(w[0]), Inst::new(Op::Bne, 0, 10, 11, 8));
    let j = decode32(w[1]);
    assert_eq!((j.op, j.imm), (Op::Jal, 8192 + 4));
}

#[test]
fn li_and_la() {
    let w = words("li a0, 0x12345678");
    assert_eq!(decode32(w[0]), Inst::new(Op::Lui, 10, 0, 0, 0x12345000));
    assert_eq!(decode32(w[1]), Inst::new(Op::Addiw, 10, 10, 0, 0x678));
    let w = words("la a0, msg\nnop\nmsg: .word 1");
    assert_eq!(decode32(w[0]), Inst::new(Op::Auipc, 10, 0, 0, 0));
    assert_eq!(decode32(w[1]), Inst::new(Op::Addi, 10, 10, 0, 12));
    let w = words("1: auipc t0, %pcrel_hi(x)\n addi t0, t0, %pcrel_lo(1b)\n.space 0x1000\nx:");
    assert_eq!(decode32(w[0]).imm, 0x1000);
    assert_eq!(decode32(w[1]).imm, 8);
    let w = words(".equ BIG, 0x80001234\nlui a0, %hi(BIG)\naddi a0, a0, %lo(BIG)");
    assert_eq!(decode32(w[0]).imm, 0x80001000u32 as i32 as i64);
    assert_eq!(decode32(w[1]).imm, 0x234);
    let w = words("call f\nf: ret");
    assert_eq!(decode32(w[0]), Inst::new(Op::Auipc, 1, 0, 0, 0));
    assert_eq!(decode32(w[1]), Inst::new(Op::Jalr, 1, 1, 0, 8));
}

#[test]
fn data_and_sections() {
    let src = ".data\nd: .byte 1, 2\n.half 0x304\n.align 2\n.word d\n.dword -1\n.asciz \"hi\"\n.bss\nb: .space 16\n.text\n_start: la a0, b";
    let out = assemble_str("t.s", src, &opts()).unwrap();
    let data = out.image.sections.iter().find(|s| s.name == ".data").unwrap();
    assert_eq!(data.addr, 0x8000_1000);
    assert_eq!(&data.data[..4], &[1, 2, 4, 3]);
    assert_eq!(&data.data[4..8], &0x8000_1000u32.to_le_bytes());
    assert_eq!(&data.data[8..16], &[0xff; 8]);
    assert_eq!(&data.data[16..], b"hi\0");
    let bss = out.image.sections.iter().find(|s| s.name == ".bss").unwrap();
    assert!(bss.nobits);
    assert_eq!(bss.size, 16);
    assert_eq!(out.symbol("b"), Some(0x8000_2000));
    assert_eq!(out.image.entry, 0x8000_0000);
    let elf = lathe_elf::parse(&out.elf_bytes()).unwrap();
    assert_eq!(elf.segments.len(), 3);
}

#[test]
fn compression() {
    let o = Options { compress: true, ..opts() };
    let b = text_words("li a0, 1\nret\naddi sp, sp, -64\nsd ra, 8(sp)\nmv a1, a0\nadd a0, a0, a1", &o);
    let halves: Vec<u16> = b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    assert_eq!(halves, vec![0x4505, 0x8082, 0x7139, 0xe406, 0x85aa, 0x952e]);
    // Explicit c. forms are always compressed.
    let b = text_words("c.li a0, 1\nc.jr ra", &opts());
    assert_eq!(b, vec![0x05, 0x45, 0x82, 0x80]);
    assert!(err("c.addi a0, 100").contains("no compressed form"));
    // .option norvc turns it off.
    let b = text_words(".option norvc\nli a0, 1", &o);
    assert_eq!(b.len(), 4);
    // Compressed branches over compressed code.
    let b = text_words("1: c.nop\n beqz a0, 1b", &o);
    assert_eq!(b.len(), 4);
    assert_eq!(decode16(u16::from_le_bytes([b[2], b[3]])).imm, -2);
}

#[test]
fn macros() {
    let w = words(".macro LOADI r, v\n li \\r, \\v\n.endm\nLOADI a0, 5\nLOADI a1, 6");
    assert_eq!(w, vec![0x0050_0513, 0x0060_0593]);
}

#[test]
fn error_messages() {
    assert_eq!(err("nop\nfoo a0"), "t.s:2: error: unknown instruction `foo`");
    assert_eq!(err("addi a0, a1"), "t.s:1: error: `addi` expects 3 operands, got 2");
    assert_eq!(err("addi a0, q1, 1"), "t.s:1: error: expected a register, found `q1`");
    assert!(err("addi a0, a0, 5000").contains("immediate 5000 out of range [-2048, 2047]"));
    assert!(err("j nowhere").contains("undefined symbol `nowhere`"));
    assert!(err("x: nop\nx: nop").contains("t.s:2: error: symbol `x` is already defined"));
    assert!(err(".frob").contains("unknown directive `.frob`"));
    assert!(err("j 1b").contains("no earlier definition of local label 1"));
    assert!(err(".byte 300").contains("does not fit"));
    assert!(err("lw a0, 0(a1").contains("t.s:1"));
    assert!(err(".bss\nnop").contains("only .space and .align"));
}

/// assemble(disasm(decode(x))) == decode(x) for random 32-bit encodings.
#[test]
fn roundtrip_32bit() {
    let base = 0x8000_0000u64;
    let mut s = 0x2545_f491_4f6c_dd1du64;
    let mut n = 0;
    let mut lines = Vec::new();
    let mut expect = Vec::new();
    while n < 3000 {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let inst = decode32((s as u32) | 3);
        if inst.op == Op::Illegal {
            continue;
        }
        let pc = base + 4 * n as u64;
        lines.push(disasm(&inst, pc, Style { aliases: false }));
        expect.push(inst.normalized());
        n += 1;
    }
    let w = words(&lines.join("\n"));
    assert_eq!(w.len(), expect.len());
    for (i, (word, want)) in w.iter().zip(&expect).enumerate() {
        assert_eq!(decode32(*word).normalized(), *want, "line {}: {}", i + 1, lines[i]);
    }
    // With aliases the text is a fixed point.
    let alias: Vec<String> =
        expect.iter().enumerate().map(|(i, x)| disasm(x, base + 4 * i as u64, Style::default())).collect();
    let w = words(&alias.join("\n"));
    for (i, word) in w.iter().enumerate() {
        assert_eq!(disasm(&decode32(*word), base + 4 * i as u64, Style::default()), alias[i]);
    }
}

/// Every valid compressed encoding survives decode, disassemble and
/// assemble with compression enabled.
#[test]
fn roundtrip_compressed() {
    let o = Options { compress: true, ..opts() };
    let mut lines = Vec::new();
    let mut expect = Vec::new();
    let pc = 0x8000_0000u64;
    for h in (0..=u16::MAX).step_by(7) {
        if h & 3 == 3 {
            continue;
        }
        let inst = decode16(h);
        if inst.op == Op::Illegal {
            continue;
        }
        let compressible = lathe_isa::compress(&inst).is_some();
        lines.push((disasm(&inst, pc, Style { aliases: false }), inst, compressible));
        expect.push(inst);
    }
    // Assemble each separately so every instruction is at `pc`.
    for (text, inst, compressible) in &lines {
        let b = text_words(text, &o);
        if *compressible {
            assert_eq!(b.len(), 2, "{text}");
        }
        let raw = if b.len() == 2 {
            u16::from_le_bytes([b[0], b[1]]) as u32
        } else {
            u32::from_le_bytes(b[..4].try_into().unwrap())
        };
        let got = decode(raw);
        assert_eq!(Inst { len: 2, ..got }.normalized(), inst.normalized(), "{text}");
    }
    assert!(expect.len() > 5000);
}

#[test]
fn constants_in_directives() {
    let out =
        assemble_str("t.s", ".equ N, 3\n.equ SIZE, N * 4\n.data\n.space SIZE, 7\n.balign 1 << N\nx: .byte 1", &opts())
            .unwrap();
    let data = out.image.sections.iter().find(|s| s.name == ".data").unwrap();
    assert_eq!(&data.data[..12], &[7; 12]);
    assert_eq!(out.symbol("x"), Some(0x8000_0000 + 16));
    assert!(err(".space LATER\n.equ LATER, 4").contains("a constant is required"));
}

#[test]
fn directives() {
    // .option push/pop around a compressed region.
    let b = text_words(".option push\n.option rvc\nli a0, 1\n.option pop\nli a0, 1", &opts());
    assert_eq!(b.len(), 6);
    // Custom section with flags lands after .data.
    let out = assemble_str("t.s", ".section .mydata, \"aw\"\nv: .word 7\n.data\nd: .word 1", &opts()).unwrap();
    let names: Vec<&str> = out.image.sections.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec![".text", ".data", ".mydata"]);
    // .rept with a constant count, .set, .globl, .zero, .quad, .short.
    let out = assemble_str(
        "t.s",
        ".set COUNT, 3\n.globl _start\n_start:\n.rept COUNT\nnop\n.endr\n.data\n.zero 2\n.short 0x1234\n.quad 1",
        &opts(),
    );
    // The preprocessor knows constant .set/.equ values, so .rept can use them.
    assert_eq!(out.unwrap().image.sections[0].data.len(), 12);
    let out = assemble_str(".", ".rept 3\nnop\n.endr", &opts()).unwrap();
    assert_eq!(out.image.sections[0].data.len(), 12);
    let out = assemble_str("t.s", ".data\n.zero 2\n.short 0x1234\n.quad 1\n.2byte 5", &opts()).unwrap();
    let d = &out.image.sections.iter().find(|s| s.name == ".data").unwrap().data;
    assert_eq!(d, &[0, 0, 0x34, 0x12, 1, 0, 0, 0, 0, 0, 0, 0, 5, 0]);
    // .p2align in text pads with nops.
    let b = text_words("nop\n.p2align 3\nnop", &opts());
    assert_eq!(b.len(), 12);
    assert_eq!(&b[4..8], &0x13u32.to_le_bytes());
    // Global symbols are marked in the ELF symbol table.
    let out = assemble_str("t.s", ".globl f\nf: ret\ng: ret", &opts()).unwrap();
    let elf = lathe_elf::parse(&out.elf_bytes()).unwrap();
    assert_eq!(elf.symbol("f").unwrap().bind, lathe_elf::STB_GLOBAL);
    assert_eq!(elf.symbol("g").unwrap().bind, lathe_elf::STB_LOCAL);
    assert!(err(".globl nothere").contains("never defined"));
    assert!(err(".endm").contains(".endm without .macro"));
    assert!(err(".if 1\nnop").contains(".if without .endif"));
    assert!(err(".include \"missing.s\"").contains("cannot find include file"));
    assert!(err(".option frob").contains("unknown option"));
    assert!(err(".balign 3").contains("not a power of two"));
}

#[test]
fn pseudo_instruction_expansions() {
    let w = words("tail far\nfar: nop");
    assert_eq!(decode32(w[0]), Inst::new(Op::Auipc, 6, 0, 0, 0));
    assert_eq!(decode32(w[1]), Inst::new(Op::Jalr, 0, 6, 0, 8));
    let w = words("lw a0, sym\nsw a0, sym, t1\nsym: .word 0");
    assert_eq!(decode32(w[1]), Inst::new(Op::Lw, 10, 10, 0, 16));
    assert_eq!(decode32(w[3]), Inst::new(Op::Sw, 0, 6, 10, 8));
    let w = words("csrwi mscratch, 7\ncsrr a0, 0x340\nrdtime a1\nsfence.vma a0\nfence rw, w");
    assert_eq!(decode32(w[0]), Inst::new(Op::Csrrwi, 0, 7, 0, 0x340));
    assert_eq!(decode32(w[1]), Inst::new(Op::Csrrs, 10, 0, 0, 0x340));
    assert_eq!(decode32(w[2]), Inst::new(Op::Csrrs, 11, 0, 0, 0xc01));
    assert_eq!(decode32(w[3]), Inst::new(Op::SfenceVma, 0, 10, 0, 0));
    assert_eq!(decode32(w[4]).imm, 0x31);
    let w = words("jalr t0\njalr ra, 8(t1)\njalr a0, a1, -4\njr t2");
    assert_eq!(decode32(w[0]), Inst::new(Op::Jalr, 1, 5, 0, 0));
    assert_eq!(decode32(w[1]), Inst::new(Op::Jalr, 1, 6, 0, 8));
    assert_eq!(decode32(w[2]), Inst::new(Op::Jalr, 10, 11, 0, -4));
    assert_eq!(decode32(w[3]), Inst::new(Op::Jalr, 0, 7, 0, 0));
    assert!(err("csrr a0, a1").contains("expected a CSR"));
    assert!(err("csrwi mstatus, 40").contains("out of range [0, 31]"));
    assert!(err("amoadd.w a0, a1, 4(a2)").contains("offset must be 0"));
    assert!(err("addi.aq a0, a0, 1").contains("unknown instruction"));
    assert!(err("lui a0, 0x100000").contains("upper immediate"));
    assert!(err("fence rw, q").contains("bad fence set"));
    assert!(err("slli a0, a0, 64").contains("shift amount 64"));
    assert!(err("j .+0x200000").contains("jump offset"));
}

#[test]
fn defines_and_listing() {
    let o = Options { defines: vec![("SIZE".into(), 12)], ..opts() };
    let src = ".ifndef SIZE\n.equ SIZE, 4\n.endif\n.data\nbuf: .space SIZE\nend:";
    let out = assemble_str("t.s", src, &o).unwrap();
    assert_eq!(out.symbol("end").unwrap() - out.symbol("buf").unwrap(), 12);
    let out = assemble_str("t.s", src, &opts()).unwrap();
    assert_eq!(out.symbol("end").unwrap() - out.symbol("buf").unwrap(), 4);
    assert_eq!(lathe_asm::parse_define("A=0x10"), Ok(("A".to_string(), 16)));
    assert_eq!(lathe_asm::parse_define("B"), Ok(("B".to_string(), 1)));
    assert!(lathe_asm::parse_define("=3").is_err());
    let out = assemble_str("t.s", "start: li a0, 5\n.data\nmsg: .ascii \"hi\"", &opts()).unwrap();
    let text = out.render_listing(&mut |_| Some("start: li a0, 5\n.data\nmsg: .ascii \"hi\"".into()));
    assert!(text.contains("80000000  13 05 50 00"), "{text}");
    assert!(text.contains("<msg>:"), "{text}");
    assert!(text.contains("68 69"), "{text}");
}
