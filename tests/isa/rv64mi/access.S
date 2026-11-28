# rv64mi: access faults and misaligned atomics.
    .include "../macros.s"
    RVTEST_BEGIN

    la      t0, trap
    csrw    mtvec, t0

    TEST 2
    # Load from an address with no device.
    li      s1, 0
    li      a0, 0x40000000
    ld      a1, 0(a0)
    EXPECT  s1, 1
    EXPECT  s2, 5
    EXPECT  s4, 0x40000000
    TEST 3
    li      s1, 0
    li      a0, 0x40000008
    sw      a1, 0(a0)
    EXPECT  s1, 1
    EXPECT  s2, 7
    EXPECT  s4, 0x40000008
    TEST 4
    # Fetch from an address with no memory.
    li      s1, 0
    la      ra, 1f
    li      a0, 0x50000000
    jalr    ra, 0(a0)
1:  EXPECT  s1, 1
    EXPECT  s2, 1
    EXPECT  s4, 0x50000000
    TEST 5
    # Misaligned AMO and SC: store/AMO address misaligned.
    li      s1, 0
    la      a0, data
    addi    a0, a0, 1
    amoadd.w a1, a1, (a0)
    EXPECT  s1, 1
    EXPECT  s2, 6
    bne     s4, a0, fail
    li      s1, 0
    sc.d    a1, a1, (a0)
    EXPECT  s2, 6
    TEST 6
    # Misaligned LR: load address misaligned.
    li      s1, 0
    lr.w    a1, (a0)
    EXPECT  s1, 1
    EXPECT  s2, 4
    TEST 7
    # AMO to a device address: access fault.
    li      s1, 0
    li      a0, 0x10000000
    amoswap.w a1, a1, (a0)
    EXPECT  s2, 7

    j pass

    .align 2
trap:
    li      s1, 1
    csrr    s2, mcause
    csrr    s3, mepc
    csrr    s4, mtval
    li      t0, 1
    bne     s2, t0, 2f
    # Instruction fault: return to ra.
    csrw    mepc, ra
    mret
2:  addi    t0, s3, 4
    csrw    mepc, t0
    mret
    RVTEST_END

    .data
    .align 3
data: .dword 0, 0
