# rv64ui: sb, sh, sw, sd; stores do not disturb neighbouring bytes.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST_ST_OP 2, lb, sb, 0xffffffffffffffaa, 0, tdat
    TEST_ST_OP 3, lb, sb, 0x0000000000000000, 1, tdat
    TEST_ST_OP 4, lbu, sb, 0x00000000000000ef, 2, tdat
    TEST_ST_OP 5, lb, sb, 0x000000000000000a, -1, tdat8
    TEST_ST_OP 6, lh, sh, 0x00000000000000aa, 0, tdat
    TEST_ST_OP 7, lh, sh, 0xffffffffffffaa00, 2, tdat
    TEST_ST_OP 8, lhu, sh, 0x000000000000beef, 4, tdat
    TEST_ST_OP 9, lh, sh, 0xffffffffffffa00a, -2, tdat8
    TEST_ST_OP 10, lw, sw, 0x0000000000aa00aa, 0, tdat
    TEST_ST_OP 11, lw, sw, 0xffffffffaa00aa00, 4, tdat
    TEST_ST_OP 12, lwu, sw, 0x00000000deadbeef, 0, tdat
    TEST_ST_OP 13, lw, sw, 0xffffffffa00aa00a, -4, tdat8
    TEST_ST_OP 14, ld, sd, 0x00aa00aa00aa00aa, 0, tdat
    TEST_ST_OP 15, ld, sd, 0xaa00aa00aa00aa00, 8, tdat
    TEST_ST_OP 16, ld, sd, 0xa00aa00aa00aa00a, -8, tdat8

    TEST 17
    # byte lanes
    la      a0, tdat
    li      a1, -1
    sd      a1, 0(a0)
    li      a2, 0x12
    sb      a2, 3(a0)
    ld      a3, 0(a0)
    EXPECT  a3, 0xffffffff12ffffff
    li      a2, 0x3456
    sh      a2, 6(a0)
    ld      a3, 0(a0)
    EXPECT  a3, 0x3456ffff12ffffff
    sw      zero, 0(a0)
    ld      a3, 0(a0)
    EXPECT  a3, 0x3456ffff00000000
    TEST 18
    # store to a symbol through a temporary
    li      a1, 0x55
    sw      a1, tdat, t0
    lw      a2, tdat
    EXPECT  a2, 0x55

    j pass
    RVTEST_END

    .data
    .align 3
tdat:   .dword 0
tdat8:  .dword 0
