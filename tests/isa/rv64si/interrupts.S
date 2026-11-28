# rv64si: delegated supervisor interrupts.
    .include "../macros.s"
    .equ MTIMECMP, 0x2004000
    RVTEST_BEGIN

    la      t0, m_trap
    csrw    mtvec, t0
    la      t0, s_trap
    csrw    stvec, t0
    li      t0, 0x222
    csrw    mideleg, t0

    TEST 2
    # A delegated interrupt is not taken in M-mode.
    li      s1, 0
    li      t0, 2
    csrs    mie, t0
    csrsi   mip, 2
    csrsi   mstatus, 2
    nop
    EXPECT  s1, 0
    csrci   mstatus, 2

    TEST 3
    # In S-mode with SIE it is taken by the S handler.
    ENTER_S
    li      s1, 0
    csrsi   sstatus, 2
    nop
    csrci   sstatus, 2
    EXPECT  s1, 2
    li      t0, 0x8000000000000001
    bne     s2, t0, fail

    TEST 4
    # Supervisor timer interrupt: M-mode raises STIP.
    li      s1, 0
    li      t0, 1 << 5
    csrs    sie, t0
    ecall                   # M: set STIP
    csrsi   sstatus, 2
    nop
    csrci   sstatus, 2
    EXPECT  s1, 2
    li      t0, 0x8000000000000005
    bne     s2, t0, fail

    TEST 5
    # In U-mode an S interrupt is taken even with SIE clear.
    li      s1, 0
    csrsi   sip, 2
    li      t0, 1 << 8
    csrc    sstatus, t0
    la      t0, user
    csrw    sepc, t0
    sret
user:
    nop
    nop
    j       fail
after_user:
    EXPECT  s1, 2
    EXPECT  s5, 0

    TEST 6
    # A machine timer interrupt is taken in S-mode even with MIE clear.
    li      s1, 0
    ecall                   # M: arm the timer, enable MTIE
    li      a0, 1000
1:  addi    a0, a0, -1
    bnez    a0, 1b
    EXPECT  s1, 3

    TEST 7
    # Vectored stvec: SSI enters at base + 4.
    la      t0, s_vec
    ori     t0, t0, 1
    csrw    stvec, t0
    li      s1, 0
    csrsi   sip, 2
    csrsi   sstatus, 2
    nop
    csrci   sstatus, 2
    EXPECT  s1, 9

    j pass

    .align 2
m_trap:
    csrr    t0, mcause
    bltz    t0, 2f
    # ecall from S: first call sets STIP, second arms the machine timer.
    csrr    t1, mepc
    addi    t1, t1, 4
    csrw    mepc, t1
    bnez    s8, 1f
    li      s8, 1
    li      t0, 1 << 5
    csrs    mip, t0
    mret
1:  li      t0, MTIMECMP
    sd      zero, 0(t0)
    li      t0, 1 << 7
    csrs    mie, t0
    mret
2:  li      s1, 3
    li      t0, -1
    li      t1, MTIMECMP
    sd      t0, 0(t1)
    mret

    .align 2
s_trap:
    li      s1, 2
    csrr    s2, scause
    csrr    t0, sstatus
    srli    s5, t0, 8
    andi    s5, s5, 1
    csrci   sip, 2
    # STIP cannot be cleared from S; mask it instead.
    li      t0, 1 << 5
    csrc    sie, t0
    # Coming from U-mode: continue at after_user in S-mode.
    beqz    s5, 1f
    sret
1:  la      t0, after_user
    csrw    sepc, t0
    li      t0, 1 << 8
    csrs    sstatus, t0
    sret

    .align 6
s_vec:
    j       fail
    j       s_vec_ssi
s_vec_ssi:
    li      s1, 9
    csrci   sip, 2
    sret
    RVTEST_END
