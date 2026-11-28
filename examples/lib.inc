# Small output helpers shared by the examples (M-mode, no paging).
    .equ UART, 0x10000000
    .equ TEST_DEV, 0x100000

# puts(a0 = NUL-terminated string)
puts:
    li      t0, UART
1:  lbu     t1, 0(a0)
    beqz    t1, 2f
    sb      t1, 0(t0)
    addi    a0, a0, 1
    j       1b
2:  ret

# putdec(a0 = unsigned value)
putdec:
    addi    sp, sp, -32
    addi    t2, sp, 32
    li      t3, 10
1:  remu    t4, a0, t3
    addi    t4, t4, '0'
    addi    t2, t2, -1
    sb      t4, 0(t2)
    divu    a0, a0, t3
    bnez    a0, 1b
    li      t0, UART
    addi    t5, sp, 32
2:  lbu     t1, 0(t2)
    sb      t1, 0(t0)
    addi    t2, t2, 1
    bltu    t2, t5, 2b
    addi    sp, sp, 32
    ret

# exit(a0 = code)
exit:
    li      t0, TEST_DEV
    bnez    a0, 1f
    li      t1, 0x5555
    sw      t1, 0(t0)
    j       2f
1:  slli    t1, a0, 16
    li      t2, 0x3333
    or      t1, t1, t2
    sw      t1, 0(t0)
2:  j       2b
