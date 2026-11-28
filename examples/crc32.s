# Bitwise CRC-32 (IEEE, reflected) of a 64 KiB pseudo-random buffer,
# ROUNDS times. A branch-heavy ALU benchmark.
#
#     lathe run examples/crc32.s --stats

.ifndef LEN
    .equ LEN, 65536
.endif
.ifndef ROUNDS
    .equ ROUNDS, 20
.endif
.ifndef POLY
    .equ POLY, 0xedb88320
.endif

    .text
    .globl _start
_start:
    la      sp, stack_top
    # Fill the buffer with a xorshift sequence.
    la      t0, buf
    li      t1, LEN / 8
    li      t2, 0x9e3779b97f4a7c15
1:  slli    t3, t2, 13
    xor     t2, t2, t3
    srli    t3, t2, 7
    xor     t2, t2, t3
    slli    t3, t2, 17
    xor     t2, t2, t3
    sd      t2, 0(t0)
    addi    t0, t0, 8
    addi    t1, t1, -1
    bnez    t1, 1b

    li      s3, ROUNDS
    li      s5, POLY
round:
    li      s4, 0xffffffff          # crc
    la      t0, buf
    li      t1, LEN
2:  lbu     t2, 0(t0)
    xor     s4, s4, t2
    li      t3, 8
3:  andi    t4, s4, 1
    srli    s4, s4, 1
    beqz    t4, 4f
    xor     s4, s4, s5
4:  addi    t3, t3, -1
    bnez    t3, 3b
    addi    t0, t0, 1
    addi    t1, t1, -1
    bnez    t1, 2b
    not     s4, s4
    slli    s4, s4, 32
    srli    s4, s4, 32
    addi    s3, s3, -1
    bnez    s3, round

    la      a0, msg
    call    puts
    mv      a0, s4
    call    putdec
    la      a0, nl
    call    puts
    li      a0, 0
    call    exit

    .include "lib.inc"

    .section .rodata
msg: .asciz "crc32: "
nl:  .asciz "\n"

    .bss
    .align 4
stack: .space 4096
stack_top:
buf: .space LEN
