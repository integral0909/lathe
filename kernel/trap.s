# Supervisor trap handling: entry and exit, system calls, faults.
#
# While a process runs, sscratch holds its process table entry. Inside the
# kernel sscratch is zero, so a trap that finds zero there came from the
# kernel itself (the idle loop or a kernel bug).

    .text
    .align 2
s_trap_entry:
    csrrw   t6, sscratch, t6
    beqz    t6, kernel_trap
    sd      ra, 8(t6)
    sd      sp, 16(t6)
    sd      gp, 24(t6)
    sd      tp, 32(t6)
    sd      t0, 40(t6)
    sd      t1, 48(t6)
    sd      t2, 56(t6)
    sd      s0, 64(t6)
    sd      s1, 72(t6)
    sd      a0, 80(t6)
    sd      a1, 88(t6)
    sd      a2, 96(t6)
    sd      a3, 104(t6)
    sd      a4, 112(t6)
    sd      a5, 120(t6)
    sd      a6, 128(t6)
    sd      a7, 136(t6)
    sd      s2, 144(t6)
    sd      s3, 152(t6)
    sd      s4, 160(t6)
    sd      s5, 168(t6)
    sd      s6, 176(t6)
    sd      s7, 184(t6)
    sd      s8, 192(t6)
    sd      s9, 200(t6)
    sd      s10, 208(t6)
    sd      s11, 216(t6)
    sd      t3, 224(t6)
    sd      t4, 232(t6)
    sd      t5, 240(t6)
    csrr    t5, sscratch
    sd      t5, 31 * 8(t6)
    csrw    sscratch, zero
    csrr    t5, sepc
    sd      t5, P_PC(t6)
    la      sp, kstack_top
    mv      s0, t6                  # s0 = current process
    csrr    t0, scause
    bltz    t0, user_interrupt
    li      t1, 8
    beq     t0, t1, syscall
    j       user_fault

kernel_trap:
    csrrw   t6, sscratch, t6        # restore t6; sscratch stays zero
    csrr    t0, scause
    li      t1, 0x8000000000000001
    bne     t0, t1, kernel_panic
    # A tick while idle.
    la      sp, kstack_top
    csrci   sip, 2
    call    tick
    j       schedule

user_interrupt:
    li      t1, 0x8000000000000001
    bne     t0, t1, kernel_panic
    csrci   sip, 2
    ld      t0, P_PREEMPT(s0)
    addi    t0, t0, 1
    sd      t0, P_PREEMPT(s0)
    call    tick
    j       schedule

# return_to_user(a0 = process): switch address space and resume it.
return_to_user:
    ld      t0, P_SATP(a0)
    csrw    satp, t0
    sfence.vma
    ld      t0, P_PC(a0)
    csrw    sepc, t0
    li      t0, 1 << 8              # SPP = U
    csrc    sstatus, t0
    li      t0, 1 << 5              # SPIE = 1: interrupts on in U-mode
    csrs    sstatus, t0
    csrw    sscratch, a0
    mv      t6, a0
    ld      ra, 8(t6)
    ld      sp, 16(t6)
    ld      gp, 24(t6)
    ld      tp, 32(t6)
    ld      t0, 40(t6)
    ld      t1, 48(t6)
    ld      t2, 56(t6)
    ld      s0, 64(t6)
    ld      s1, 72(t6)
    ld      a0, 80(t6)
    ld      a1, 88(t6)
    ld      a2, 96(t6)
    ld      a3, 104(t6)
    ld      a4, 112(t6)
    ld      a5, 120(t6)
    ld      a6, 128(t6)
    ld      a7, 136(t6)
    ld      s2, 144(t6)
    ld      s3, 152(t6)
    ld      s4, 160(t6)
    ld      s5, 168(t6)
    ld      s6, 176(t6)
    ld      s7, 184(t6)
    ld      s8, 192(t6)
    ld      s9, 200(t6)
    ld      s10, 208(t6)
    ld      s11, 216(t6)
    ld      t3, 224(t6)
    ld      t4, 232(t6)
    ld      t5, 240(t6)
    ld      t6, 31 * 8(t6)
    sret

