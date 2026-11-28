# rv64ui: jal writes the return address and jumps.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    li      ra, 0
1:  jal     ra, 2f
    j       fail
2:  la      a1, 1b
    addi    a1, a1, 4
    bne     ra, a1, fail
    TEST 3
    # jal x0 does not write
    li      a0, 1
    jal     x0, 3f
    li      a0, 2
3:  EXPECT  a0, 1
    TEST 4
    # backward jump
    li      a0, 0
    j       5f
4:  addi    a0, a0, 1
    j       6f
5:  j       4b
6:  EXPECT  a0, 1
    TEST 5
    # long jump across 600 KiB
    jal     ra, far
    EXPECT  a0, 77
    j       pass

    .space  600 * 1024
far:
    li      a0, 77
    ret

    RVTEST_END
