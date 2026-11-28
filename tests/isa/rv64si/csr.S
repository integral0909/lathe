# rv64si: supervisor CSR views and privilege checks.
    .include "../macros.s"
    RVTEST_BEGIN

    la      t0, m_trap
    csrw    mtvec, t0

    TEST 2
    # sstatus is a view of mstatus.
    ENTER_S
    csrsi   sstatus, 2
    csrr    a0, sstatus
    andi    a0, a0, 2
    EXPECT  a0, 2
    # MPP and MIE are not visible.
    li      t0, 0x1888
    and     a1, a0, t0
    EXPECT  a1, 0
    csrci   sstatus, 2

    TEST 3
    # mstatus is not accessible from S-mode.
    li      s1, 0
    csrr    a0, mstatus
    EXPECT  s1, 1
    EXPECT  s2, 2
    li      s1, 0
    csrw    mscratch, a0
    EXPECT  s1, 1

    TEST 4
    # sie only exposes delegated bits.
    li      t0, -1
    csrw    sie, t0
    csrr    a0, sie
    EXPECT  a0, 0
    ecall                   # back to M: delegate the S interrupts
    li      t0, 0x222
    csrw    mideleg, t0
    ENTER_S
    li      t0, -1
    csrw    sie, t0
    csrr    a0, sie
    EXPECT  a0, 0x222
    csrw    sie, zero
    # sip: SSIP is writable when delegated.
    csrsi   sip, 2
    csrr    a0, sip
    EXPECT  a0, 2
    csrci   sip, 2

    TEST 5
    # Counters need mcounteren.
    li      s1, 0
    rdcycle a0
    EXPECT  s1, 1
    EXPECT  s2, 2
    ecall
    li      t0, 7
    csrw    mcounteren, t0
    ENTER_S
    li      s1, 0
    rdcycle a0
    rdtime  a0
    rdinstret a0
    EXPECT  s1, 0

    TEST 6
    # In U-mode counters also need scounteren.
    li      t0, 3 << 11
    ecall
    ENTER_U
    li      s1, 0
    rdcycle a0
    EXPECT  s1, 1
    ecall
    ENTER_S
    li      t0, 1
    csrw    scounteren, t0
    ecall
    ENTER_U
    li      s1, 0
    rdcycle a0
    EXPECT  s1, 0
    li      s1, 0
    rdtime  a0
    EXPECT  s1, 1
    # U-mode cannot touch S CSRs.
    li      s1, 0
    csrr    a0, sstatus
    EXPECT  s1, 1
    # sret, mret, wfi and sfence.vma are illegal in U-mode.
    li      s1, 0
    sret
    EXPECT  s1, 1
    li      s1, 0
    mret
    EXPECT  s1, 1
    li      s1, 0
    wfi
    EXPECT  s1, 1
    li      s1, 0
    sfence.vma
    EXPECT  s1, 1
    ecall

    TEST 7
    # TVM, TW and TSR trap the matching instructions in S-mode.
    li      t0, (1 << 20) | (1 << 21) | (1 << 22)
    csrs    mstatus, t0
    ENTER_S
    li      s1, 0
    csrr    a0, satp
    EXPECT  s1, 1
    li      s1, 0
    sfence.vma
    EXPECT  s1, 1
    li      s1, 0
    wfi
    EXPECT  s1, 1
    li      s1, 0
    sret
    EXPECT  s1, 1
    li      s1, 0
    mret
    EXPECT  s1, 1
    ecall
    li      t0, (1 << 20) | (1 << 21) | (1 << 22)
    csrc    mstatus, t0
    ENTER_S
    li      s1, 0
    csrw    satp, zero
    sfence.vma
    EXPECT  s1, 0

    TEST 8
    # satp ignores writes with an unsupported mode.
    li      t0, (9 << 60) | 0x1234
    csrw    satp, t0
    csrr    a0, satp
    EXPECT  a0, 0

    j pass

    # M handler: records the trap. An ecall returns in M-mode after the
    # ecall; any other trap returns to the next instruction in the same mode.
    .align 2
m_trap:
    li      s1, 1
    csrr    s2, mcause
    csrr    t0, mepc
    addi    t0, t0, 4
    csrw    mepc, t0
    csrr    t0, mcause
    addi    t0, t0, -8
    li      t1, 3
    bgeu    t0, t1, 1f
    li      t0, 3 << 11
    csrs    mstatus, t0
1:  mret
    RVTEST_END
