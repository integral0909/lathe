# rv64ui: register-immediate addiw (generated case list; expected values computed independently)
    .include "../macros.s"

    RVTEST_BEGIN

    TEST_IMM_OP 2, addiw, 0x00000000000007ff, 0x0000000000000000, 2047
    TEST_IMM_OP 3, addiw, 0x0000000000000000, 0x0000000000000000, 0
    TEST_IMM_OP 4, addiw, 0x0000000000000001, 0x0000000000000000, 1
    TEST_IMM_OP 5, addiw, 0x0000000000000010, 0x0000000000000001, 15
    TEST_IMM_OP 6, addiw, 0x0000000000000001, 0x0000000000000001, 0
    TEST_IMM_OP 7, addiw, 0xfffffffffffff801, 0x0000000000000001, -2048
    TEST_IMM_OP 8, addiw, 0x000000000000000e, 0xffffffffffffffff, 15
    TEST_IMM_OP 9, addiw, 0x0000000000000554, 0xffffffffffffffff, 1365
    TEST_IMM_OP 10, addiw, 0x0000000000000000, 0xffffffffffffffff, 1
    TEST_IMM_OP 11, addiw, 0x0000000000000011, 0x0000000000000002, 15
    TEST_IMM_OP 12, addiw, 0xfffffffffffff802, 0x0000000000000002, -2048
    TEST_IMM_OP 13, addiw, 0x0000000000000002, 0x0000000000000002, 0
    TEST_IMM_OP 14, addiw, 0x0000000000000004, 0x0000000000000003, 1
    TEST_IMM_OP 15, addiw, 0x0000000000000002, 0x0000000000000003, -1
    TEST_IMM_OP 16, addiw, 0xfffffffffffffef2, 0x0000000000000003, -273
    TEST_IMM_OP 17, addiw, 0x0000000000000008, 0x0000000000000007, 1
    TEST_IMM_OP 18, addiw, 0x0000000000000016, 0x0000000000000007, 15
    TEST_IMM_OP 19, addiw, 0x0000000000000806, 0x0000000000000007, 2047
    TEST_IMM_OP 20, addiw, 0x0000000000007ffe, 0x0000000000007fff, -1
    TEST_IMM_OP 21, addiw, 0x000000000000800e, 0x0000000000007fff, 15
    TEST_IMM_OP 22, addiw, 0x0000000000007fff, 0x0000000000007fff, 0
    TEST_IMM_OP 23, addiw, 0xffffffffffff8555, 0xffffffffffff8000, 1365
    TEST_IMM_OP 24, addiw, 0xffffffffffff8000, 0xffffffffffff8000, 0
    TEST_IMM_OP 25, addiw, 0xffffffffffff800f, 0xffffffffffff8000, 15
    TEST_IMM_OP 26, addiw, 0x000000007ffffffe, 0x000000007fffffff, -1
    TEST_IMM_OP 27, addiw, 0xffffffff80000000, 0x000000007fffffff, 1
    TEST_IMM_OP 28, addiw, 0xffffffff80000554, 0x000000007fffffff, 1365
    TEST_IMM_OP 29, addiw, 0xffffffff80000001, 0xffffffff80000000, 1
    TEST_IMM_OP 30, addiw, 0xffffffff80000000, 0xffffffff80000000, 0
    TEST_IMM_OP 31, addiw, 0xffffffff800007fe, 0xffffffff80000000, 2046
    TEST_IMM_OP 32, addiw, 0x000000007ffffeef, 0x0000000080000000, -273
    TEST_IMM_OP 33, addiw, 0xffffffff80000001, 0x0000000080000000, 1
    TEST_IMM_OP 34, addiw, 0x000000007fffffff, 0x0000000080000000, -1
    TEST_IMM_OP 35, addiw, 0xfffffffffffff7ff, 0x00000000ffffffff, -2048
    TEST_IMM_OP 36, addiw, 0x0000000000000554, 0x00000000ffffffff, 1365
    TEST_IMM_OP 37, addiw, 0x00000000000007fe, 0x00000000ffffffff, 2047
    TEST_IMM_OP 38, addiw, 0xfffffffffffff7ff, 0x7fffffffffffffff, -2048
    TEST_IMM_OP 39, addiw, 0x000000000000000e, 0x7fffffffffffffff, 15
    TEST_IMM_OP 40, addiw, 0x00000000000007fe, 0x7fffffffffffffff, 2047
    TEST_IMM_OP 41, addiw, 0xfffffffffffff800, 0x8000000000000000, -2048
    TEST_IMM_OP 42, addiw, 0xffffffffffffffff, 0x8000000000000000, -1
    TEST_IMM_OP 43, addiw, 0x00000000000007fe, 0x8000000000000000, 2046
    TEST_IMM_OP 44, addiw, 0xffffffff9abce6ef, 0x123456789abcdef0, 2047
    TEST_IMM_OP 45, addiw, 0xffffffff9abcdef1, 0x123456789abcdef0, 1
    TEST_IMM_OP 46, addiw, 0xffffffff9abcdeff, 0x123456789abcdef0, 15
    TEST_IMM_OP 47, addiw, 0xffffffffdb97532f, 0xffffffffdb975320, 15
    TEST_IMM_OP 48, addiw, 0xffffffffdb975b1e, 0xffffffffdb975320, 2046
    TEST_IMM_OP 49, addiw, 0xffffffffdb97520f, 0xffffffffdb975320, -273
    TEST_IMM_OP 50, addiw, 0x0000000000ff010e, 0x00ff00ff00ff00ff, 15
    TEST_IMM_OP 51, addiw, 0x0000000000ff08fe, 0x00ff00ff00ff00ff, 2047
    TEST_IMM_OP 52, addiw, 0x0000000000feffee, 0x00ff00ff00ff00ff, -273
    TEST_IMM_OP 53, addiw, 0x0000000055555556, 0x5555555555555555, 1
    TEST_IMM_OP 54, addiw, 0x0000000055555aaa, 0x5555555555555555, 1365
    TEST_IMM_OP 55, addiw, 0x0000000055555444, 0x5555555555555555, -273
    TEST_IMM_OP 56, addiw, 0x000000005894441d, 0x44db4ccf58944c1d, -2048
    TEST_IMM_OP 57, addiw, 0x000000005894541b, 0x44db4ccf58944c1d, 2046
    TEST_IMM_OP 58, addiw, 0x0000000058945172, 0x44db4ccf58944c1d, 1365
    TEST_IMM_OP 59, addiw, 0x000000000dcc360c, 0x1ea392c30dcc35fd, 15
    TEST_IMM_OP 60, addiw, 0x000000000dcc35fc, 0x1ea392c30dcc35fd, -1
    TEST_IMM_OP 61, addiw, 0x000000000dcc2dfd, 0x1ea392c30dcc35fd, -2048
    TEST_IMM_OP 62, addiw, 0x00000000219ab072, 0x9db8841a219aa873, 2047
    TEST_IMM_OP 63, addiw, 0x00000000219aa874, 0x9db8841a219aa873, 1
    TEST_IMM_OP 64, addiw, 0x00000000219aa882, 0x9db8841a219aa873, 15
    TEST_IMM_OP 65, addiw, 0xffffffff9006cff6, 0x8c1c884e9006cfe7, 15
    TEST_IMM_OP 66, addiw, 0xffffffff9006cfe7, 0x8c1c884e9006cfe7, 0
    TEST_IMM_OP 67, addiw, 0xffffffff9006cfe6, 0x8c1c884e9006cfe7, -1
    TEST_IMM_OP 68, addiw, 0x00000000706f45cf, 0xbdcd843f706f45cf, 0
    TEST_IMM_OP 69, addiw, 0x00000000706f45de, 0xbdcd843f706f45cf, 15
    TEST_IMM_OP 70, addiw, 0x00000000706f45ce, 0xbdcd843f706f45cf, -1
    TEST_IMM_OP 71, addiw, 0xffffffff9fccfdc0, 0x0426a7cf9fcd05c0, -2048
    TEST_IMM_OP 72, addiw, 0xffffffff9fcd0dbe, 0x0426a7cf9fcd05c0, 2046
    TEST_IMM_OP 73, addiw, 0xffffffff9fcd05cf, 0x0426a7cf9fcd05c0, 15
    TEST_IMM_OP 74, addiw, 0x000000006d9152f9, 0x37a0383b6d914afa, 2047
    TEST_IMM_OP 75, addiw, 0x000000006d914afb, 0x37a0383b6d914afa, 1
    TEST_IMM_OP 76, addiw, 0x000000006d914af9, 0x37a0383b6d914afa, -1
    TEST_IMM_OP 77, addiw, 0x000000003fe1a077, 0x71f503e93fe19878, 2047
    TEST_IMM_OP 78, addiw, 0x000000003fe19879, 0x71f503e93fe19878, 1
    TEST_IMM_OP 79, addiw, 0x000000003fe1a076, 0x71f503e93fe19878, 2046
    TEST_IMM_SRC1_EQ_DEST 80, addiw, 0xffffffffff00ff07, 0x00000000ff00ff00, 7
    TEST 81
    li x1, 0x00000000ff00ff00
    addiw x0, x1, 7
    bnez x0, fail

    j pass
    RVTEST_END
