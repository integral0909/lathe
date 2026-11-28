# rv64si: exception delegation with medeleg, S-mode traps and sret.
    .include "../macros.s"
    RVTEST_BEGIN

    la      t0, m_trap
    csrw    mtvec, t0
    la      t0, s_trap
    csrw    stvec, t0
    li      t0, (1 << 8) | (1 << 3)
    csrw    medeleg, t0

    TEST 2
    # Breakpoints in M-mode are never delegated.
    li      s1, 0
    ebreak
    EXPECT  s1, 1
    EXPECT  s2, 3

    ENTER_S

    TEST 3
    # ebreak in S goes to the S handler; SPP records S.
    li      s1, 0
1:  ebreak
    EXPECT  s1, 2
    EXPECT  s2, 3
    la      t0, 1b
    bne     s3, t0, fail
    EXPECT  s5, 1

    TEST 4
    # ecall from S is not delegated: it reaches M with cause 9.
    li      s1, 0
    ecall
    EXPECT  s1, 1
    EXPECT  s2, 9

    TEST 5
    # Go to U-mode with sret, then ecall from U to the S handler.
    li      s1, 0
    li      t0, 1 << 8
    csrc    sstatus, t0
    la      t0, user
    csrw    sepc, t0
    sret
user:
    ecall
    # The S handler returns here in U-mode; ecall again to get back to S.
    EXPECT  s1, 2
    EXPECT  s2, 8
    EXPECT  s5, 0
    li      s7, 1
    ecall
back_in_s:
    TEST 6
    # sstatus.SPIE/SIE: a trap clears SIE and saves it in SPIE.
    csrsi   sstatus, 2
    li      s1, 0
    ebreak
    EXPECT  s6, 1
    csrr    a0, sstatus
    andi    a0, a0, 2
    EXPECT  a0, 2

    j pass

    .align 2
m_trap:
    li      s1, 1
    csrr    s2, mcause
    csrr    t0, mepc
    addi    t0, t0, 4
    csrw    mepc, t0
    mret

    .align 2
s_trap:
    li      s1, 2
    csrr    s2, scause
    csrr    s3, sepc
    csrr    t0, sstatus
    srli    s5, t0, 8
    andi    s5, s5, 1
    srli    s6, t0, 5
    andi    s6, s6, 1
    # Second ecall from U: return to S at back_in_s.
    beqz    s7, 1f
    li      s7, 0
    la      t0, back_in_s
    csrw    sepc, t0
    li      t0, 1 << 8
    csrs    sstatus, t0
    sret
1:  addi    s3, s3, 0
    csrr    t0, sepc
    addi    t0, t0, 4
    csrw    sepc, t0
    sret
    RVTEST_END
