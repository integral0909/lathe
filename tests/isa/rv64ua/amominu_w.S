# rv64ua: amominu.w (generated case list; expected values computed independently)
    .include "../macros.s"

    RVTEST_BEGIN

    TEST 2
    la a0, amo_data
    li a1, 0x0000000000000000
    sw a1, 0(a0)
    li a2, 0x0000000000000001
    amominu.w.rl a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000000
    TEST 3
    la a0, amo_data
    li a1, 0x0000000000000000
    sw a1, 0(a0)
    li a2, 0xffffffff80000000
    amominu.w.aqrl a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000000
    TEST 4
    la a0, amo_data
    li a1, 0x0000000000000001
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amominu.w a3, a2, (a0)
    EXPECT a3, 0x0000000000000001
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000001
    TEST 5
    la a0, amo_data
    li a1, 0x0000000000000001
    sw a1, 0(a0)
    li a2, 0x0000000000000000
    amominu.w.aq a3, a2, (a0)
    EXPECT a3, 0x0000000000000001
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000000
    TEST 6
    la a0, amo_data
    li a1, 0xffffffffffffffff
    sw a1, 0(a0)
    li a2, 0x0000000000000001
    amominu.w.rl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000001
    TEST 7
    la a0, amo_data
    li a1, 0xffffffffffffffff
    sw a1, 0(a0)
    li a2, 0x000000007fffffff
    amominu.w.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x000000007fffffff
    TEST 8
    la a0, amo_data
    li a1, 0x000000007fffffff
    sw a1, 0(a0)
    li a2, 0xffffffff80000000
    amominu.w a3, a2, (a0)
    EXPECT a3, 0x000000007fffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x000000007fffffff
    TEST 9
    la a0, amo_data
    li a1, 0x000000007fffffff
    sw a1, 0(a0)
    li a2, 0x123456789abcdef0
    amominu.w.aq a3, a2, (a0)
    EXPECT a3, 0x000000007fffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x000000007fffffff
    TEST 10
    la a0, amo_data
    li a1, 0x0000000080000000
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amominu.w.rl a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 11
    la a0, amo_data
    li a1, 0x0000000080000000
    sw a1, 0(a0)
    li a2, 0x123456789abcdef0
    amominu.w.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 12
    la a0, amo_data
    li a1, 0xffffffff80000000
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amominu.w a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 13
    la a0, amo_data
    li a1, 0xffffffff80000000
    sw a1, 0(a0)
    li a2, 0xfffffffffffff800
    amominu.w.aq a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 14
    la a0, amo_data
    li a1, 0x7fffffffffffffff
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amominu.w.rl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 15
    la a0, amo_data
    li a1, 0x7fffffffffffffff
    sw a1, 0(a0)
    li a2, 0x0000000000000000
    amominu.w.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000000
    TEST 16
    la a0, amo_data
    li a1, 0x8000000000000000
    sw a1, 0(a0)
    li a2, 0x7fffffffffffffff
    amominu.w a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000000
    TEST 17
    la a0, amo_data
    li a1, 0x8000000000000000
    sw a1, 0(a0)
    li a2, 0x000000007fffffff
    amominu.w.aq a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000000
    TEST 18
    la a0, amo_data
    li a1, 0x123456789abcdef0
    sw a1, 0(a0)
    li a2, 0x0000000000000000
    amominu.w.rl a3, a2, (a0)
    EXPECT a3, 0xffffffff9abcdef0
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000000000000
    TEST 19
    la a0, amo_data
    li a1, 0x123456789abcdef0
    sw a1, 0(a0)
    li a2, 0xffffffff80000000
    amominu.w.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffff9abcdef0
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 20
    la a0, amo_data
    li a1, 0xfffffffffffff800
    sw a1, 0(a0)
    li a2, 0x0000000080000000
    amominu.w a3, a2, (a0)
    EXPECT a3, 0xfffffffffffff800
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 21
    la a0, amo_data
    li a1, 0xfffffffffffff800
    sw a1, 0(a0)
    li a2, 0xffffffff80000000
    amominu.w.aq a3, a2, (a0)
    EXPECT a3, 0xfffffffffffff800
    lwu a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 22
    la a0, amo_data
    li a1, 5
    sw a1, 0(a0)
    li a2, 7
    amominu.w a2, a2, (a0)
    EXPECT a2, 0x0000000000000005

    j pass
    RVTEST_END

    .data
    .align 3
amo_data:
    .dword 0
