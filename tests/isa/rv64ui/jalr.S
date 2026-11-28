# rv64ui: jalr target is (rs1 + imm) & ~1; rd may equal rs1.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    la      t0, 1f
    jalr    t1, t0, 0
2:  j       fail
1:  la      a0, 2b
    bne     t1, a0, fail
    TEST 3
    la      t0, 3f
    addi    t0, t0, -4
    jalr    t1, 4(t0)
    j       fail
3:  TEST 4
    # rd == rs1
    la      t0, 4f
    jalr    t0, t0, 0
5:  j       fail
4:  la      a0, 5b
    bne     t0, a0, fail
    TEST 5
    # low bit is cleared
    la      t0, 6f
    addi    t0, t0, 1
    jalr    x0, 0(t0)
    j       fail
6:  TEST 6
    # call/ret
    li      a0, 0
    call    func
    EXPECT  a0, 9
    TEST 7
    tail_test:
    la      ra, 7f
    tail    func
    j       fail
7:  EXPECT  a0, 18

    j pass
func:
    addi    a0, a0, 9
    ret
    RVTEST_END
