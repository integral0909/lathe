# rv64uc: every compressed instruction, written with explicit c. mnemonics.
    .include "../macros.s"
    RVTEST_BEGIN
    .option rvc

    TEST 2
    # Sizes: c.nop is 2 bytes.
1:  c.nop
2:  la      t0, 1b
    la      t1, 2b
    sub     t0, t1, t0
    EXPECT  t0, 2

    TEST 3
    c.li    a0, -32
    EXPECT  a0, -32
    c.li    a0, 31
    c.addi  a0, -1
    EXPECT  a0, 30
    c.lui   a1, 0x1f
    EXPECT  a1, 0x1f000
    c.lui   a1, 0xfffe0
    EXPECT  a1, 0xfffffffffffe0000

    TEST 4
    li      a0, 0x7fffffff
    c.addiw a0, 1
    EXPECT  a0, 0xffffffff80000000
    li      a0, 0x100000000
    c.addiw a0, 0
    EXPECT  a0, 0

    TEST 5
    mv      s0, sp
    la      sp, stack_top
    c.addi16sp sp, -64
    la      t0, stack_top
    sub     t0, t0, sp
    EXPECT  t0, 64
    c.addi4spn a2, sp, 16
    addi    t0, sp, 16
    bne     a2, t0, fail
    c.addi16sp sp, 64
    TEST 6
    li      a0, 1
    c.slli  a0, 63
    EXPECT  a0, 0x8000000000000000
    mv      s1, a0
    c.srai  s1, 3
    EXPECT  s1, 0xf000000000000000
    c.srli  s1, 60
    EXPECT  s1, 0xf
    c.andi  s1, 6
    EXPECT  s1, 6
    li      s1, -1
    c.andi  s1, -16
    EXPECT  s1, -16

    TEST 7
    li      a1, 5
    c.mv    a0, a1
    EXPECT  a0, 5
    c.add   a0, a1
    EXPECT  a0, 10
    li      s0, 12
    li      s1, 10
    c.sub   s0, s1
    EXPECT  s0, 2
    li      s0, 0xf0
    c.xor   s0, s1
    EXPECT  s0, 0xfa
    c.or    s0, s1
    EXPECT  s0, 0xfa
    c.and   s0, s1
    EXPECT  s0, 0xa
    li      s0, 0x7fffffff
    li      s1, 1
    c.addw  s0, s1
    EXPECT  s0, 0xffffffff80000000
    li      s0, 0
    c.subw  s0, s1
    EXPECT  s0, -1

    TEST 8
    # Loads and stores, register-based and sp-based.
    la      s0, data
    li      s1, 0x1234
    c.sw    s1, 4(s0)
    c.lw    a2, 4(s0)
    EXPECT  a2, 0x1234
    li      s1, -2
    c.sd    s1, 8(s0)
    c.ld    a3, 8(s0)
    EXPECT  a3, -2
    li      a4, 0x80000000
    c.sw    a4, 0(s0)
    c.lw    a5, 0(s0)
    EXPECT  a5, 0xffffffff80000000
    mv      s2, sp
    mv      sp, s0
    li      a0, 77
    c.swsp  a0, 16(sp)
    c.lwsp  a1, 16(sp)
    EXPECT  a1, 77
    li      a0, 0x123456789
    c.sdsp  a0, 24(sp)
    c.ldsp  a1, 24(sp)
    EXPECT  a1, 0x123456789
    mv      sp, s2

    TEST 9
    # Jumps and branches.
    li      a0, 0
    c.j     3f
    c.li    a0, 1
3:  EXPECT  a0, 0
    li      s0, 0
    c.beqz  s0, 4f
    j       fail
4:  c.bnez  s0, fail2
    li      s0, 1
    c.bnez  s0, 5f
    j       fail
5:  la      t0, 6f
    c.jr    t0
    j       fail
6:  la      t0, func
    c.jalr  t0
    EXPECT  a0, 42

    TEST 10
    # Mixing 16- and 32-bit instructions at 2-byte alignment.
    c.li    a0, 1
    addi    a0, a0, 2
    c.addi  a0, 3
    addi    a0, a0, 4
    EXPECT  a0, 10

    TEST 11
    # A 32-bit instruction that straddles a page boundary.
    la      t0, straddle
    jalr    ra, 0(t0)
    EXPECT  a0, 0x555

    TEST 12
    # Automatic compression keeps the meaning.
    li      a0, 3
    addi    a0, a0, 4
    mv      a1, a0
    add     a1, a1, a0
    EXPECT  a1, 14

    j pass
fail2:
    j fail
func:
    li      a0, 42
    c.jr    ra

    .option norvc
    .balign 4096
    .space  4094
straddle:
    li      a0, 0x555
    ret

    RVTEST_END

    .data
    .align 3
data:   .space 64
    .align 4
stack:  .space 256
stack_top:
