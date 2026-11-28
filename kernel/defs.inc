# Constants shared by the kernel and its user programs.

# Devices (physical addresses, identity-mapped for the kernel).
    .equ UART, 0x10000000
    .equ UART_LSR, 5
    .equ TEST_DEV, 0x100000
    .equ MTIMECMP, 0x2004000
    .equ MTIME, 0x200bff8
    .equ VIRTIO, 0x10001000

# Scheduling: one tick every QUANTUM timer units (one unit per instruction
# on lathe).
    .equ QUANTUM, 20000
    .equ NPROC, 8

# Process table entry layout.
    .equ PROC_SIZE, 512
    .equ P_REGS, 0          # x0..x31, 8 bytes each (x0 unused)
    .equ P_PC, 256
    .equ P_STATE, 264
    .equ P_PID, 272
    .equ P_WAKE, 280        # tick at which a sleeping process wakes
    .equ P_SATP, 288
    .equ P_NAME, 296
    .equ P_PREEMPT, 304     # times the timer took the CPU away

    .equ S_UNUSED, 0
    .equ S_RUNNABLE, 1
    .equ S_SLEEPING, 2
    .equ S_EXITED, 3

# User address space: code pages from USER_BASE, one stack page below
# USER_STACK_TOP. Everything a user may pass to a system call must lie in
# [USER_BASE, USER_LIMIT).
    .equ USER_BASE, 0x40000000
    .equ USER_STACK_TOP, 0x40101000
    .equ USER_LIMIT, 0x40200000
    .equ STACK_L0_INDEX, 256

# Per-process pages: root table, level-1 table, level-0 table, stack.
    .equ PROC_PAGES, 4 * 4096

# Page table entry bits.
    .equ PTE_V, 1
    .equ PTE_R, 2
    .equ PTE_W, 4
    .equ PTE_X, 8
    .equ PTE_U, 16
    .equ PTE_G, 32
    .equ PTE_A, 64
    .equ PTE_D, 128

# System call numbers (in a7; arguments in a0..a2, result in a0).
    .equ SYS_WRITE, 1       # write(buf, len) -> len or -1
    .equ SYS_EXIT, 2        # exit(code)
    .equ SYS_GETPID, 3      # getpid() -> pid
    .equ SYS_YIELD, 4       # yield() -> 0
    .equ SYS_SLEEP, 5       # sleep(ticks) -> 0
    .equ SYS_READ, 6        # read(sector, buf) -> 0 or -1, reads 512 bytes
    .equ SYS_UPTIME, 7      # uptime() -> ticks since boot
