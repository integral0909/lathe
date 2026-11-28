# Console output on the 16550 UART (polled) and power off.
# These routines are used from both M-mode and S-mode.

    .text
# putc(a0 = byte)
putc:
    li      t0, UART
1:  lbu     t1, UART_LSR(t0)
    andi    t1, t1, 0x20            # transmitter holding register empty
    beqz    t1, 1b
    sb      a0, 0(t0)
    ret

# puts(a0 = NUL-terminated string)
puts:
    addi    sp, sp, -16
    sd      ra, 0(sp)
    sd      s0, 8(sp)
    mv      s0, a0
1:  lbu     a0, 0(s0)
    beqz    a0, 2f
    call    putc
    addi    s0, s0, 1
    j       1b
2:  ld      ra, 0(sp)
    ld      s0, 8(sp)
    addi    sp, sp, 16
    ret

# print_dec(a0 = signed value)
print_dec:
    addi    sp, sp, -48
    sd      ra, 0(sp)
    sd      s0, 8(sp)
    sd      s1, 16(sp)
    mv      s0, a0
    bgez    s0, 1f
    li      a0, '-'
    call    putc
    neg     s0, s0
1:  addi    s1, sp, 48              # digits are built downwards from here
    li      t2, 10
2:  remu    t3, s0, t2
    addi    t3, t3, '0'
    addi    s1, s1, -1
    sb      t3, 0(s1)
    divu    s0, s0, t2
    bnez    s0, 2b
3:  addi    t0, sp, 48
    beq     s1, t0, 4f
    lbu     a0, 0(s1)
    call    putc
    addi    s1, s1, 1
    j       3b
4:  ld      ra, 0(sp)
    ld      s0, 8(sp)
    ld      s1, 16(sp)
    addi    sp, sp, 48
    ret

# print_hex(a0 = value), as 0x... without leading zeros
print_hex:
    addi    sp, sp, -32
    sd      ra, 0(sp)
    sd      s0, 8(sp)
    sd      s1, 16(sp)
    sd      s2, 24(sp)
    mv      s0, a0
    li      a0, '0'
    call    putc
    li      a0, 'x'
    call    putc
    li      s1, 60                  # shift of the current nibble
    li      s2, 0                   # seen a non-zero digit
1:  srl     t0, s0, s1
    andi    t0, t0, 15
    or      s2, s2, t0
    bnez    s2, 2f
    bnez    s1, 4f                  # skip leading zeros, but print the last
2:  la      t1, hex_digits
    add     t1, t1, t0
    lbu     a0, 0(t1)
    call    putc
4:  addi    s1, s1, -4
    bgez    s1, 1b
    ld      ra, 0(sp)
    ld      s0, 8(sp)
    ld      s1, 16(sp)
    ld      s2, 24(sp)
    addi    sp, sp, 32
    ret

# poweroff(a0 = exit code); does not return
poweroff:
    li      t0, TEST_DEV
    bnez    a0, 1f
    li      t1, 0x5555
    sw      t1, 0(t0)
    j       2f
1:  slli    t1, a0, 16
    li      t2, 0x3333
    or      t1, t1, t2
    sw      t1, 0(t0)
2:  wfi
    j       2b

    .section .rodata
hex_digits: .ascii "0123456789abcdef"