syscall:
    ld      t0, P_PC(s0)
    addi    t0, t0, 4               # resume after the ecall
    sd      t0, P_PC(s0)
    ld      a0, 10 * 8(s0)
    ld      a1, 11 * 8(s0)
    ld      a2, 12 * 8(s0)
    ld      a7, 17 * 8(s0)
    li      t0, SYS_WRITE
    beq     a7, t0, sys_write
    li      t0, SYS_EXIT
    beq     a7, t0, sys_exit
    li      t0, SYS_GETPID
    beq     a7, t0, sys_getpid
    li      t0, SYS_YIELD
    beq     a7, t0, sys_yield
    li      t0, SYS_SLEEP
    beq     a7, t0, sys_sleep
    li      t0, SYS_READ
    beq     a7, t0, sys_read
    li      t0, SYS_UPTIME
    beq     a7, t0, sys_uptime
    li      a0, -1
sys_return:
    sd      a0, 10 * 8(s0)
    mv      a0, s0
    j       return_to_user

# check_user(a0 = address, a1 = length) -> a0 = 1 if the range is user memory
check_user:
    li      t0, USER_BASE
    bltu    a0, t0, 1f
    li      t0, 4096
    bgtu    a1, t0, 1f
    add     t1, a0, a1
    bltu    t1, a0, 1f
    li      t0, USER_LIMIT
    bgtu    t1, t0, 1f
    li      a0, 1
    ret
1:  li      a0, 0
    ret

sys_write:
    mv      s1, a0
    mv      s2, a1
    call    check_user
    beqz    a0, sys_fail
    mv      s3, s2
1:  beqz    s3, 2f
    lbu     a0, 0(s1)               # sstatus.SUM lets the kernel read user pages
    call    putc
    addi    s1, s1, 1
    addi    s3, s3, -1
    j       1b
2:  mv      a0, s2
    j       sys_return

sys_fail:
    li      a0, -1
    j       sys_return

sys_getpid:
    ld      a0, P_PID(s0)
    j       sys_return

sys_uptime:
    la      a0, ticks
    ld      a0, 0(a0)
    j       sys_return

sys_yield:
    sd      zero, 10 * 8(s0)
    j       schedule

sys_sleep:
    sd      zero, 10 * 8(s0)
    la      t0, ticks
    ld      t0, 0(t0)
    add     t0, t0, a0
    sd      t0, P_WAKE(s0)
    li      t0, S_SLEEPING
    sd      t0, P_STATE(s0)
    j       schedule

sys_read:
    mv      s1, a0                  # sector
    mv      s2, a1                  # user buffer
    mv      a0, a1
    li      a1, 512
    call    check_user
    beqz    a0, sys_fail
    mv      a0, s1
    la      a1, disk_buf
    call    virtio_read
    bnez    a0, sys_fail
    la      t0, disk_buf
    li      t1, 512
1:  ld      t2, 0(t0)
    sd      t2, 0(s2)
    addi    t0, t0, 8
    addi    s2, s2, 8
    addi    t1, t1, -8
    bnez    t1, 1b
    li      a0, 0
    j       sys_return

sys_exit:
    mv      s1, a0
    li      t0, S_EXITED
    sd      t0, P_STATE(s0)
    la      a0, msg_kernel
    call    puts
    mv      a0, s0
    call    print_proc
    la      a0, msg_exited
    call    puts
    mv      a0, s1
    call    print_dec
    la      a0, msg_preempted
    call    puts
    ld      a0, P_PREEMPT(s0)
    call    print_dec
    la      a0, msg_times
    call    puts
    j       schedule

# A synchronous exception from U-mode other than ecall: kill the process.
user_fault:
    li      t0, S_EXITED
    sd      t0, P_STATE(s0)
    la      a0, msg_kernel
    call    puts
    mv      a0, s0
    call    print_proc
    la      a0, msg_killed
    call    puts
    csrr    a0, scause
    call    cause_name
    call    puts
    la      a0, msg_at
    call    puts
    csrr    a0, stval
    call    print_hex
    la      a0, msg_pc
    call    puts
    ld      a0, P_PC(s0)
    call    print_hex
    li      a0, '\n'
    call    putc
    j       schedule

# cause_name(a0 = scause) -> a0 = string
cause_name:
    li      t0, 16
    bgeu    a0, t0, 1f
    la      t0, cause_table
    slli    a0, a0, 3
    add     t0, t0, a0
    ld      a0, 0(t0)
    ret
1:  la      a0, msg_cause_unknown
    ret

kernel_panic:
    la      sp, kstack_top
    la      a0, msg_panic
    call    puts
    csrr    a0, scause
    call    print_hex
    la      a0, msg_sepc
    call    puts
    csrr    a0, sepc
    call    print_hex
    la      a0, msg_stval
    call    puts
    csrr    a0, stval
    call    print_hex
    li      a0, '\n'
    call    putc
    li      a0, 1
    j       poweroff
