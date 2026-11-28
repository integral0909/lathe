# Machine-mode boot code and the machine trap handler.
#
# M-mode sets up delegation and the timer, then drops to S-mode at kmain.
# Afterwards it only runs on machine timer interrupts: it re-arms the
# timer and raises a supervisor software interrupt, which the kernel uses
# as its scheduling tick.

    .text
    .globl _start
_start:
    csrr    t0, mhartid
    bnez    t0, park
    la      sp, mstack_top
    mv      s0, a1                  # device tree address

    la      t0, m_trap
    csrw    mtvec, t0
    la      t0, m_scratch
    csrw    mscratch, t0

    # Allow S and U to access all memory (needed on hardware with PMP).
    li      t0, -1
    srli    t0, t0, 10
    csrw    pmpaddr0, t0
    li      t0, 0x1f                # NAPOT, R W X
    csrw    pmpcfg0, t0

    # Delegate exceptions (except ecall from S/M) and S interrupts.
    li      t0, 0xb1ff
    csrw    medeleg, t0
    li      t0, 0x222
    csrw    mideleg, t0
    li      t0, 7
    csrw    mcounteren, t0

    # First timer interrupt.
    li      t0, MTIME
    ld      t1, 0(t0)
    li      t2, QUANTUM
    add     t1, t1, t2
    li      t0, MTIMECMP
    sd      t1, 0(t0)
    li      t0, 1 << 7              # MTIE
    csrw    mie, t0

    # Enter S-mode at kmain with a0 = hart id, a1 = device tree.
    li      t0, 3 << 11
    csrc    mstatus, t0
    li      t0, 1 << 11
    csrs    mstatus, t0
    la      t0, kmain
    csrw    mepc, t0
    li      a0, 0
    mv      a1, s0
    mret

park:
    wfi
    j       park

    .align 2
m_trap:
    csrrw   sp, mscratch, sp
    sd      t0, 0(sp)
    sd      t1, 8(sp)
    sd      t2, 16(sp)
    csrr    t0, mcause
    bgez    t0, m_fatal
    # Machine timer: schedule the next tick and pass it on to S-mode.
    li      t1, MTIME
    ld      t2, 0(t1)
    li      t0, QUANTUM
    add     t2, t2, t0
    li      t1, MTIMECMP
    sd      t2, 0(t1)
    csrsi   mip, 2                  # SSIP
    ld      t0, 0(sp)
    ld      t1, 8(sp)
    ld      t2, 16(sp)
    csrrw   sp, mscratch, sp
    mret

m_fatal:
    la      sp, mstack_top
    la      a0, msg_mfatal
    call    puts
    csrr    a0, mcause
    call    print_hex
    la      a0, msg_mepc
    call    puts
    csrr    a0, mepc
    call    print_hex
    li      a0, '\n'
    call    putc
    li      a0, 3
    j       poweroff
