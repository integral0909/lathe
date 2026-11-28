# rv64ui: misaligned loads and stores to RAM are handled without traps
# (the privileged spec allows either; lathe completes them).
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    la      a0, buf
    li      a1, 0x0807060504030201
    sd      a1, 0(a0)
    li      a1, 0x100f0e0d0c0b0a09
    sd      a1, 8(a0)
    lh      a2, 1(a0)
    EXPECT  a2, 0x0302
    lw      a2, 3(a0)
    EXPECT  a2, 0x07060504
    ld      a2, 5(a0)
    EXPECT  a2, 0x0d0c0b0a09080706
    lwu     a2, 13(a0)
    EXPECT  a2, 0x100f0e
    TEST 3
    li      a1, 0x1122334455667788
    sd      a1, 3(a0)
    ld      a2, 3(a0)
    EXPECT  a2, 0x1122334455667788
    lbu     a2, 2(a0)
    EXPECT  a2, 0x03
    lbu     a2, 11(a0)
    EXPECT  a2, 0x0c
    sh      a1, 15(a0)
    lhu     a2, 15(a0)
    EXPECT  a2, 0x7788

    j pass
    RVTEST_END

    .data
    .align 3
buf: .space 32
