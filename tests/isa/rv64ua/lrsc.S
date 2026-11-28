# rv64ua: load-reserved / store-conditional.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    # A successful pair stores and returns 0.
    la      a0, word
    li      a1, 10
    sw      a1, 0(a0)
    lr.w    a2, (a0)
    EXPECT  a2, 10
    addi    a2, a2, 1
    sc.w    a3, a2, (a0)
    EXPECT  a3, 0
    lw      a4, 0(a0)
    EXPECT  a4, 11
    TEST 3
    # A second sc without a new lr fails and does not store.
    li      a2, 99
    sc.w    a3, a2, (a0)
    beqz    a3, fail
    lw      a4, 0(a0)
    EXPECT  a4, 11
    TEST 4
    # sc to a different address fails.
    la      a5, dword
    lr.w    a2, (a0)
    sc.w    a3, a2, (a5)
    beqz    a3, fail
    TEST 5
    # lr.w sign-extends.
    li      a1, 0x80000000
    sw      a1, 0(a0)
    lr.w.aq a2, (a0)
    EXPECT  a2, 0xffffffff80000000
    sc.w.rl a3, zero, (a0)
    EXPECT  a3, 0
    TEST 6
    # Doubleword pair.
    la      a0, dword
    li      a1, 0x123456789
    sd      a1, 0(a0)
    lr.d    a2, (a0)
    EXPECT  a2, 0x123456789
    addi    a2, a2, 1
    sc.d    a3, a2, (a0)
    EXPECT  a3, 0
    ld      a4, 0(a0)
    EXPECT  a4, 0x12345678a
    TEST 7
    # Atomic increment loop.
    la      a0, word
    sw      zero, 0(a0)
    li      a5, 100
1:  lr.w    a2, (a0)
    addi    a2, a2, 1
    sc.w    a3, a2, (a0)
    bnez    a3, 1b
    addi    a5, a5, -1
    bnez    a5, 1b
    lw      a4, 0(a0)
    EXPECT  a4, 100
    TEST 8
    # A trap between lr and sc clears the reservation.
    la      t0, 2f
    csrw    mtvec, t0
    la      a0, word
    lr.w    a2, (a0)
    ecall
    .align 2
2:  la      t0, 3f
    csrw    mepc, t0
    mret
3:  sc.w    a3, a2, (a0)
    beqz    a3, fail

    j pass
    RVTEST_END

    .data
    .align 3
word:   .word 0, 0
dword:  .dword 0
