# rv64ui: x0 is hard-wired to zero, nop does nothing, li builds 64-bit constants.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    addi    x0, x0, 5
    bnez    x0, fail
    li      x0, -1
    bnez    x0, fail
    TEST 3
    li      a0, 7
    nop
    nop
    EXPECT  a0, 7
    TEST 4
    li      a0, 0x123456789abcdef0
    srli    a1, a0, 32
    EXPECT  a1, 0x12345678
    slli    a2, a0, 32
    srli    a2, a2, 32
    EXPECT  a2, 0x9abcdef0
    TEST 5
    li      a0, 0x8000000000000000
    li      a1, 1
    slli    a1, a1, 63
    bne     a0, a1, fail
    TEST 6
    li      a0, -0x800
    addi    a0, a0, 0x7ff
    EXPECT  a0, -1
    TEST 7
    # pseudo-instructions
    li      a0, 5
    neg     a1, a0
    EXPECT  a1, -5
    not     a2, a0
    EXPECT  a2, -6
    seqz    a3, zero
    EXPECT  a3, 1
    snez    a3, a0
    EXPECT  a3, 1
    sltz    a3, a1
    EXPECT  a3, 1
    sgtz    a3, a1
    EXPECT  a3, 0
    li      a4, 0xffffffff80000001
    sext.w  a5, a4
    EXPECT  a5, 0xffffffff80000001
    li      a4, 0x1ff
    zext.b  a5, a4
    EXPECT  a5, 0xff
    negw    a6, a0
    EXPECT  a6, -5
    TEST 8
    li      a0, 3
    li      a1, 4
    bgt     a0, a1, fail
    ble     a1, a0, fail
    bgtu    a0, a1, fail
    bleu    a1, a0, fail
    blez    a0, fail
    bltz    a0, fail
    bgtz    zero, fail
    bgez    a0, 1f
    j       fail
1:

    j pass
    RVTEST_END
