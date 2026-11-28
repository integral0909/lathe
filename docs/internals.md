# How lathe works

This page walks through the emulator, the assembler and the teaching
kernel. It assumes some familiarity with RISC-V, but not with emulators.

## The pieces

There are six crates. `lathe-isa` knows the instruction set: how to turn
32-bit and 16-bit encodings into a common `Inst` value, and back, and how
to print one. Both the assembler and the emulator use it, so they agree on
every encoding. `lathe-elf` reads and writes ELF files. `lathe-asm` is the
assembler, `lathe-emu` the machine, `lathe-gdb` the debugger stub, and
`lathe` the command-line tool that ties them together.

## Decoding

`Inst` holds an operation, three register numbers, a length (2 or 4) and a
64-bit immediate. A compressed instruction decodes into the same `Inst` as
its 32-bit equivalent, with `len = 2`. So `c.addi a0, 1` and
`addi a0, a0, 1` execute through the same code. The immediate is already
sign-extended and shifted into place (for `lui` it is the full value, for a
branch it is the byte offset), so the interpreter never looks at raw bits.

An encoding that is not part of the supported set decodes to
`Op::Illegal` with the raw bits in the immediate, which later become
`mtval`.

The encoder works the other way, and the compressor tries to find a 16-bit
form for an `Inst`. Two tests hold these together: every valid 16-bit
encoding must survive decode, compress and decode again, and random 32-bit
words must survive decode and encode.

## The machine

`Machine` owns the hart state (registers, pc, privilege, CSRs), the bus
with RAM and devices, and a TLB.

### The main loop

`Machine::run` repeats two things: execute one instruction, and every now
and then handle "events". An event check happens when the instruction
counter reaches `next_event`. That value is the earliest of:

- the next timer deadline (`mtimecmp`),
- the end of the instruction budget,
- a polling interval of 4096 instructions (for UART input),
- *now*, when an instruction did something that may change what happens
  next: a CSR write, `mret`/`sret`, `wfi`, a trap, or any device access.

The event check takes a pending poweroff request, picks up UART input,
recomputes the PLIC inputs, and takes the highest-priority interrupt that
is pending, enabled and allowed in the current mode. Between event checks
the loop only fetches and executes, which keeps the common path short.

### Fetching from the decoded-instruction cache

Decoding is not free, and most code runs many times. RAM is divided into
4 KiB pages, and each page that code runs from gets an array of 2048
decoded instructions, one slot per 2-byte position. A slot starts empty;
the first fetch decodes the instruction and fills it.

The loop also remembers which virtual page the last fetch came from and
where it is in RAM. If the next pc is on the same page, it reads the slot
directly without translating the address again. That cached translation
is dropped on anything that could change it: a trap, `mret`/`sret`, a
write to `satp` or `mstatus`, `sfence.vma`, `fence.i`.

Every store to RAM checks whether the page has decoded instructions and,
if so, throws them away. Self-modifying code therefore works even without
`fence.i`. `fence.i` drops all decoded pages anyway, as the specification
expects. DMA from the virtio device goes through the same check.

A 32-bit instruction that starts in the last two bytes of a page is
decoded on every execution and never cached, because its two halves may
belong to different physical pages.

### Executing

`exec` is one large `match` on the operation. Each arm reads its source
registers, computes, writes the destination and sets the next pc. Writing
to `x0` is allowed and immediately undone. Loads and stores go through
`load` and `store`, which translate the address, then either read RAM
directly or call the bus for a device.

Misaligned loads and stores are split into byte accesses. A misaligned
store first checks that every byte can be written, so a fault leaves
memory unchanged. Atomics must be aligned and must target RAM; otherwise
they raise a misaligned or access fault.

LR records the physical address of the reservation. SC succeeds only if
the reservation is still there and is cleared either way. Traps and
`mret`/`sret` also clear it.

### Traps

A trap needs three things: a cause, a value for `mtval`/`stval`, and the
pc of the instruction. Exceptions travel as a `Trap` value returned from
`exec` or from the memory functions. Interrupts are found in the event
check.

