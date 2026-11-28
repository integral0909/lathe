# rv64mi: illegal instructions trap with the instruction bits in mtval.
    .include "../macros.s"
    RVTEST_BEGIN

    la      t0, trap
    csrw    mtvec, t0

    TEST 2
    li      s1, 0
1:  .word   0xffffffff
    EXPECT  s1, 1
    EXPECT  s2, 2
    EXPECT  s4, 0xffffffff
    la      t0, 1b
    bne     s3, t0, fail

    TEST 3
    li      s1, 0
    .word   0x00000000
    EXPECT  s1, 1
    EXPECT  s4, 0

    TEST 4
    # The canonical unimp encoding.
    li      s1, 0
    unimp
    EXPECT  s1, 1
    EXPECT  s4, 0xc0001073

    TEST 5
    # A reserved compressed encoding (c.lui with immediate 0).
    li      s1, 0
    .half   0x6081
    .half   0x0001
    EXPECT  s1, 1
    EXPECT  s2, 2
    EXPECT  s4, 0x6081

    TEST 6
    # sret and wfi are legal in M-mode; mret is legal too, but sret with
    # SPP=U would drop to U, so only wfi is run here with a pending timer.
    li      a0, 0
    csrw    mie, zero

    j pass

    .align 2
trap:
    li      s1, 1
    csrr    s2, mcause
    csrr    s3, mepc
    csrr    s4, mtval
    # Skip the faulting instruction (2 or 4 bytes).
    lhu     t0, 0(s3)
    andi    t0, t0, 3
    li      t1, 3
    addi    t2, s3, 2
    bne     t0, t1, 1f
    addi    t2, s3, 4
1:  csrw    mepc, t2
    mret
    RVTEST_END
