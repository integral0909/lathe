# The smallest benchmark: a two-instruction countdown loop. It measures the
# interpreter's per-instruction overhead and little else.
#
#     lathe run examples/loop.s --stats

.ifndef COUNT
    .equ COUNT, 100000000
.endif

    .text
    .globl _start
_start:
    li      t0, COUNT
1:  addi    t0, t0, -1
    bnez    t0, 1b
    li      t0, 0x100000
    li      t1, 0x5555
    sw      t1, 0(t0)
2:  j       2b
