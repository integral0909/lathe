# rv64ui: register-immediate ori (generated case list; expected values computed independently)
    .include "../macros.s"

    RVTEST_BEGIN

    TEST_IMM_OP 2, ori, 0xfffffffffffffeef, 0x0000000000000000, -273
    TEST_IMM_OP 3, ori, 0x0000000000000555, 0x0000000000000000, 1365
    TEST_IMM_OP 4, ori, 0xfffffffffffff800, 0x0000000000000000, -2048
    TEST_IMM_OP 5, ori, 0x0000000000000001, 0x0000000000000001, 1
    TEST_IMM_OP 6, ori, 0x00000000000007ff, 0x0000000000000001, 2046
    TEST_IMM_OP 7, ori, 0x00000000000007ff, 0x0000000000000001, 2047
    TEST_IMM_OP 8, ori, 0xffffffffffffffff, 0xffffffffffffffff, -273
    TEST_IMM_OP 9, ori, 0xffffffffffffffff, 0xffffffffffffffff, 1
    TEST_IMM_OP 10, ori, 0xffffffffffffffff, 0xffffffffffffffff, 1365
    TEST_IMM_OP 11, ori, 0x00000000000007fe, 0x0000000000000002, 2046
    TEST_IMM_OP 12, ori, 0xfffffffffffff802, 0x0000000000000002, -2048
    TEST_IMM_OP 13, ori, 0x0000000000000557, 0x0000000000000002, 1365
    TEST_IMM_OP 14, ori, 0x0000000000000003, 0x0000000000000003, 0
    TEST_IMM_OP 15, ori, 0xfffffffffffffeef, 0x0000000000000003, -273
    TEST_IMM_OP 16, ori, 0x00000000000007ff, 0x0000000000000003, 2046
    TEST_IMM_OP 17, ori, 0x0000000000000007, 0x0000000000000007, 0
    TEST_IMM_OP 18, ori, 0x0000000000000557, 0x0000000000000007, 1365
    TEST_IMM_OP 19, ori, 0x00000000000007ff, 0x0000000000000007, 2046
    TEST_IMM_OP 20, ori, 0xffffffffffffffff, 0x0000000000007fff, -1
    TEST_IMM_OP 21, ori, 0x0000000000007fff, 0x0000000000007fff, 1
    TEST_IMM_OP 22, ori, 0x0000000000007fff, 0x0000000000007fff, 0
    TEST_IMM_OP 23, ori, 0xffffffffffff8555, 0xffffffffffff8000, 1365
    TEST_IMM_OP 24, ori, 0xfffffffffffff800, 0xffffffffffff8000, -2048
    TEST_IMM_OP 25, ori, 0xffffffffffff8000, 0xffffffffffff8000, 0
    TEST_IMM_OP 26, ori, 0x000000007fffffff, 0x000000007fffffff, 1
    TEST_IMM_OP 27, ori, 0x000000007fffffff, 0x000000007fffffff, 2047
    TEST_IMM_OP 28, ori, 0x000000007fffffff, 0x000000007fffffff, 15
    TEST_IMM_OP 29, ori, 0xffffffff80000555, 0xffffffff80000000, 1365
    TEST_IMM_OP 30, ori, 0xffffffff800007ff, 0xffffffff80000000, 2047
    TEST_IMM_OP 31, ori, 0xfffffffffffffeef, 0xffffffff80000000, -273
    TEST_IMM_OP 32, ori, 0xfffffffffffffeef, 0x0000000080000000, -273
    TEST_IMM_OP 33, ori, 0x0000000080000000, 0x0000000080000000, 0
    TEST_IMM_OP 34, ori, 0x0000000080000555, 0x0000000080000000, 1365
    TEST_IMM_OP 35, ori, 0x00000000ffffffff, 0x00000000ffffffff, 2047
    TEST_IMM_OP 36, ori, 0x00000000ffffffff, 0x00000000ffffffff, 2046
    TEST_IMM_OP 37, ori, 0x00000000ffffffff, 0x00000000ffffffff, 1365
    TEST_IMM_OP 38, ori, 0x7fffffffffffffff, 0x7fffffffffffffff, 15
    TEST_IMM_OP 39, ori, 0x7fffffffffffffff, 0x7fffffffffffffff, 2046
    TEST_IMM_OP 40, ori, 0xffffffffffffffff, 0x7fffffffffffffff, -1
    TEST_IMM_OP 41, ori, 0x80000000000007ff, 0x8000000000000000, 2047
    TEST_IMM_OP 42, ori, 0xfffffffffffff800, 0x8000000000000000, -2048
    TEST_IMM_OP 43, ori, 0x8000000000000555, 0x8000000000000000, 1365
    TEST_IMM_OP 44, ori, 0x123456789abcdffe, 0x123456789abcdef0, 2046
    TEST_IMM_OP 45, ori, 0x123456789abcdef1, 0x123456789abcdef0, 1
    TEST_IMM_OP 46, ori, 0x123456789abcdeff, 0x123456789abcdef0, 15
    TEST_IMM_OP 47, ori, 0xffffffffdb975775, 0xffffffffdb975320, 1365
    TEST_IMM_OP 48, ori, 0xffffffffffffffef, 0xffffffffdb975320, -273
    TEST_IMM_OP 49, ori, 0xffffffffdb97532f, 0xffffffffdb975320, 15
    TEST_IMM_OP 50, ori, 0xfffffffffffff8ff, 0x00ff00ff00ff00ff, -2048
    TEST_IMM_OP 51, ori, 0xfffffffffffffeff, 0x00ff00ff00ff00ff, -273
    TEST_IMM_OP 52, ori, 0x00ff00ff00ff00ff, 0x00ff00ff00ff00ff, 15
    TEST_IMM_OP 53, ori, 0x555555555555555f, 0x5555555555555555, 15
    TEST_IMM_OP 54, ori, 0x5555555555555555, 0x5555555555555555, 0
    TEST_IMM_OP 55, ori, 0x55555555555557ff, 0x5555555555555555, 2047
    TEST_IMM_OP 56, ori, 0x544e7de6cbeaa82f, 0x544e7de6cbeaa82f, 1
    TEST_IMM_OP 57, ori, 0x544e7de6cbeaa82f, 0x544e7de6cbeaa82f, 0
    TEST_IMM_OP 58, ori, 0x544e7de6cbeaafff, 0x544e7de6cbeaa82f, 2046
    TEST_IMM_OP 59, ori, 0xfffffffffffffee9, 0x97206f2f7c970ee9, -2048
    TEST_IMM_OP 60, ori, 0x97206f2f7c970fff, 0x97206f2f7c970ee9, 2047
    TEST_IMM_OP 61, ori, 0x97206f2f7c970ee9, 0x97206f2f7c970ee9, 1
    TEST_IMM_OP 62, ori, 0x65ee431a1b8775df, 0x65ee431a1b87749a, 1365
    TEST_IMM_OP 63, ori, 0xfffffffffffffeff, 0x65ee431a1b87749a, -273
    TEST_IMM_OP 64, ori, 0x65ee431a1b87749f, 0x65ee431a1b87749a, 15
    TEST_IMM_OP 65, ori, 0x4a95039be14f3fc9, 0x4a95039be14f3fc8, 1
    TEST_IMM_OP 66, ori, 0x4a95039be14f3ffe, 0x4a95039be14f3fc8, 2046
    TEST_IMM_OP 67, ori, 0xffffffffffffffc8, 0x4a95039be14f3fc8, -2048
    TEST_IMM_OP 68, ori, 0xbd1e4a20f11457fe, 0xbd1e4a20f1145648, 2046
    TEST_IMM_OP 69, ori, 0xfffffffffffffeef, 0xbd1e4a20f1145648, -273
    TEST_IMM_OP 70, ori, 0xfffffffffffffe48, 0xbd1e4a20f1145648, -2048
    TEST_IMM_OP 71, ori, 0x82edf621d155c6ef, 0x82edf621d155c6e2, 15
    TEST_IMM_OP 72, ori, 0xfffffffffffffee2, 0x82edf621d155c6e2, -2048
    TEST_IMM_OP 73, ori, 0x82edf621d155c6e3, 0x82edf621d155c6e2, 1
    TEST_IMM_OP 74, ori, 0x92d6a850471c27fe, 0x92d6a850471c24b0, 2046
    TEST_IMM_OP 75, ori, 0x92d6a850471c24bf, 0x92d6a850471c24b0, 15
    TEST_IMM_OP 76, ori, 0xffffffffffffffff, 0x92d6a850471c24b0, -1
    TEST_IMM_OP 77, ori, 0xfffffffffffffeff, 0x306a260b402b7256, -273
    TEST_IMM_OP 78, ori, 0x306a260b402b725f, 0x306a260b402b7256, 15
    TEST_IMM_OP 79, ori, 0x306a260b402b7757, 0x306a260b402b7256, 1365
    TEST_IMM_SRC1_EQ_DEST 80, ori, 0x00000000ff00ff07, 0x00000000ff00ff00, 7
    TEST 81
    li x1, 0x00000000ff00ff00
    ori x0, x1, 7
    bnez x0, fail

    j pass
    RVTEST_END
