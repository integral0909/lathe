# rv64ui: lb, lh, lw, ld, lbu, lhu, lwu with positive and negative offsets.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST_LD_OP 2, lb, 0xffffffffffffffff, 0, tdat
    TEST_LD_OP 3, lb, 0x0000000000000000, 1, tdat
    TEST_LD_OP 4, lb, 0xfffffffffffffff0, 2, tdat
    TEST_LD_OP 5, lb, 0x000000000000000f, 3, tdat
    TEST_LD_OP 6, lb, 0x0000000000000000, -3, tdat4
    TEST_LD_OP 7, lbu, 0x00000000000000ff, 0, tdat
    TEST_LD_OP 8, lbu, 0x00000000000000f0, 2, tdat
    TEST_LD_OP 9, lbu, 0x000000000000000f, -1, tdat4
    TEST_LD_OP 10, lh, 0x00000000000000ff, 0, tdat_h
    TEST_LD_OP 11, lh, 0xffffffffffffff00, 2, tdat_h
    TEST_LD_OP 12, lh, 0x0000000000000ff0, 4, tdat_h
    TEST_LD_OP 13, lh, 0xfffffffffffff00f, 6, tdat_h
    TEST_LD_OP 14, lh, 0xffffffffffffff00, -6, tdat_h4
    TEST_LD_OP 15, lhu, 0x000000000000ff00, 2, tdat_h
    TEST_LD_OP 16, lhu, 0x000000000000f00f, 6, tdat_h
    TEST_LD_OP 17, lw, 0x0000000000ff00ff, 0, tdat_w
    TEST_LD_OP 18, lw, 0xffffffffff00ff00, 4, tdat_w
    TEST_LD_OP 19, lw, 0x000000000ff00ff0, 8, tdat_w
    TEST_LD_OP 20, lw, 0xfffffffff00ff00f, 12, tdat_w
    TEST_LD_OP 21, lw, 0xffffffffff00ff00, -12, tdat_w4
    TEST_LD_OP 22, lwu, 0x00000000ff00ff00, 4, tdat_w
    TEST_LD_OP 23, lwu, 0x00000000f00ff00f, 12, tdat_w
    TEST_LD_OP 24, ld, 0x00ff00ff00ff00ff, 0, tdat_d
    TEST_LD_OP 25, ld, 0xff00ff00ff00ff00, 8, tdat_d
    TEST_LD_OP 26, ld, 0x0ff00ff00ff00ff0, 16, tdat_d
    TEST_LD_OP 27, ld, 0xf00ff00ff00ff00f, 24, tdat_d
    TEST_LD_OP 28, ld, 0xff00ff00ff00ff00, -24, tdat_d4

    TEST 29
    # load into x0 is discarded, base register reused as destination
    la      x1, tdat_d
    ld      x0, 0(x1)
    bnez    x0, fail
    ld      x1, 8(x1)
    EXPECT  x1, 0xff00ff00ff00ff00
    TEST 30
    # global symbol form: lw rd, symbol
    lw      a0, tdat_w
    EXPECT  a0, 0x0000000000ff00ff
    ld      a1, tdat_d
    EXPECT  a1, 0x00ff00ff00ff00ff

    j pass
    RVTEST_END

    .data
tdat:   .byte 0xff, 0x00, 0xf0, 0x0f
tdat4:
    .align 1
tdat_h: .half 0x00ff, 0xff00, 0x0ff0, 0xf00f
tdat_h4:
    .align 2
tdat_w: .word 0x00ff00ff, 0xff00ff00, 0x0ff00ff0, 0xf00ff00f
tdat_w4:
    .align 3
tdat_d: .dword 0x00ff00ff00ff00ff, 0xff00ff00ff00ff00, 0x0ff00ff00ff00ff0, 0xf00ff00ff00ff00f
tdat_d4:
