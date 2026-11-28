# Sieve of Eratosthenes: count the primes below N, ROUNDS times.
# A CPU-bound benchmark: byte loads and stores, branches, no traps.
#
#     lathe run examples/sieve.s --stats
#     lathe run examples/sieve.s -D N=100000 -D ROUNDS=1

.ifndef N
    .equ N, 2000000
.endif
.ifndef ROUNDS
    .equ ROUNDS, 10
.endif

    .text
    .globl _start
_start:
    la      sp, stack_top
    li      s3, ROUNDS
round:
    # Mark every number as a candidate.
    la      s0, flags
    li      t0, N
    li      t1, 1
    mv      t2, s0
1:  sb      t1, 0(t2)
    addi    t2, t2, 1
    addi    t0, t0, -1
    bnez    t0, 1b
    sb      zero, 0(s0)
    sb      zero, 1(s0)
    # Cross out multiples of each prime p with p * p < N.
    li      s1, 2
    li      s2, N
2:  mul     t0, s1, s1
    bgeu    t0, s2, 4f
    add     t1, s0, s1
    lbu     t1, 0(t1)
    beqz    t1, 3f
    add     t2, s0, t0
    add     t3, s0, s2
5:  sb      zero, 0(t2)
    add     t2, t2, s1
    bltu    t2, t3, 5b
3:  addi    s1, s1, 1
    j       2b
    # Count what is left.
4:  li      s4, 0
    mv      t2, s0
    add     t3, s0, s2
6:  lbu     t1, 0(t2)
    add     s4, s4, t1
    addi    t2, t2, 1
    bltu    t2, t3, 6b
    addi    s3, s3, -1
    bnez    s3, round

    la      a0, msg1
    call    puts
    li      a0, N
    call    putdec
    la      a0, msg2
    call    puts
    mv      a0, s4
    call    putdec
    la      a0, nl
    call    puts
    li      a0, 0
    call    exit

    .include "lib.inc"

    .section .rodata
msg1: .asciz "primes below "
msg2: .asciz ": "
nl:   .asciz "\n"

    .bss
    .align 4
stack: .space 4096
stack_top:
flags: .space N
