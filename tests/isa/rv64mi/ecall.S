# rv64mi: ecall from M, S and U, and ebreak.
    .include "../macros.s"
    RVTEST_BEGIN

    la      t0, trap
    csrw    mtvec, t0

    TEST 2
    li      s1, 0
1:  ecall
    EXPECT  s1, 1
    EXPECT  s2, 11
    la      t0, 1b
    bne     s3, t0, fail

    TEST 3
    # ebreak: cause 3, mtval = pc.
    li      s1, 0
2:  ebreak
    EXPECT  s1, 1
    EXPECT  s2, 3
    la      t0, 2b
    bne     s4, t0, fail

    TEST 4
    # ecall from U-mode.
    li      s1, 0
    li      t0, 3 << 11
    csrc    mstatus, t0
    la      t0, user
    csrw    mepc, t0
    mret
user:
    ecall
    EXPECT  s1, 1
    EXPECT  s2, 8
    EXPECT  s5, 0

    TEST 5
    # ecall from S-mode.
    li      s1, 0
    li      t0, 3 << 11
    csrc    mstatus, t0
    li      t0, 1 << 11
    csrs    mstatus, t0
    la      t0, super
    csrw    mepc, t0
    mret
super:
    ecall
    EXPECT  s1, 1
    EXPECT  s2, 9
    EXPECT  s5, 1

    TEST 6
    # c.ebreak.
    li      s1, 0
    .option push
    .option rvc
3:  c.ebreak
    .option pop
    .align 2
    EXPECT  s1, 1
    EXPECT  s2, 3

    j pass

    .align 2
trap:
    li      s1, 1
    csrr    s2, mcause
    csrr    s3, mepc
    csrr    s4, mtval
    csrr    t0, mstatus
    srli    s5, t0, 11
    andi    s5, s5, 3
    # Return in M-mode after the trapping instruction.
    li      t0, 3 << 11
    csrs    mstatus, t0
    lhu     t0, 0(s3)
    andi    t0, t0, 3
    li      t1, 3
    addi    t2, s3, 2
    bne     t0, t1, 1f
    addi    t2, s3, 4
1:  csrw    mepc, t2
    mret
    RVTEST_END
