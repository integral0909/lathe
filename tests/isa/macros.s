# Shared macros for the instruction tests.
#
# A test program starts with RVTEST_BEGIN and ends with RVTEST_END. Each
# case sets gp to its number; on a mismatch the program jumps to `fail`,
# which powers off with exit code gp. `pass` powers off with code 0.
# An unexpected trap powers off with code 0x1000 + mcause.

    .equ TEST_DEV, 0x100000

.macro RVTEST_BEGIN
    .text
    .globl _start
_start:
    la      t0, __unexpected_trap
    csrw    mtvec, t0
    li      gp, 1
.endm

.macro RVTEST_END
pass:
    li      t0, TEST_DEV
    li      t1, 0x5555
    sw      t1, 0(t0)
1:  j       1b
fail:
    li      t0, TEST_DEV
    li      t1, 0x3333
    slli    t2, gp, 16
    or      t1, t1, t2
    sw      t1, 0(t0)
1:  j       1b
    .align  2
__unexpected_trap:
    csrr    gp, mcause
    addi    gp, gp, 0x7ff
    addi    gp, gp, 0x7ff
    addi    gp, gp, 2
    j       fail
.endm

# Start test case n.
.macro TEST n
    li      gp, \n
.endm

# Fail unless reg == value.
.macro EXPECT reg, value
    li      t6, \value
    bne     \reg, t6, fail
.endm

# rd = op(v1, v2) with registers.
.macro TEST_RR_OP n, inst, res, v1, v2
    li      gp, \n
    li      x1, \v1
    li      x2, \v2
    \inst   x14, x1, x2
    li      x7, \res
    bne     x14, x7, fail
.endm

# Same, with the destination equal to the first source.
.macro TEST_RR_SRC1_EQ_DEST n, inst, res, v1, v2
    li      gp, \n
    li      x1, \v1
    li      x2, \v2
    \inst   x1, x1, x2
    li      x7, \res
    bne     x1, x7, fail
.endm

# Same, with the destination equal to the second source.
.macro TEST_RR_SRC2_EQ_DEST n, inst, res, v1, v2
    li      gp, \n
    li      x1, \v1
    li      x2, \v2
    \inst   x2, x1, x2
    li      x7, \res
    bne     x2, x7, fail
.endm

# Writes to x0 are discarded.
.macro TEST_RR_ZERODEST n, inst, v1, v2
    li      gp, \n
    li      x1, \v1
    li      x2, \v2
    \inst   x0, x1, x2
    bne     x0, zero, fail
.endm

# rd = op(v1, imm).
.macro TEST_IMM_OP n, inst, res, v1, imm
    li      gp, \n
    li      x1, \v1
    \inst   x14, x1, \imm
    li      x7, \res
    bne     x14, x7, fail
.endm

.macro TEST_IMM_SRC1_EQ_DEST n, inst, res, v1, imm
    li      gp, \n
    li      x1, \v1
    \inst   x1, x1, \imm
    li      x7, \res
    bne     x1, x7, fail
.endm

# rd = load(base + offset).
.macro TEST_LD_OP n, inst, res, offset, base
    li      gp, \n
    la      x1, \base
    \inst   x14, \offset(x1)
    li      x7, \res
    bne     x14, x7, fail
.endm

# Store then load back.
.macro TEST_ST_OP n, ld, st, res, offset, base
    li      gp, \n
    la      x1, \base
    li      x2, \res
    \st     x2, \offset(x1)
    \ld     x14, \offset(x1)
    li      x7, \res
    bne     x14, x7, fail
.endm

# The branch must be taken, forwards and backwards.
.macro TEST_BR2_OP_TAKEN n, inst, v1, v2
    li      gp, \n
    li      x1, \v1
    li      x2, \v2
    \inst   x1, x2, 2f
    j       fail
1:  j       3f
2:  \inst   x1, x2, 1b
    j       fail
3:
.endm

# The branch must not be taken.
.macro TEST_BR2_OP_NOTTAKEN n, inst, v1, v2
    li      gp, \n
    li      x1, \v1
    li      x2, \v2
    \inst   x1, x2, 1f
    j       2f
1:  j       fail
2:
.endm

# Drop from M-mode to S-mode and continue at the next instruction.
.macro ENTER_S
    li      t0, 3 << 11
    csrc    mstatus, t0
    li      t0, 1 << 11
    csrs    mstatus, t0
    la      t0, 1f
    csrw    mepc, t0
    mret
1:
.endm

# Drop from M-mode to U-mode and continue at the next instruction.
.macro ENTER_U
    li      t0, 3 << 11
    csrc    mstatus, t0
    la      t0, 1f
    csrw    mepc, t0
    mret
1:
.endm
