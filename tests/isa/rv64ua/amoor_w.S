# rv64ua: amoor.w (generated case list; expected values computed independently)
    .include "../macros.s"

    RVTEST_BEGIN

    TEST 2
    la a0, amo_data
    li a1, 0x0000000000000000
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amoor.w.rl a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 3
    la a0, amo_data
    li a1, 0x0000000000000000
    sw a1, 0(a0)
    li a2, 0xfffffffffffff800
    amoor.w.aqrl a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000fffff800
    TEST 4
    la a0, amo_data
    li a1, 0x0000000000000001
    sw a1, 0(a0)
    li a2, 0x7fffffffffffffff
    amoor.w a3, a2, (a0)
    EXPECT a3, 0x0000000000000001
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000ffffffff
    TEST 5
    la a0, amo_data
    li a1, 0x0000000000000001
    sw a1, 0(a0)
    li a2, 0xffffffffffffffff
    amoor.w.aq a3, a2, (a0)
    EXPECT a3, 0x0000000000000001
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000ffffffff
    TEST 6
    la a0, amo_data
    li a1, 0xffffffffffffffff
    sw a1, 0(a0)
    li a2, 0x7fffffffffffffff
    amoor.w.rl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000ffffffff
    TEST 7
    la a0, amo_data
    li a1, 0xffffffffffffffff
    sw a1, 0(a0)
    li a2, 0x000000007fffffff
    amoor.w.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000ffffffff
    TEST 8
    la a0, amo_data
    li a1, 0x000000007fffffff
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amoor.w a3, a2, (a0)
    EXPECT a3, 0x000000007fffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000ffffffff
    TEST 9
    la a0, amo_data
    li a1, 0x000000007fffffff
    sw a1, 0(a0)
    li a2, 0x0000000000000000
    amoor.w.aq a3, a2, (a0)
    EXPECT a3, 0x000000007fffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x000000007fffffff
    TEST 10
    la a0, amo_data
    li a1, 0x0000000080000000
    sw a1, 0(a0)
    li a2, 0x8000000000000000
    amoor.w.rl a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 11
    la a0, amo_data
    li a1, 0x0000000080000000
    sw a1, 0(a0)
    li a2, 0x000000007fffffff
    amoor.w.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000ffffffff
    TEST 12
    la a0, amo_data
    li a1, 0xffffffff80000000
    sw a1, 0(a0)
    li a2, 0x123456789abcdef0
    amoor.w a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    lwu a4, 0(a0)
    EXPECT a4, 0x000000009abcdef0
    TEST 13
    la a0, amo_data
    li a1, 0xffffffff80000000
    sw a1, 0(a0)
    li a2, 0x0000000000000001
    amoor.w.aq a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000001
    TEST 14
    la a0, amo_data
    li a1, 0x7fffffffffffffff
    sw a1, 0(a0)
    li a2, 0x0000000000000000
    amoor.w.rl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000ffffffff
    TEST 15
    la a0, amo_data
    li a1, 0x7fffffffffffffff
    sw a1, 0(a0)
    li a2, 0xffffffffffffffff
    amoor.w.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000ffffffff
    TEST 16
    la a0, amo_data
    li a1, 0x8000000000000000
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amoor.w a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 17
    la a0, amo_data
    li a1, 0x8000000000000000
    sw a1, 0(a0)
    li a2, 0x000000007fffffff
    amoor.w.aq a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    lwu a4, 0(a0)
    EXPECT a4, 0x000000007fffffff
    TEST 18
    la a0, amo_data
    li a1, 0x123456789abcdef0
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amoor.w.rl a3, a2, (a0)
    EXPECT a3, 0xffffffff9abcdef0
    lwu a4, 0(a0)
    EXPECT a4, 0x000000009abcdef0
    TEST 19
    la a0, amo_data
    li a1, 0x123456789abcdef0
    sw a1, 0(a0)
    li a2, 0x8000000000000000
    amoor.w.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffff9abcdef0
    lwu a4, 0(a0)
    EXPECT a4, 0x000000009abcdef0
    TEST 20
    la a0, amo_data
    li a1, 0xfffffffffffff800
    sw a1, 0(a0)
    li a2, 0xfffffffffffff800
    amoor.w a3, a2, (a0)
    EXPECT a3, 0xfffffffffffff800
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000fffff800
    TEST 21
    la a0, amo_data
    li a1, 0xfffffffffffff800
    sw a1, 0(a0)
    li a2, 0x8000000000000000
    amoor.w.aq a3, a2, (a0)
    EXPECT a3, 0xfffffffffffff800
    lwu a4, 0(a0)
    EXPECT a4, 0x00000000fffff800
    TEST 22
    la a0, amo_data
    li a1, 5
    sw a1, 0(a0)
    li a2, 7
    amoor.w a2, a2, (a0)
    EXPECT a2, 0x0000000000000005

    j pass
    RVTEST_END

    .data
    .align 3
amo_data:
    .dword 0
