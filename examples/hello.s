# Print a message on the UART and power off.
    .equ UART, 0x10000000
    .equ TEST, 0x100000

    .text
    .globl _start
_start:
    la      a0, msg
    li      t0, UART
1:  lbu     t1, 0(a0)
    beqz    t1, 2f
    sb      t1, 0(t0)
    addi    a0, a0, 1
    j       1b
2:  li      t0, TEST
    li      t1, 0x5555          # poweroff, exit code 0
    sw      t1, 0(t0)
3:  j       3b

    .data
msg:
    .asciz  "Hello from lathe!\n"
