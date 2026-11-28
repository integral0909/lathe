# rv64ui: register-immediate sraiw (generated case list; expected values computed independently)
    .include "../macros.s"

    RVTEST_BEGIN

    TEST_IMM_OP 2, sraiw, 0x0000000000000000, 0x0000000000000000, 31
    TEST_IMM_OP 3, sraiw, 0x0000000000000000, 0x0000000000000000, 0
    TEST_IMM_OP 4, sraiw, 0x0000000000000000, 0x0000000000000000, 1
    TEST_IMM_OP 5, sraiw, 0x0000000000000000, 0x0000000000000001, 1
    TEST_IMM_OP 6, sraiw, 0x0000000000000000, 0x0000000000000001, 20
    TEST_IMM_OP 7, sraiw, 0x0000000000000000, 0x0000000000000001, 31
    TEST_IMM_OP 8, sraiw, 0xffffffffffffffff, 0xffffffffffffffff, 7
    TEST_IMM_OP 9, sraiw, 0xffffffffffffffff, 0xffffffffffffffff, 31
    TEST_IMM_OP 10, sraiw, 0xffffffffffffffff, 0xffffffffffffffff, 14
    TEST_IMM_OP 11, sraiw, 0x0000000000000002, 0x0000000000000002, 0
    TEST_IMM_OP 12, sraiw, 0x0000000000000001, 0x0000000000000002, 1
    TEST_IMM_OP 13, sraiw, 0x0000000000000000, 0x0000000000000002, 20
    TEST_IMM_OP 14, sraiw, 0x0000000000000003, 0x0000000000000003, 0
    TEST_IMM_OP 15, sraiw, 0x0000000000000000, 0x0000000000000003, 7
    TEST_IMM_OP 16, sraiw, 0x0000000000000000, 0x0000000000000003, 20
    TEST_IMM_OP 17, sraiw, 0x0000000000000000, 0x0000000000000007, 14
    TEST_IMM_OP 18, sraiw, 0x0000000000000000, 0x0000000000000007, 7
    TEST_IMM_OP 19, sraiw, 0x0000000000000000, 0x0000000000000007, 20
    TEST_IMM_OP 20, sraiw, 0x0000000000000000, 0x0000000000007fff, 20
    TEST_IMM_OP 21, sraiw, 0x00000000000000ff, 0x0000000000007fff, 7
    TEST_IMM_OP 22, sraiw, 0x0000000000000000, 0x0000000000007fff, 31
    TEST_IMM_OP 23, sraiw, 0xffffffffffffffff, 0xffffffffffff8000, 20
    TEST_IMM_OP 24, sraiw, 0xffffffffffffc000, 0xffffffffffff8000, 1
    TEST_IMM_OP 25, sraiw, 0xffffffffffffffff, 0xffffffffffff8000, 31
    TEST_IMM_OP 26, sraiw, 0x0000000000ffffff, 0x000000007fffffff, 7
    TEST_IMM_OP 27, sraiw, 0x000000003fffffff, 0x000000007fffffff, 1
    TEST_IMM_OP 28, sraiw, 0x000000000001ffff, 0x000000007fffffff, 14
    TEST_IMM_OP 29, sraiw, 0xffffffffff000000, 0xffffffff80000000, 7
    TEST_IMM_OP 30, sraiw, 0xffffffffffffffff, 0xffffffff80000000, 31
    TEST_IMM_OP 31, sraiw, 0xffffffffc0000000, 0xffffffff80000000, 1
    TEST_IMM_OP 32, sraiw, 0xffffffffff000000, 0x0000000080000000, 7
    TEST_IMM_OP 33, sraiw, 0xffffffffffffffff, 0x0000000080000000, 31
    TEST_IMM_OP 34, sraiw, 0xffffffff80000000, 0x0000000080000000, 0
    TEST_IMM_OP 35, sraiw, 0xffffffffffffffff, 0x00000000ffffffff, 7
    TEST_IMM_OP 36, sraiw, 0xffffffffffffffff, 0x00000000ffffffff, 31
    TEST_IMM_OP 37, sraiw, 0xffffffffffffffff, 0x00000000ffffffff, 1
    TEST_IMM_OP 38, sraiw, 0xffffffffffffffff, 0x7fffffffffffffff, 7
    TEST_IMM_OP 39, sraiw, 0xffffffffffffffff, 0x7fffffffffffffff, 20
    TEST_IMM_OP 40, sraiw, 0xffffffffffffffff, 0x7fffffffffffffff, 31
    TEST_IMM_OP 41, sraiw, 0x0000000000000000, 0x8000000000000000, 0
    TEST_IMM_OP 42, sraiw, 0x0000000000000000, 0x8000000000000000, 14
    TEST_IMM_OP 43, sraiw, 0x0000000000000000, 0x8000000000000000, 31
    TEST_IMM_OP 44, sraiw, 0xffffffffff3579bd, 0x123456789abcdef0, 7
    TEST_IMM_OP 45, sraiw, 0xffffffffffffffff, 0x123456789abcdef0, 31
    TEST_IMM_OP 46, sraiw, 0xffffffffcd5e6f78, 0x123456789abcdef0, 1
    TEST_IMM_OP 47, sraiw, 0xffffffffffff6e5d, 0xffffffffdb975320, 14
    TEST_IMM_OP 48, sraiw, 0xffffffffedcba990, 0xffffffffdb975320, 1
    TEST_IMM_OP 49, sraiw, 0xffffffffffffffff, 0xffffffffdb975320, 31
    TEST_IMM_OP 50, sraiw, 0x000000000000000f, 0x00ff00ff00ff00ff, 20
    TEST_IMM_OP 51, sraiw, 0x00000000007f807f, 0x00ff00ff00ff00ff, 1
    TEST_IMM_OP 52, sraiw, 0x000000000001fe01, 0x00ff00ff00ff00ff, 7
    TEST_IMM_OP 53, sraiw, 0x0000000000015555, 0x5555555555555555, 14
    TEST_IMM_OP 54, sraiw, 0x0000000000000000, 0x5555555555555555, 31
    TEST_IMM_OP 55, sraiw, 0x0000000000000555, 0x5555555555555555, 20
    TEST_IMM_OP 56, sraiw, 0x000000000000016b, 0x850d504b16b630e7, 20
    TEST_IMM_OP 57, sraiw, 0x0000000000005ad8, 0x850d504b16b630e7, 14
    TEST_IMM_OP 58, sraiw, 0x0000000000000000, 0x850d504b16b630e7, 31
    TEST_IMM_OP 59, sraiw, 0xffffffffee93b6a4, 0xa1e3a6badd276d48, 1
    TEST_IMM_OP 60, sraiw, 0xffffffffffffffff, 0xa1e3a6badd276d48, 31
    TEST_IMM_OP 61, sraiw, 0xffffffffffba4eda, 0xa1e3a6badd276d48, 7
    TEST_IMM_OP 62, sraiw, 0xffffffffd433bc42, 0x2c78fe83a8677884, 1
    TEST_IMM_OP 63, sraiw, 0xffffffffa8677884, 0x2c78fe83a8677884, 0
    TEST_IMM_OP 64, sraiw, 0xffffffffff50cef1, 0x2c78fe83a8677884, 7
    TEST_IMM_OP 65, sraiw, 0xffffffffd34658cf, 0x75456620d34658cf, 0
    TEST_IMM_OP 66, sraiw, 0xffffffffffffffff, 0x75456620d34658cf, 31
    TEST_IMM_OP 67, sraiw, 0xffffffffffff4d19, 0x75456620d34658cf, 14
    TEST_IMM_OP 68, sraiw, 0x0000000000000428, 0x45e40b67428eb594, 20
    TEST_IMM_OP 69, sraiw, 0x0000000021475aca, 0x45e40b67428eb594, 1
    TEST_IMM_OP 70, sraiw, 0x00000000428eb594, 0x45e40b67428eb594, 0
    TEST_IMM_OP 71, sraiw, 0x0000000000b895df, 0x55d30fe35c4aefc4, 7
    TEST_IMM_OP 72, sraiw, 0x00000000000005c4, 0x55d30fe35c4aefc4, 20
    TEST_IMM_OP 73, sraiw, 0x000000005c4aefc4, 0x55d30fe35c4aefc4, 0
    TEST_IMM_OP 74, sraiw, 0x0000000000262c2e, 0x42d2662413161774, 7
    TEST_IMM_OP 75, sraiw, 0x0000000000000131, 0x42d2662413161774, 20
    TEST_IMM_OP 76, sraiw, 0x0000000000004c58, 0x42d2662413161774, 14
    TEST_IMM_OP 77, sraiw, 0xffffffffaa1d7e89, 0x04a55543aa1d7e89, 0
    TEST_IMM_OP 78, sraiw, 0xfffffffffffffaa1, 0x04a55543aa1d7e89, 20
    TEST_IMM_OP 79, sraiw, 0xffffffffff543afd, 0x04a55543aa1d7e89, 7
    TEST_IMM_SRC1_EQ_DEST 80, sraiw, 0xfffffffffffe01fe, 0x00000000ff00ff00, 7
    TEST 81
    li x1, 0x00000000ff00ff00
    sraiw x0, x1, 7
    bnez x0, fail

    j pass
    RVTEST_END