`take_trap` decides where the trap goes. It goes to S-mode if the current
mode is S or U and the cause's bit is set in `medeleg` (for exceptions) or
`mideleg` (for interrupts); otherwise it goes to M-mode. It then saves the
pc in `sepc` or `mepc`, the old interrupt-enable bit in `SPIE` or `MPIE`,
the old mode in `SPP` or `MPP`, clears the enable bit, and jumps to `stvec`
or `mtvec`. With a vectored vector, interrupts jump to `base + 4 * cause`.

If a fetch fault happens at the address the trap handler is at, the
machine would trap forever. lathe notices this and stops with a message.

### CSRs

CSR state lives in a plain struct. Reading and writing go through two
functions that first check the privilege bits in the CSR number, the
read-only range, `TVM` for `satp`, and `mcounteren`/`scounteren` for the
counters. `sstatus`, `sie` and `sip` are views onto `mstatus`, `mie` and
`mip` with masks. `mip` is assembled on each read from the software bits
(SSIP, STIP, SEIP) and from the devices (MSIP and MTIP from the CLINT,
MEIP and SEIP from the PLIC).

### Time

`mtime` is the number of instructions executed plus an offset. This makes
runs deterministic: the kernel transcript is the same on every machine.
The device tree advertises 10 MHz, so one emulated second is ten million
instructions. When the hart executes `wfi` and nothing is pending, lathe
moves time forward to the next timer interrupt instead of spinning. If no
interrupt could ever wake the hart, the run stops with a message.

## Virtual memory

`translate` handles every data access and every fetch that misses the
cached fetch page. In M-mode (without `MPRV`), or with `satp` in bare
mode, the virtual address is the physical address.

Otherwise it looks in a 256-entry direct-mapped TLB indexed by the low
bits of the virtual page number. Each entry maps one 4 KiB page, even when
the page table used a megapage or gigapage; the entry stores the physical
address of that 4 KiB piece. A hit still checks permissions, because the
answer depends on the current mode, `SUM` and `MXR`. A store through an
entry whose dirty bit is clear goes back to the page table to set it.

A miss walks the three levels of the Sv39 table. It checks the PTE rules
(valid, no write without read, reserved bits zero, aligned superpages),
the permissions, and sets the accessed bit, and the dirty bit for stores,
in memory. Then it fills the TLB. `sfence.vma` and writes to `satp` empty
the whole TLB; lathe does not keep entries per ASID.

## Devices

The physical address map follows QEMU's `virt` board:

| Address | Device |
|---|---|
| `0x0010_0000` | test device: write `0x5555` to power off, `(code << 16) \| 0x3333` to fail |
| `0x0200_0000` | CLINT: `msip`, `mtimecmp`, `mtime` |
| `0x0c00_0000` | PLIC: 31 sources, context 0 for M-mode, context 1 for S-mode |
| `0x1000_0000` | 16550 UART, interrupt 10 |
| `0x1000_1000` | virtio-mmio block device (version 2), interrupt 1 |
| `0x8000_0000` | RAM |

The UART transmits instantly, so its line status always says the
transmitter is empty. Received bytes come from a queue that a host thread
fills from standard input. The PLIC uses level-triggered inputs: a source
is pending while its line is high and it is not being serviced.

The virtio device serves requests during the write to `QueueNotify`. It
walks the descriptor chain, treats the device-readable parts as one byte
stream (header, then data for writes) and the device-writable parts as
another (data for reads, then the status byte), and adds an entry to the
used ring. The backing store is a file or, in tests, a byte vector.

### Boot

`Machine::new` builds a device tree that describes the memory, the CPU
with its ISA string and MMU type, and every device. It places the tree in
the last page-aligned space at the top of RAM, sets `a0` to the hart id
(0) and `a1` to the tree's address, and starts at the ELF entry point in
M-mode. That is the convention OpenSBI and Linux expect from earlier boot
stages. `lathe dtb` prints the tree.

## The debugger stub

The stub speaks the GDB remote serial protocol over TCP. Breakpoints are
kept in a list that the run loop checks before each instruction, so guest
memory is never patched. While the target runs, the stub executes slices
of 100,000 instructions and checks the socket for a Ctrl-C between them.
After stopping at a breakpoint, the next run executes that instruction
first, so `continue` does not stop on the same breakpoint again.

## The assembler

Assembly happens in three stages.

