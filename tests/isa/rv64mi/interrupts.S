# rv64mi: timer and software interrupts, wfi, and vectored mtvec.
    .include "../macros.s"
    .equ CLINT, 0x2000000
    .equ MTIMECMP, CLINT + 0x4000
    .equ MTIME, CLINT + 0xbff8
    RVTEST_BEGIN

    la      t0, trap
    csrw    mtvec, t0

    TEST 2
    # Timer interrupt in M-mode.
    li      s1, 0
    li      t0, MTIME
    ld      t1, 0(t0)
    addi    t1, t1, 500
    li      t0, MTIMECMP
    sd      t1, 0(t0)
    li      t0, 1 << 7
    csrs    mie, t0
    csrsi   mstatus, 8
    li      a0, 100000
1:  bnez    s1, 2f
    addi    a0, a0, -1
    bnez    a0, 1b
    j       fail
2:  csrci   mstatus, 8
    li      t0, 0x8000000000000007
    bne     s2, t0, fail

    TEST 3
    # Interrupts stay pending while MIE is clear.
    li      s1, 0
    li      t0, MTIMECMP
    sd      zero, 0(t0)
    li      a0, 200
3:  addi    a0, a0, -1
    bnez    a0, 3b
    EXPECT  s1, 0
    csrr    a1, mip
    andi    a1, a1, 1 << 7
    beqz    a1, fail
    csrsi   mstatus, 8
    nop
    csrci   mstatus, 8
    EXPECT  s1, 1

    TEST 4
    # wfi wakes on a pending enabled interrupt even with MIE clear.
    li      s1, 0
    li      t0, MTIME
    ld      t1, 0(t0)
    li      t2, 1000000
    add     s6, t1, t2
    li      t0, MTIMECMP
    sd      s6, 0(t0)
    wfi
    li      t0, MTIME
    ld      t1, 0(t0)
    bltu    t1, s6, fail
    EXPECT  s1, 0
    li      t0, -1
    li      t1, MTIMECMP
    sd      t0, 0(t1)

    TEST 5
    # Software interrupt through msip.
    li      s1, 0
    li      t0, 1 << 3
    csrs    mie, t0
    csrsi   mstatus, 8
    li      t0, CLINT
    li      t1, 1
    sw      t1, 0(t0)
    nop
    nop
    csrci   mstatus, 8
    EXPECT  s1, 1
    li      t0, 0x8000000000000003
    bne     s2, t0, fail

    TEST 6
    # Vectored mode: the timer interrupt enters at base + 4 * 7.
    la      t0, vectors
    ori     t0, t0, 1
    csrw    mtvec, t0
    li      s1, 0
    li      t0, MTIMECMP
    sd      zero, 0(t0)
    csrsi   mstatus, 8
    nop
    csrci   mstatus, 8
    EXPECT  s1, 7
    la      t0, trap
    csrw    mtvec, t0

    TEST 7
    # mret restores MIE from MPIE and sets MPIE.
    li      t0, 3 << 11
    csrs    mstatus, t0
    li      t0, 1 << 7
    csrs    mstatus, t0
    csrci   mstatus, 8
    csrw    mie, zero
    la      t0, 4f
    csrw    mepc, t0
    mret
4:  csrr    a0, mstatus
    andi    a1, a0, 8
    beqz    a1, fail
    andi    a1, a0, 1 << 7
    beqz    a1, fail
    csrci   mstatus, 8

    j pass

    .align 2
trap:
    li      s1, 1
    csrr    s2, mcause
    # Silence the source.
    li      t0, -1
    li      t1, MTIMECMP
    sd      t0, 0(t1)
    li      t1, CLINT
    sw      zero, 0(t1)
    mret

    .align 6
vectors:
    .rept 7
    j       fail
    .endr
    j       vec_timer
vec_timer:
    li      s1, 7
    li      t0, -1
    li      t1, MTIMECMP
    sd      t0, 0(t1)
    mret
    RVTEST_END
