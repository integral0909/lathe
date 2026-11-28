# lathe

lathe is a RISC-V system emulator for RV64IMAC, with its own assembler,
written in Rust with no dependencies outside the standard library.

It emulates one hart with machine, supervisor and user modes, Sv39 paging,
and a small set of devices modelled on QEMU's `virt` board: CLINT, PLIC, a
16550 UART, a virtio block device and a test device for powering off. It
generates a device tree and passes it in `a1` the way boot code expects.

The assembler reads GNU-style assembly and writes ELF executables. All the
guest code in this repository, including a small teaching kernel and 86
instruction test programs, is written for it and built with it.

## Example

```asm
# examples/hello.s
    .equ UART, 0x10000000
    .equ TEST, 0x100000

    .text
    .globl _start
_start:
    la      a0, msg
    li      t0, UART
1:  lbu     t1, 0(a0)
    beqz    t1, 2f
    sb      t1, 0(t0)
    addi    a0, a0, 1
    j       1b
2:  li      t0, TEST
    li      t1, 0x5555          # poweroff, exit code 0
    sw      t1, 0(t0)
3:  j       3b

    .data
msg:
    .asciz  "Hello from lathe!\n"
```

```console
$ cargo build --release
$ ./target/release/lathe asm examples/hello.s -o hello.elf
$ ./target/release/lathe run hello.elf
Hello from lathe!
$ ./target/release/lathe disasm hello.elf | head -5
Disassembly of .text:

0000000080000000 <_start>:
  80000000:  00001517  auipc   a0,0x1
  80000004:  00050513  mv      a0,a0
```

`lathe run` also accepts an assembly file directly and assembles it first:
`lathe run examples/hello.s`.

The teaching kernel boots, enables paging and runs five user programs:

```console
$ ./target/release/lathe run kernel/kernel.s --disk kernel/disk.img --disk-ro
lathe teaching kernel
[kernel] device tree found
[kernel] virtio disk: 2 sectors
[kernel] Sv39 paging enabled
[kernel] starting 5 processes
hello: I am pid 1
hello: sleeping, round 1
disk: sector 0: Hello from the virtio block device.
...
[kernel] pid 5 (fault) killed: load page fault at 0x80000000, pc 0x40000018
...
spin-a: finished round 1
spin-a: finished round 2
spin-b: finished round 2
...
[kernel] all processes finished after 16 ticks; powering off
```

The full transcript is in [tests/kernel/expected.txt](tests/kernel/expected.txt).

## Usage

```
lathe run <program> [options]      run an ELF, raw binary or assembly file
lathe asm <file.s> [options]       assemble to an ELF executable
lathe disasm <file> [options]      disassemble an ELF or raw binary
lathe dtb [options]                write the machine's device tree
```

Common `run` options:

| Option | Meaning |
|---|---|
| `-m`, `--mem <size>` | RAM size, e.g. `64M` (default 128M) |
| `--disk <file>` | attach a virtio block device backed by the file |
| `--disk-ro` | attach it read-only |
| `-n`, `--limit <count>` | stop after this many instructions (exit code 124) |
| `--trace` | print every instruction and trap to stderr |
| `--raw`, `--load-addr <addr>` | load a flat binary |
| `--gdb <port>` | wait for a debugger on `127.0.0.1:<port>` |
| `--stats` | print instruction count and speed on exit |
| `--stdin` | feed piped standard input to the UART |
| `-c`, `-D NAME=VALUE` | options for the assembler when running a `.s` file |

The exit code of `lathe run` is the code the guest wrote to the test
device (`0x5555` for 0, `(code << 16) | 0x3333` for others). Standard
input goes to the UART when it is a terminal, or with `--stdin`.

`lathe asm` options: `-o <file>`, `-c` (compress), `--base <addr>`,
`-I <dir>`, `-D NAME=VALUE`, `--entry <symbol>`, `--binary` (flat binary),
`--listing` and `--symbols`. See [docs/assembler.md](docs/assembler.md).

### Debugging

`lathe run program.elf --gdb 1234` waits for a connection, then GDB can
attach with `target remote :1234`. The stub supports registers, memory,
software and hardware breakpoints, continue, single step, Ctrl-C and
detach. It has been checked with a protocol-level test and with LLDB
(`gdb-remote 127.0.0.1:1234`); GDB itself was not available on the
machine this was written on. `LATHE_GDB_LOG=1` prints the packet exchange.

## Architecture

```
            +-----------------------------------------------+
  .s files  |  lathe-asm: preprocessor -> parser -> layout  |  ELF
  --------> |  (macros, .include)  (pseudo-ops) (relaxation)| ------+
            +-----------------------------------------------+       |
                          |  lathe-isa: decode / encode /           |
                          |  compress / disassemble                 |
                          v                                         v
            +-----------------------------------------------+   lathe-elf
            |  lathe-emu                                    |   (read/write)
            |                                               |       |
            |   Machine::run --> step --> fetch (decoded   <-------+
            |      |                       page cache)      |
            |      |                exec (RV64IMAC, CSRs,   |
            |      |                      traps, mret/sret) |
            |      v                         |              |
            |   events: timer, interrupts,   v              |
            |   UART input, poweroff      MMU (Sv39 + TLB)  |
            |                                |              |
            |   Bus: RAM | CLINT | PLIC | UART | virtio-blk |
            |        test device | device tree in RAM       |
            +-----------------------------------------------+
                          ^
                          |  lathe-gdb: remote serial protocol over TCP
```

