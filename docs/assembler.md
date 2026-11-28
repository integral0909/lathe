# Assembler reference

`lathe asm` reads GNU-style RISC-V assembly and writes an ELF64
executable for RV64IMAC. This page lists what it accepts. Where it differs
from the GNU assembler, the difference is stated.

```console
$ lathe asm prog.s -o prog.elf            # ELF executable
$ lathe asm prog.s --binary -o prog.bin   # flat binary from the first section
$ lathe asm prog.s -c                     # use compressed encodings
$ lathe asm prog.s --listing              # addresses, bytes and source
$ lathe asm prog.s -D N=100 -I include/   # predefine a symbol, add an include dir
```

## Source format

- One statement per line, or several separated by `;`.
- Comments: `#` or `//` to the end of the line, and `/* ... */`, which may
  span lines.
- Mnemonics and directives are case-insensitive. Symbols are
  case-sensitive.
- A statement may start with any number of labels: `a: b: addi a0, a0, 1`.

### Symbols and labels

Symbol names use letters, digits, `_`, `.` and `$`, and do not start with
a digit. Labels and `.equ` symbols share one namespace; defining a name
twice is an error.

Numeric labels (`1:`, `2:`, ...) can be defined many times. `1b` refers to
the closest earlier `1:` and `1f` to the closest later one.

Symbols whose names start with `.L` are not written to the ELF symbol
table.

### Numbers, characters and strings

- Integers: `42`, `0x2a`, `0b101010`, `052` (a leading zero means octal).
  Underscores are allowed: `0x8000_0000`.
- Characters: `'a'`, `'\n'`, `'\x41'`.
- Strings: `"text"` with the escapes `\n \t \r \a \b \f \v \e \\ \" \'`,
  `\xHH` and up to three octal digits `\NNN`.

### Expressions

Expressions are 64-bit integers. Operators, from lowest to highest
precedence:

| Operators | |
|---|---|
| `\|\|` | logical or |
| `&&` | logical and |
| `\|` | bitwise or |
| `^` | bitwise xor |
| `&` | bitwise and |
| `==` `!=` | comparison (1 or 0) |
| `<` `>` `<=` `>=` | signed comparison |
| `<<` `>>` | shifts (`>>` is arithmetic) |
| `+` `-` | |
| `*` `/` `%` | |
| `-` `+` `~` `!` | unary |

`.` is the address of the current statement.

Relocation operators:

| Operator | Value |
|---|---|
| `%hi(x)` | upper 20 bits of `x`, rounded so that `%hi(x) << 12` plus `%lo(x)` gives `x` |
| `%lo(x)` | low 12 bits of `x`, sign-extended |
| `%pcrel_hi(x)` | `%hi(x - .)` |
| `%pcrel_lo(L)` | low 12 bits of the `%pcrel_hi` at label `L`, relative to `L` |

```asm
1:  auipc   t0, %pcrel_hi(table)
    addi    t0, t0, %pcrel_lo(1b)
    lui     a0, %hi(0x80001234)
    addi    a0, a0, %lo(0x80001234)
```

Because the output is a single executable, every expression is resolved
when assembling. There are no relocations in the output.

### Values needed while parsing

A few places need a value before addresses are known: the size in
`.space`, the argument of `.align`, `.rept` counts, `.if` conditions, CSR
immediates and fill bytes. These accept numbers, `-D` symbols and `.equ`
symbols that were defined earlier with a constant value.

## Registers

`x0` to `x31`, or the ABI names `zero ra sp gp tp t0-t6 s0-s11 a0-a7`, and
`fp` for `s0`.

CSRs can be named (`mstatus`, `satp`, `cycle`, ...) or given as a number
(`0x7c0`). The named ones are the machine, supervisor and counter CSRs that
lathe implements, plus `pmpcfg0`, `pmpcfg2` and `pmpaddr0`-`pmpaddr3`.

## Directives

