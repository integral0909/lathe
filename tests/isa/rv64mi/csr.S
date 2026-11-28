# rv64mi: machine-mode CSRs and the Zicsr instructions.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    # misa: RV64 with I, M, A, C, S, U.
    csrr    a0, misa
    srli    a1, a0, 62
    EXPECT  a1, 2
    li      t0, (1 << 0) | (1 << 2) | (1 << 8) | (1 << 12) | (1 << 18) | (1 << 20)
    and     a1, a0, t0
    bne     a1, t0, fail
    csrr    a0, mhartid
    EXPECT  a0, 0

    TEST 3
    # Read-modify-write forms.
    li      a0, 0x1234
    csrw    mscratch, a0
    li      a1, 0xff
    csrrw   a2, mscratch, a1
    EXPECT  a2, 0x1234
    li      a1, 0xf00
    csrrs   a2, mscratch, a1
    EXPECT  a2, 0xff
    csrr    a2, mscratch
    EXPECT  a2, 0xfff
    li      a1, 0x0f0
    csrrc   a2, mscratch, a1
    csrr    a2, mscratch
    EXPECT  a2, 0xf0f
    csrrwi  a2, mscratch, 5
    EXPECT  a2, 0xf0f
    csrrsi  a2, mscratch, 0x18
    csrr    a2, mscratch
    EXPECT  a2, 0x1d
    csrrci  a2, mscratch, 1
    csrr    a2, mscratch
    EXPECT  a2, 0x1c
    csrsi   mscratch, 2
    csrci   mscratch, 4
    csrr    a2, mscratch
    EXPECT  a2, 0x1a

    TEST 4
    # Counters move forward; mcycle is writable.
    rdcycle a0
    rdinstret a1
    nop
    rdcycle a2
    bleu    a2, a0, fail
    li      a3, 1000000
    csrw    mcycle, a3
    csrr    a4, mcycle
    sub     a4, a4, a3
    li      t0, 10
    bgeu    a4, t0, fail
    rdtime  a5
    csrr    a5, time

    TEST 5
    # mstatus: UXL and SXL read as 2; MPP ignores the reserved value 2.
    csrr    a0, mstatus
    srli    a1, a0, 32
    andi    a1, a1, 0xf
    EXPECT  a1, 0xa
    li      t0, 3 << 11
    csrc    mstatus, t0
    li      t0, 1 << 11
    csrs    mstatus, t0
    li      t0, 3 << 11
    csrc    mstatus, t0
    li      t0, 2 << 11
    csrs    mstatus, t0
    csrr    a0, mstatus
    srli    a0, a0, 11
    andi    a0, a0, 3
    EXPECT  a0, 0

    TEST 6
    # mepc bit 0 is always zero; mtvec keeps only modes 0 and 1.
    li      a0, 0x80000001
    csrw    mepc, a0
    csrr    a1, mepc
    EXPECT  a1, 0x80000000
    csrr    s0, mtvec
    li      a0, 0x80001001
    csrw    mtvec, a0
    csrr    a1, mtvec
    EXPECT  a1, 0x80001001
    li      a0, 0x80002002
    csrw    mtvec, a0
    csrr    a1, mtvec
    EXPECT  a1, 0x80001001
    csrw    mtvec, s0

    TEST 7
    # medeleg cannot delegate ecall from M; mideleg holds only S bits.
    li      a0, -1
    csrw    medeleg, a0
    csrr    a1, medeleg
    srli    a1, a1, 11
    andi    a1, a1, 1
    EXPECT  a1, 0
    csrw    medeleg, zero
    csrw    mideleg, a0
    csrr    a1, mideleg
    EXPECT  a1, 0x222
    csrw    mideleg, zero
    csrw    mie, a0
    csrr    a1, mie
    EXPECT  a1, 0xaaa
    csrw    mie, zero

    TEST 8
    # Writing a read-only CSR is illegal; mtval holds the instruction.
    la      t0, trap
    csrw    mtvec, t0
    li      s1, 0
1:  csrw    mhartid, a0
    EXPECT  s1, 1
    EXPECT  s2, 2
    la      t0, 1b
    bne     s3, t0, fail
    li      t0, 0xf1451073
    bne     s4, t0, fail
    TEST 9
    # An unknown CSR is illegal.
    li      s1, 0
    csrr    a0, 0x7c0
    EXPECT  s1, 1
    EXPECT  s2, 2
    TEST 10
    # Reading a read-only CSR with csrrs x0 is fine.
    csrrs   a0, mhartid, x0
    csrrsi  a0, mvendorid, 0

    j pass

    .align 2
trap:
    li      s1, 1
    csrr    s2, mcause
    csrr    s3, mepc
    csrr    s4, mtval
    addi    s3, s3, 0
    csrr    t0, mepc
    addi    t0, t0, 4
    csrw    mepc, t0
    mret
    RVTEST_END
