# rv64ui: lui sign-extends the 32-bit result.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    lui     a0, 0
    EXPECT  a0, 0
    TEST 3
    lui     a0, 0xfffff
    srai    a0, a0, 1
    EXPECT  a0, 0xfffffffffffff800
    TEST 4
    lui     a0, 0x7ffff
    srai    a0, a0, 20
    EXPECT  a0, 0x7ff
    TEST 5
    lui     a0, 0x80000
    srai    a0, a0, 20
    EXPECT  a0, 0xfffffffffffff800
    TEST 6
    lui     x0, 0x80000
    bnez    x0, fail
    TEST 7
    lui     a0, 0x12345
    EXPECT  a0, 0x12345000

    j pass
    RVTEST_END