| Directive | Meaning |
|---|---|
| `.text`, `.data`, `.rodata`, `.bss` | switch section |
| `.section name[, "flags"]` | switch section; flags `a`, `w`, `x` apply to custom sections |
| `.globl sym`, `.global sym` | mark a symbol global in the ELF symbol table |
| `.equ sym, expr`, `.set`, `.equiv` | define a symbol |
| `.align n`, `.p2align n` | align to `2^n` bytes |
| `.balign n` | align to `n` bytes (a power of two) |
| `.byte`, `.half`/`.short`/`.2byte`, `.word`/`.long`/`.4byte`, `.dword`/`.quad`/`.8byte` | data, one or more comma-separated expressions |
| `.ascii "s"` | string bytes |
| `.asciz "s"`, `.string "s"` | string bytes and a NUL |
| `.space n[, fill]`, `.skip`, `.zero` | `n` bytes of `fill` (default 0) |
| `.option rvc` / `norvc` | turn automatic compression on or off |
| `.option push` / `pop` | save and restore the compression setting |
| `.include "file"` | read another file, relative to the current one, then the `-I` directories |
| `.macro name a, b=default` ... `.endm` | define a macro; use parameters as `\a`; `\@` is a unique number per expansion; `\()` joins text |
| `.rept n` ... `.endr` | repeat lines |
| `.if expr`, `.ifdef sym`, `.ifndef sym`, `.else`, `.endif` | conditional assembly |

Accepted and ignored: `.local`, `.type`, `.size`, `.file`, `.ident`,
`.attribute`, `.weak`, `.hidden`, and `.option relax`/`norelax`/`pic`/`nopic`.

Not supported: `.irp`, `.macro` `vararg` parameters, `.insn`, `.org`.

Alignment inside `.text` pads with `nop` (and `c.nop` for a 2-byte gap);
elsewhere it pads with zeros unless a fill byte is given.

Only `.space` (with fill 0) and alignment may appear in `.bss`.

Section names that start with `.text`, `.rodata`/`.srodata`,
`.data`/`.sdata` or `.bss`/`.sbss` go into those four sections. Other
names make their own section, placed after `.data`.

## Instructions

All of RV64I, M, A, C, Zicsr and Zifencei, and the privileged instructions
`mret`, `sret`, `wfi` and `sfence.vma`.

| Form | Example |
|---|---|
| register | `add a0, a1, a2` |
| immediate | `addi a0, a1, -5`, `slli a0, a0, 3` |
| load | `ld a0, 8(sp)`, `lw a0, (a1)` |
| store | `sd ra, 8(sp)` |
| branch | `beq a0, a1, label` |
| upper immediate | `lui a0, 0x12345` (the 20-bit field) |
| jump | `jal ra, func`, `jalr ra, 0(t0)`, `jalr ra, t0, 0` |
| CSR | `csrrw a0, mscratch, a1`, `csrrsi a0, mstatus, 8` |
| atomic | `amoadd.w.aqrl a0, a1, (a2)`, `lr.d a0, (a1)`, `sc.d a2, a1, (a0)` |
| fence | `fence rw, w`, `fence` (same as `fence iorw, iorw`), `fence.i` |
| sfence.vma | `sfence.vma`, `sfence.vma a0`, `sfence.vma a0, a1` |

Branch and jump targets are addresses. A plain number is an absolute
address, not an offset: `j 0x80000010` jumps to that address. Use
`. + 8` for a relative target.

Atomic memory operations take the suffixes `.aq`, `.rl` and `.aqrl`. The
address operand may be written `(a0)` or `0(a0)`.

### Pseudo-instructions