| Crate | Contents |
|---|---|
| `lathe-isa` | instruction table, decoder for 32-bit and compressed encodings, encoder, compressor, disassembler, register and CSR names |
| `lathe-elf` | ELF64 writer (sections, symbols, program headers) and reader |
| `lathe-asm` | the assembler: preprocessor, expressions, pseudo-instructions, iterative layout with branch relaxation, listings |
| `lathe-emu` | hart state, interpreter, CSRs, traps, Sv39 MMU, devices, device tree, ELF loader, main loop |
| `lathe-gdb` | GDB remote serial protocol stub |
| `lathe` | the command-line tool |

[docs/internals.md](docs/internals.md) explains how the pieces work.

## Tests

`cargo test` runs 83 Rust tests. Several of them run guest programs:

- **Instruction tests** (`tests/isa`, 86 programs, about 3,800 cases),
  modelled on the riscv-tests categories. Each program reports through the
  test device; a failure names the case number.
  - `rv64ui` (43): every RV64I instruction, including loads and stores at
    all widths, branches forwards and backwards, `jal`/`jalr`, `lui` and
    `auipc`, self-modifying code with `fence.i`, misaligned data access.
  - `rv64um` (13), `rv64ua` (19, every AMO in both widths plus LR/SC).
    The ALU, M and A cases use operand lists whose expected values were
    computed independently of the emulator.
  - `rv64uc`: every compressed instruction, and a 32-bit instruction that
    straddles a page boundary.
  - `rv64mi`: machine CSRs, illegal instructions and `mtval`, `ecall` from
    each mode, `ebreak`, access faults, misaligned atomics, timer and
    software interrupts, `wfi`, vectored `mtvec`.
  - `rv64si`: delegation, `sret`, the `sstatus`/`sie`/`sip` views, counter
    enables, `TVM`/`TW`/`TSR`, delegated interrupts, vectored `stvec`.
  - `vm`: Sv39 with 4 KiB pages, megapages and gigapages, A/D updates,
    `sfence.vma`, read/write/execute faults, reserved encodings,
    misaligned superpages, non-canonical addresses, `SUM`, `MXR`, U-mode
    under paging, and `MPRV`.
- **Decoder round trips**: every valid 16-bit encoding and 400,000 random
  32-bit words are decoded and re-encoded; random encodings are
  disassembled and assembled again and must decode to the same thing.
- **Assembler tests**: encodings, labels, relocation operators, `li` for
  random 64-bit values, relaxation, compression, directives, macros and
  the text of error messages.
- **MMU and device tests**: page walks and TLB behaviour called directly,
  CSR access rules, interrupt priority, CLINT, PLIC claim/complete, UART,
  virtio requests, device tree contents.
- **Kernel transcript**: the kernel's console output must match
  `tests/kernel/expected.txt` exactly; it is also run assembled with
  compression and without a disk.
- **GDB stub**: a test client drives a session over TCP.
- **Command line**: the `lathe` binary is run for assembly, disassembly,
  listings, exit codes, piped input and the kernel with a disk file.

## Performance

lathe is an interpreter. Decoded instructions are cached per 4 KiB page of
RAM, so each instruction is decoded once until its page is written.
Measured with `lathe run <program> --stats` on an Apple M1 laptop (8
cores, release build). Other programs were using several cores at the time
(load average 11 to 15), so the table gives the lowest, median and highest
of seven runs.

| Program | Instructions | MIPS (low / median / high) |
|---|---|---|
| `examples/sieve.s`: primes below 2,000,000, 10 rounds | 290.5 M | 111 / 141 / 144 |
| `examples/crc32.s`: bitwise CRC-32 of 64 KiB, 20 rounds | 65.6 M | 126 / 128 / 129 |
| `examples/loop.s`: two-instruction countdown | 200 M | 92 / 131 / 136 |

The teaching kernel runs 0.33 million instructions in about 3 ms; that is
too short for a meaningful rate. No other emulator was installed on the
measuring machine, so there is no comparison.

## Status

What works: everything listed above. All tests pass locally on macOS with
the stable toolchain and with Rust 1.82 (the minimum supported version).
The CI workflow in `.github/workflows/ci.yml` runs them on Linux, macOS
and Windows as well, but it has not run yet.

What is missing or limited:

- No floating point (F/D), no vector, no B extension, no Sstc, no PMP
  enforcement (the PMP CSRs exist and accept writes).
- One hart only. `mtime` counts retired instructions, not wall-clock time;
  `wfi` skips ahead to the next timer interrupt.
- The decoded-instruction cache covers RAM only; code cannot run from
  device memory.
- Misaligned loads and stores to RAM are completed (the spec allows
  either); misaligned atomics trap.
- The assembler produces executables only, no relocatable objects, and has
  no linker. `.macro` supports named parameters and defaults but not
  `vararg`; `.irp` is not supported.
- The kernel is a teaching example: one kernel stack, a fixed process
  table, polled I/O, no memory allocator.

## Roadmap

None of these exist yet:

1. Boot OpenSBI and a Linux kernel. The device layout and device tree
   follow QEMU's `virt` board for this reason, but it has not been tried.
   Until F/D exist, Linux would have to be configured without FPU support.
2. F and D floating-point extensions.
3. A JIT or a block-chaining interpreter to raise speed.
4. Several harts (SMP), with per-hart CLINT state and PLIC contexts.
5. Relocatable object output and a small linker, so programs can be split
   across files without `.include`.

## License

MIT. See [LICENSE](LICENSE).
