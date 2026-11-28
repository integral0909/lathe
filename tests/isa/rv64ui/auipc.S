# rv64ui: auipc adds the upper immediate to its own address.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    .align 3
1:  auipc   a0, 0
    la      a1, 1b
    bne     a0, a1, fail
    TEST 3
2:  auipc   a0, 1
    la      a1, 2b
    sub     a0, a0, a1
    EXPECT  a0, 4096
    TEST 4
3:  auipc   a0, 0xfffff
    la      a1, 3b
    sub     a0, a0, a1
    EXPECT  a0, -4096
    TEST 5
    # %pcrel_hi / %pcrel_lo pair
4:  auipc   a0, %pcrel_hi(target)
    addi    a0, a0, %pcrel_lo(4b)
    la      a1, target
    bne     a0, a1, fail

    j pass
    RVTEST_END
    .data
    .space 5000
target: .word 0
