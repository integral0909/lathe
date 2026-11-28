# Read bytes from the UART and echo them in upper case until Ctrl-D (0x04).
# The UART is polled through its line status register.
#
#     echo hello | lathe run examples/upper.s --stdin

    .equ UART_LSR, 5
    .equ LSR_DATA_READY, 1

    .text
    .globl _start
_start:
    la      sp, stack_top
    li      s0, UART
    li      s1, 0                   # bytes seen
1:  lbu     t0, UART_LSR(s0)
    andi    t0, t0, LSR_DATA_READY
    beqz    t0, 1b
    lbu     a0, 0(s0)
    li      t0, 4
    beq     a0, t0, 3f
    addi    s1, s1, 1
    li      t0, 'a'
    bltu    a0, t0, 2f
    li      t0, 'z'
    bgtu    a0, t0, 2f
    addi    a0, a0, 'A' - 'a'
2:  sb      a0, 0(s0)
    j       1b
3:  la      a0, msg
    call    puts
    mv      a0, s1
    call    putdec
    la      a0, nl
    call    puts
    li      a0, 0
    call    exit

    .include "lib.inc"

    .section .rodata
msg: .asciz "bytes: "
nl:  .asciz "\n"

    .bss
    .align 4
stack: .space 1024
stack_top:
