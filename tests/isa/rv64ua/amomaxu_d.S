# rv64ua: amomaxu.d (generated case list; expected values computed independently)
    .include "../macros.s"

    RVTEST_BEGIN

    TEST 2
    la a0, amo_data
    li a1, 0x0000000000000000
    sd a1, 0(a0)
    li a2, 0x8000000000000000
    amomaxu.d.rl a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    ld a4, 0(a0)
    EXPECT a4, 0x8000000000000000
    TEST 3
    la a0, amo_data
    li a1, 0x0000000000000000
    sd a1, 0(a0)
    li a2, 0xffffffffffffffff
    amomaxu.d.aqrl a3, a2, (a0)
    EXPECT a3, 0x0000000000000000
    ld a4, 0(a0)
    EXPECT a4, 0xffffffffffffffff
    TEST 4
    la a0, amo_data
    li a1, 0x0000000000000001
    sd a1, 0(a0)
    li a2, 0x7fffffffffffffff
    amomaxu.d a3, a2, (a0)
    EXPECT a3, 0x0000000000000001
    ld a4, 0(a0)
    EXPECT a4, 0x7fffffffffffffff
    TEST 5
    la a0, amo_data
    li a1, 0x0000000000000001
    sd a1, 0(a0)
    li a2, 0x123456789abcdef0
    amomaxu.d.aq a3, a2, (a0)
    EXPECT a3, 0x0000000000000001
    ld a4, 0(a0)
    EXPECT a4, 0x123456789abcdef0
    TEST 6
    la a0, amo_data
    li a1, 0xffffffffffffffff
    sd a1, 0(a0)
    li a2, 0x0000000000000000
    amomaxu.d.rl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    ld a4, 0(a0)
    EXPECT a4, 0xffffffffffffffff
    TEST 7
    la a0, amo_data
    li a1, 0xffffffffffffffff
    sd a1, 0(a0)
    li a2, 0x8000000000000000
    amomaxu.d.aqrl a3, a2, (a0)
    EXPECT a3, 0xffffffffffffffff
    ld a4, 0(a0)
    EXPECT a4, 0xffffffffffffffff
    TEST 8
    la a0, amo_data
    li a1, 0x000000007fffffff
    sd a1, 0(a0)
    li a2, 0x0000000000000000
    amomaxu.d a3, a2, (a0)
    EXPECT a3, 0x000000007fffffff
    ld a4, 0(a0)
    EXPECT a4, 0x000000007fffffff
    TEST 9
    la a0, amo_data
    li a1, 0x000000007fffffff
    sd a1, 0(a0)
    li a2, 0x7fffffffffffffff
    amomaxu.d.aq a3, a2, (a0)
    EXPECT a3, 0x000000007fffffff
    ld a4, 0(a0)
    EXPECT a4, 0x7fffffffffffffff
    TEST 10
    la a0, amo_data
    li a1, 0x0000000080000000
    sd a1, 0(a0)
    li a2, 0xfffffffffffff800
    amomaxu.d.rl a3, a2, (a0)
    EXPECT a3, 0x0000000080000000
    ld a4, 0(a0)
    EXPECT a4, 0xfffffffffffff800
    TEST 11
    la a0, amo_data
    li a1, 0x0000000080000000
    sd a1, 0(a0)
    li a2, 0x0000000080000000
    amomaxu.d.aqrl a3, a2, (a0)
    EXPECT a3, 0x0000000080000000
    ld a4, 0(a0)
    EXPECT a4, 0x0000000080000000
    TEST 12
    la a0, amo_data
    li a1, 0xffffffff80000000
    sd a1, 0(a0)
    li a2, 0x0000000000000001
    amomaxu.d a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    ld a4, 0(a0)
    EXPECT a4, 0xffffffff80000000
    TEST 13
    la a0, amo_data
    li a1, 0xffffffff80000000
    sd a1, 0(a0)
    li a2, 0xfffffffffffff800
    amomaxu.d.aq a3, a2, (a0)
    EXPECT a3, 0xffffffff80000000
    ld a4, 0(a0)
    EXPECT a4, 0xfffffffffffff800
    TEST 14
    la a0, amo_data
    li a1, 0x7fffffffffffffff
    sd a1, 0(a0)
    li a2, 0x0000000000000000
    amomaxu.d.rl a3, a2, (a0)
    EXPECT a3, 0x7fffffffffffffff
    ld a4, 0(a0)
    EXPECT a4, 0x7fffffffffffffff
    TEST 15
    la a0, amo_data
    li a1, 0x7fffffffffffffff
    sd a1, 0(a0)
    li a2, 0xffffffffffffffff
    amomaxu.d.aqrl a3, a2, (a0)
    EXPECT a3, 0x7fffffffffffffff
    ld a4, 0(a0)
    EXPECT a4, 0xffffffffffffffff
    TEST 16
    la a0, amo_data
    li a1, 0x8000000000000000
    sd a1, 0(a0)
    li a2, 0x7fffffffffffffff
    amomaxu.d a3, a2, (a0)
    EXPECT a3, 0x8000000000000000
    ld a4, 0(a0)
    EXPECT a4, 0x8000000000000000
    TEST 17
    la a0, amo_data
    li a1, 0x8000000000000000
    sd a1, 0(a0)
    li a2, 0x000000007fffffff
    amomaxu.d.aq a3, a2, (a0)
    EXPECT a3, 0x8000000000000000
    ld a4, 0(a0)
    EXPECT a4, 0x8000000000000000
    TEST 18
    la a0, amo_data
    li a1, 0x123456789abcdef0
    sd a1, 0(a0)
    li a2, 0x0000000000000001
    amomaxu.d.rl a3, a2, (a0)
    EXPECT a3, 0x123456789abcdef0
    ld a4, 0(a0)
    EXPECT a4, 0x123456789abcdef0
    TEST 19
    la a0, amo_data
    li a1, 0x123456789abcdef0
    sd a1, 0(a0)
    li a2, 0x0000000000000000
    amomaxu.d.aqrl a3, a2, (a0)
    EXPECT a3, 0x123456789abcdef0
    ld a4, 0(a0)
    EXPECT a4, 0x123456789abcdef0
    TEST 20
    la a0, amo_data
    li a1, 0xfffffffffffff800
    sd a1, 0(a0)
    li a2, 0x0000000000000000
    amomaxu.d a3, a2, (a0)
    EXPECT a3, 0xfffffffffffff800
    ld a4, 0(a0)
    EXPECT a4, 0xfffffffffffff800
    TEST 21
    la a0, amo_data
    li a1, 0xfffffffffffff800
    sd a1, 0(a0)
    li a2, 0xffffffff80000000
    amomaxu.d.aq a3, a2, (a0)
    EXPECT a3, 0xfffffffffffff800
    ld a4, 0(a0)
    EXPECT a4, 0xfffffffffffff800
    TEST 22
    la a0, amo_data
    li a1, 5
    sd a1, 0(a0)
    li a2, 7
    amomaxu.d a2, a2, (a0)
    EXPECT a2, 0x0000000000000005

    j pass
    RVTEST_END

    .data
    .align 3
amo_data:
    .dword 0