1. **Preprocessing** reads files, strips comments, splits statements,
   follows `.include`, expands `.macro` and `.rept`, and evaluates `.if`.
   It also remembers constant `.equ` values so that `.if`, `.rept` and
   `-D` symbols work.
2. **Parsing** turns each statement into an item: a label, a symbol
   definition, data, alignment or an instruction. Pseudo-instructions stay
   as one item (`li`, `la`, `call`, ...) until layout, because their size
   is not known yet. Numeric labels are renamed to unique names here.
3. **Layout** gives every item an address. It repeats until nothing
   changes: compute addresses from the current sizes, define the symbols,
   then let each instruction item say how many bytes it needs at its
   address. Sizes only grow, which guarantees the loop ends. A final pass
   encodes everything with strict checks and reports errors.

Encoding an item means expanding it into machine instructions (`li`
becomes its constant sequence, a far branch becomes an inverted branch
over a `jal`) and compressing each one when allowed. If the item has more
room than it needs, some instructions are written in their 32-bit form or
the rest is filled with `nop`s.

## The teaching kernel

The kernel in `kernel/` is about 1,300 lines of lathe assembly. It runs
five small programs, each in its own address space.

**Boot (M-mode, `boot.s`).** The kernel starts in M-mode. It sets
`mtvec`, opens PMP to all of memory (needed on real hardware, harmless
here), delegates exceptions and supervisor interrupts to S-mode, arms the
first timer interrupt and drops to S-mode with `mret`.

**The tick.** Only M-mode can take the machine timer interrupt. Its
handler sets the next `mtimecmp` and raises the supervisor software
interrupt bit in `mip`. Because that interrupt is delegated, S-mode sees
it as soon as it runs user code. This is how xv6 handled the timer before
Sstc existed.

**Paging (`vm.s`).** Every address space maps two kernel gigapages without
the U bit: device memory at `0x0` and RAM at `0x80000000`. User memory is
the third gigabyte, from `0x40000000`, mapped with 4 KiB pages: the
program's code pages (read and execute) and one stack page (read and
write). Each process has its own root, level-1 and level-0 table.

**Traps (`trap.s`).** While a process runs, `sscratch` holds its process
table entry. The trap entry swaps `t6` with `sscratch`, saves all
registers and the pc into the entry, switches to the kernel stack and
looks at `scause`. Inside the kernel `sscratch` is zero, so a trap that
finds zero there came from the kernel itself. That only happens on
purpose in the idle loop, which waits with `wfi` and interrupts enabled
when every process is asleep.

The kernel never blocks in the middle of a system call. It runs each trap
to completion and then calls the scheduler, which picks a process and
restores its registers with `sret`. So one kernel stack is enough.

**Scheduling (`proc.s`).** On every tick the current process goes back to
the runnable state and the scheduler picks the next runnable one in
order. Sleeping processes wake when the tick count reaches their wake
time. When every process has exited, the kernel prints a summary and
powers off.

**System calls.** `a7` holds the number and `a0`-`a2` the arguments:

| Number | Call | |
|---|---|---|
| 1 | `write(buf, len)` | write bytes to the console |
| 2 | `exit(code)` | |
| 3 | `getpid()` | |
| 4 | `yield()` | |
| 5 | `sleep(ticks)` | |
| 6 | `read(sector, buf)` | read 512 bytes from the disk |
| 7 | `uptime()` | ticks since boot |

The kernel checks that user buffers lie inside the user region before it
touches them, and sets `sstatus.SUM` so that it may access user pages.

**The disk driver (`virtio.s`).** It negotiates the version-1 feature,
sets up one eight-entry queue, and sends one request at a time as three
chained descriptors: header, data, status. It then waits for the used
ring, the same way it would on hardware.

**The programs (`user.s`).** `hello` prints and sleeps; `spin-a` and
`spin-b` compute without ever yielding, so their output only interleaves
because of preemption; `disk` reads two sectors and checks that a buffer
in kernel memory is refused; `fault` reads kernel memory and is killed.
Each program carries its own copy of a tiny library (`user.inc`), so it is
position-independent and can be mapped at `0x40000000`.

Because time is counted in instructions, the kernel prints the same
transcript on every run, which the test suite compares line by line.