| Pseudo | Expansion |
|---|---|
| `nop` | `addi x0, x0, 0` |
| `li rd, value` | a `lui`/`addiw`/`slli`/`addi` sequence (1 to 8 instructions) for any 64-bit value |
| `la rd, sym`, `lla rd, sym` | `auipc rd, %pcrel_hi(sym)`; `addi rd, rd, %pcrel_lo` |
| `call sym` | `auipc ra, ...`; `jalr ra, ...(ra)` |
| `tail sym` | `auipc t1, ...`; `jalr x0, ...(t1)` |
| `l{b,h,w,d,bu,hu,wu} rd, sym` | `auipc rd, ...`; load from `rd` |
| `s{b,h,w,d} rs, sym, rt` | `auipc rt, ...`; store through `rt` |
| `mv rd, rs` | `addi rd, rs, 0` |
| `not rd, rs` | `xori rd, rs, -1` |
| `neg rd, rs`, `negw rd, rs` | `sub(w) rd, x0, rs` |
| `sext.w rd, rs` | `addiw rd, rs, 0` |
| `zext.b rd, rs` | `andi rd, rs, 255` |
| `seqz`, `snez`, `sltz`, `sgtz` | `sltiu rd, rs, 1`, `sltu rd, x0, rs`, `slt rd, rs, x0`, `slt rd, x0, rs` |
| `beqz`, `bnez`, `blez`, `bgez`, `bltz`, `bgtz` | compare with `x0` |
| `bgt`, `ble`, `bgtu`, `bleu` | swapped `blt`, `bge`, `bltu`, `bgeu` |
| `j target` | `jal x0, target` |
| `jal target` | `jal ra, target` |
| `jr rs`, `jalr rs` | `jalr x0/ra, 0(rs)` |
| `ret` | `jalr x0, 0(ra)` |
| `csrr rd, csr` | `csrrs rd, csr, x0` |
| `csrw`, `csrs`, `csrc csr, rs` | `csrrw/csrrs/csrrc x0, csr, rs` |
| `csrwi`, `csrsi`, `csrci csr, imm` | the immediate forms with `rd = x0` |
| `rdcycle`, `rdtime`, `rdinstret rd` | `csrrs rd, cycle/time/instret, x0` |
| `unimp` | `csrrw x0, cycle, x0` (`0xc0001073`), always illegal |

### Branch relaxation

A conditional branch whose target is more than 4 KiB away becomes an
inverted branch over a `jal`:

```asm
    beq a0, a1, far      # becomes:  bne a0, a1, .+8
                         #           jal x0, far
```

A `jal` (or `j`) beyond 1 MiB is an error, as in GNU as.

### Compressed instructions

With `-c` or `.option rvc`, each instruction that has an equivalent
16-bit form is written in that form. This includes `li`, `mv`, `add`,
`addi`, `addiw`, `lui`, shifts, `andi`, the register-register ALU forms,
`j`, `jr`, `jalr`, `beqz`/`bnez`, `ret`, loads and stores relative to `sp`
or between `x8`-`x15`, and `ebreak`. Branches and jumps are compressed when
the offset fits, which the layout passes decide.

Compressed forms can also be written explicitly. They are always emitted
as 16-bit instructions, and it is an error if the operands do not fit:

`c.nop c.addi c.addiw c.addi16sp c.addi4spn c.li c.lui c.slli c.srli
c.srai c.andi c.mv c.add c.sub c.xor c.or c.and c.subw c.addw c.j c.jr
c.jalr c.beqz c.bnez c.lw c.ld c.sw c.sd c.lwsp c.ldsp c.swsp c.sdsp
c.ebreak`

```asm
    c.li    a0, 1
    c.addi16sp sp, -64
    c.sdsp  ra, 8(sp)
    c.jr    ra
```

## Output

- An ELF64 `ET_EXEC` file for `EM_RISCV`, with `EF_RISCV_RVC` set when any
  compressed instruction was emitted.
- Sections are placed in the order `.text`, `.rodata`, `.data`, custom
  sections, `.bss`, starting at `--base` (default `0x80000000`). Each
  section starts on a 4 KiB boundary, and gets its own `PT_LOAD` segment
  with permissions from its flags.
- The entry point is `_start`, or the `--entry` symbol, or the start of
  `.text`.
- The symbol table holds labels and `.equ` symbols, except `.L` and
  numeric labels.

## How layout works

Instruction sizes depend on addresses (branch relaxation, compression,
`li` of a label's value), and addresses depend on sizes. The assembler
runs layout passes until nothing changes. A statement's size can only grow
from one pass to the next, which guarantees that the passes end. If a
statement ends up with more room than it needs, the extra space is filled
with `nop`s, or a compressible instruction is written in its 32-bit form.
Forward references are assumed to be near in the first pass.

## Error messages

Errors name the file and line:

```
prog.s:12: error: `addi` expects 3 operands, got 2
prog.s:30: error: immediate 5000 out of range [-2048, 2047] in `addi`
prog.s:41: error: undefined symbol `loop_end`
```

Errors inside a macro expansion are reported at the line that used the
macro. The assembler reports up to 20 errors at a time.

## Listings

`--listing` prints one line per statement that produced bytes: the
address, up to eight bytes, the line number and the source text. Labels
are shown above the line they mark.

```
0000000080000000 <_start>:
80000000  17 15 00 00 13 05 05 00        8      la      a0, msg
80000008  b7 02 00 10                    9      li      t0, UART
```
