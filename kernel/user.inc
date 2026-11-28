# User-side helpers. USER_LIB p defines p_puts, p_putdec and p_exit inside
# a program, so every program carries its own copy and stays
# position-independent.

.macro SYSCALL n
    li      a7, \n
    ecall
.endm

.macro USER_LIB p
# p_puts(a0 = NUL-terminated string)
\p\()_puts:
    mv      t0, a0
1:  lbu     t1, 0(t0)
    beqz    t1, 2f
    addi    t0, t0, 1
    j       1b
2:  sub     a1, t0, a0
    SYSCALL SYS_WRITE
    ret

# p_putdec(a0 = unsigned value)
\p\()_putdec:
    addi    sp, sp, -32
    addi    t3, sp, 32
    li      t2, 10
1:  remu    t4, a0, t2
    addi    t4, t4, '0'
    addi    t3, t3, -1
    sb      t4, 0(t3)
    divu    a0, a0, t2
    bnez    a0, 1b
    mv      a0, t3
    addi    a1, sp, 32
    sub     a1, a1, t3
    SYSCALL SYS_WRITE
    addi    sp, sp, 32
    ret

# p_exit(a0 = code)
\p\()_exit:
    SYSCALL SYS_EXIT
1:  j       1b
.endm
