# The user programs. Each one starts on its own page and is mapped at
# USER_BASE in its own address space with read and execute permission
# only; its stack is a separate page below USER_STACK_TOP.

    .include "user.inc"

    .text
# ---------------------------------------------------------------------
# hello: getpid, write and sleep.
    .balign 4096
prog_hello:
    la      a0, hello_msg1
    call    hello_puts
    SYSCALL SYS_GETPID
    call    hello_putdec
    la      a0, hello_nl
    call    hello_puts
    li      s0, 1
1:  la      a0, hello_msg2
    call    hello_puts
    mv      a0, s0
    call    hello_putdec
    la      a0, hello_nl
    call    hello_puts
    li      a0, 2
    SYSCALL SYS_SLEEP
    addi    s0, s0, 1
    li      t0, 4
    blt     s0, t0, 1b
    la      a0, hello_msg3
    call    hello_puts
    SYSCALL SYS_UPTIME
    li      t0, 6
    bltu    a0, t0, 2f              # three sleeps of two ticks each
    li      a0, 0
    call    hello_exit
2:  li      a0, 1
    call    hello_exit
    USER_LIB hello
hello_msg1: .asciz "hello: I am pid "
hello_msg2: .asciz "hello: sleeping, round "
hello_msg3: .asciz "hello: done\n"
hello_nl:   .asciz "\n"
    .balign 4096
prog_hello_end:

# ---------------------------------------------------------------------
# spin-a and spin-b: compute-bound loops that never yield. Their output
# interleaves only because the timer preempts them.
.macro SPIN_PROG p, label, rounds
    .balign 4096
prog_\p:
    li      s0, 1
1:  li      t0, 25000
2:  addi    t0, t0, -1
    bnez    t0, 2b
    la      a0, \p\()_msg
    call    \p\()_puts
    mv      a0, s0
    call    \p\()_putdec
    la      a0, \p\()_nl
    call    \p\()_puts
    addi    s0, s0, 1
    li      t0, \rounds
    ble     s0, t0, 1b
    li      a0, \rounds
    call    \p\()_exit
    USER_LIB \p
\p\()_msg: .asciz "\label: finished round "
\p\()_nl:  .asciz "\n"
    .balign 4096
prog_\p\()_end:
.endm

    SPIN_PROG spina, spin-a, 3
    SPIN_PROG spinb, spin-b, 3

# ---------------------------------------------------------------------
# disk: read two sectors through the kernel and print their first lines.
    .balign 4096
prog_disk:
    addi    sp, sp, -512
    li      s0, 0
1:  mv      a0, s0
    mv      a1, sp
    SYSCALL SYS_READ
    bnez    a0, 3f
    la      a0, disk_msg1
    call    disk_puts
    mv      a0, s0
    call    disk_putdec
    la      a0, disk_msg2
    call    disk_puts
    # Length of the first line, including the newline.
    mv      t0, sp
    addi    t2, sp, 511
2:  lbu     t1, 0(t0)
    addi    t0, t0, 1
    li      t3, '\n'
    beq     t1, t3, 4f
    bltu    t0, t2, 2b
4:  mv      a0, sp
    sub     a1, t0, sp
    SYSCALL SYS_WRITE
    addi    s0, s0, 1
    li      t0, 2
    blt     s0, t0, 1b
    # A buffer outside user memory is refused.
    li      a0, 0
    li      a1, 0x80000000
    SYSCALL SYS_READ
    bgez    a0, 3f
    la      a0, disk_msg3
    call    disk_puts
    li      a0, 0
    call    disk_exit
3:  la      a0, disk_fail
    call    disk_puts
    li      a0, 1
    call    disk_exit
    USER_LIB disk
disk_msg1: .asciz "disk: sector "
disk_msg2: .asciz ": "
disk_msg3: .asciz "disk: read into kernel memory was refused\n"
disk_fail: .asciz "disk: read failed\n"
    .balign 4096
prog_disk_end:

# ---------------------------------------------------------------------
# fault: touch kernel memory from U-mode and get killed.
    .balign 4096
prog_fault:
    la      a0, fault_msg1
    call    fault_puts
    li      t0, 0x80000000
    ld      t1, 0(t0)
    la      a0, fault_msg2
    call    fault_puts
    li      a0, 1
    call    fault_exit
    USER_LIB fault
fault_msg1: .asciz "fault: reading kernel memory at 0x80000000\n"
fault_msg2: .asciz "fault: the read succeeded, which is wrong\n"
    .balign 4096
prog_fault_end:

    .section .rodata
    .align 3
# Program table: name, first page, end. A zero name ends the table.
programs:
    .dword name_hello, prog_hello, prog_hello_end
    .dword name_spina, prog_spina, prog_spina_end
    .dword name_spinb, prog_spinb, prog_spinb_end
    .dword name_disk, prog_disk, prog_disk_end
    .dword name_fault, prog_fault, prog_fault_end
    .dword 0, 0, 0
name_hello: .asciz "hello"
name_spina: .asciz "spin-a"
name_spinb: .asciz "spin-b"
name_disk:  .asciz "disk"
name_fault: .asciz "fault"
