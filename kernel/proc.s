# Process table and the round-robin scheduler.

    .text
# procs_init: create one process per entry in the program table.
procs_init:
    addi    sp, sp, -48
    sd      ra, 0(sp)
    sd      s0, 8(sp)
    sd      s1, 16(sp)
    sd      s2, 24(sp)
    sd      s3, 32(sp)
    la      s0, programs            # table cursor
    la      s1, procs               # proc cursor
    la      s2, proc_pages          # page cursor
    li      s3, 0                   # count
1:  ld      t0, 0(s0)               # name; 0 ends the table
    beqz    t0, 2f
    sd      t0, P_NAME(s1)
    addi    t1, s3, 1
    sd      t1, P_PID(s1)
    li      t1, S_RUNNABLE
    sd      t1, P_STATE(s1)
    li      t1, USER_BASE
    sd      t1, P_PC(s1)
    li      t1, USER_STACK_TOP
    sd      t1, P_REGS + 2 * 8(s1)  # sp
    mv      a0, s1
    ld      a1, 8(s0)
    ld      a2, 16(s0)
    mv      a3, s2
    call    map_user
    addi    s0, s0, 24
    addi    s1, s1, PROC_SIZE
    li      t0, PROC_PAGES
    add     s2, s2, t0
    addi    s3, s3, 1
    li      t0, NPROC
    blt     s3, t0, 1b
2:  la      t0, nprocs
    sd      s3, 0(t0)
    la      a0, msg_start1
    call    puts
    mv      a0, s3
    call    print_dec
    la      a0, msg_start2
    call    puts
    ld      ra, 0(sp)
    ld      s0, 8(sp)
    ld      s1, 16(sp)
    ld      s2, 24(sp)
    ld      s3, 32(sp)
    addi    sp, sp, 48
    ret

# tick: count a timer tick and wake sleepers whose time has come.
tick:
    la      t0, ticks
    ld      t1, 0(t0)
    addi    t1, t1, 1
    sd      t1, 0(t0)
    la      t2, procs
    la      t3, nprocs
    ld      t3, 0(t3)
1:  beqz    t3, 2f
    ld      t4, P_STATE(t2)
    li      t5, S_SLEEPING
    bne     t4, t5, 3f
    ld      t4, P_WAKE(t2)
    bltu    t1, t4, 3f
    li      t5, S_RUNNABLE
    sd      t5, P_STATE(t2)
3:  addi    t2, t2, PROC_SIZE
    addi    t3, t3, -1
    j       1b
2:  ret

# schedule: pick the next runnable process after the current one and run
# it. With nothing runnable, wait for an interrupt; with nothing left at
# all, power off. Does not return.
schedule:
    la      sp, kstack_top
    la      t0, current
    ld      t1, 0(t0)               # index of the last process run
    la      t2, nprocs
    ld      t2, 0(t2)
    li      t3, 0                   # tries
1:  bgeu    t3, t2, no_runnable
    addi    t1, t1, 1
    bltu    t1, t2, 2f
    li      t1, 0
2:  li      t4, PROC_SIZE
    mul     t4, t1, t4
    la      a0, procs
    add     a0, a0, t4
    ld      t5, P_STATE(a0)
    li      t6, S_RUNNABLE
    beq     t5, t6, 3f
    addi    t3, t3, 1
    j       1b
3:  sd      t1, 0(t0)
    j       return_to_user

no_runnable:
    # Anyone asleep? Then idle until the next tick.
    la      a0, procs
    li      t3, 0
1:  bgeu    t3, t2, all_done
    ld      t5, P_STATE(a0)
    li      t6, S_SLEEPING
    beq     t5, t6, idle
    addi    a0, a0, PROC_SIZE
    addi    t3, t3, 1
    j       1b

idle:
    la      t0, idle_count
    ld      t1, 0(t0)
    addi    t1, t1, 1
    sd      t1, 0(t0)
    csrw    sscratch, zero
    csrsi   sstatus, 2              # SIE: the tick arrives as a kernel trap
1:  wfi
    j       1b

all_done:
    la      a0, msg_done1
    call    puts
    la      a0, ticks
    ld      a0, 0(a0)
    call    print_dec
    la      a0, msg_done2
    call    puts
    li      a0, 0
    j       poweroff

# print_proc(a0 = proc): "pid N (name)"
print_proc:
    addi    sp, sp, -16
    sd      ra, 0(sp)
    sd      s0, 8(sp)
    mv      s0, a0
    la      a0, msg_pid
    call    puts
    ld      a0, P_PID(s0)
    call    print_dec
    li      a0, ' '
    call    putc
    li      a0, '('
    call    putc
    ld      a0, P_NAME(s0)
    call    puts
    li      a0, ')'
    call    putc
    ld      ra, 0(sp)
    ld      s0, 8(sp)
    addi    sp, sp, 16
    ret
