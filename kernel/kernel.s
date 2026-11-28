# lathe teaching kernel.
#
# Boots in M-mode, hands the timer to S-mode as a software interrupt,
# turns on Sv39 paging, and runs a few user programs with preemptive
# round-robin scheduling. See docs/internals.md for a walk-through.
#
#     lathe run kernel/kernel.s --disk kernel/disk.img

    .include "defs.inc"
    .include "boot.s"
    .include "console.s"
    .include "vm.s"
    .include "proc.s"
    .include "trap.s"
    .include "virtio.s"

    .text
# kmain(a0 = hart id, a1 = device tree), in S-mode.
kmain:
    la      sp, kstack_top
    mv      s1, a1
    csrw    sscratch, zero
    la      t0, s_trap_entry
    csrw    stvec, t0
    li      t0, 1 << 18             # SUM: the kernel may touch user pages
    csrs    sstatus, t0
    li      t0, 2                   # SSIE: the scheduling tick
    csrs    sie, t0
    la      a0, msg_banner
    call    puts
    # Check the device tree magic in a1.
    lwu     t0, 0(s1)
    li      t1, 0xedfe0dd0          # 0xd00dfeed stored big-endian
    bne     t0, t1, 1f
    la      a0, msg_dtb
    call    puts
1:  call    virtio_init
    call    vm_init
    call    procs_init
    j       schedule

    .include "user.s"

    .section .rodata
msg_banner:     .asciz "lathe teaching kernel\n"
msg_dtb:        .asciz "[kernel] device tree found\n"
msg_paging:     .asciz "[kernel] Sv39 paging enabled\n"
msg_disk1:      .asciz "[kernel] virtio disk: "
msg_disk2:      .asciz " sectors\n"
msg_nodisk:     .asciz "[kernel] no virtio disk\n"
msg_start1:     .asciz "[kernel] starting "
msg_start2:     .asciz " processes\n"
msg_kernel:     .asciz "[kernel] "
msg_pid:        .asciz "pid "
msg_exited:     .asciz " exited with code "
msg_preempted:  .asciz ", preempted "
msg_times:      .asciz " times\n"
msg_killed:     .asciz " killed: "
msg_at:         .asciz " at "
msg_pc:         .asciz ", pc "
msg_done1:      .asciz "[kernel] all processes finished after "
msg_done2:      .asciz " ticks; powering off\n"
msg_panic:      .asciz "[kernel] panic: scause "
msg_sepc:       .asciz " sepc "
msg_stval:      .asciz " stval "
msg_mfatal:     .asciz "[machine] unexpected trap, mcause "
msg_mepc:       .asciz " mepc "
msg_cause_unknown: .asciz "unknown exception"
c0:  .asciz "instruction address misaligned"
c1:  .asciz "instruction access fault"
c2:  .asciz "illegal instruction"
c3:  .asciz "breakpoint"
c4:  .asciz "load address misaligned"
c5:  .asciz "load access fault"
c6:  .asciz "store address misaligned"
c7:  .asciz "store access fault"
c12: .asciz "instruction page fault"
c13: .asciz "load page fault"
c15: .asciz "store page fault"
    .align 3
cause_table:
    .dword c0, c1, c2, c3, c4, c5, c6, c7
    .dword msg_cause_unknown, msg_cause_unknown, msg_cause_unknown, msg_cause_unknown
    .dword c12, c13, msg_cause_unknown, c15

    .data
    .align 3
current:    .dword -1               # index of the process that ran last
nprocs:     .dword 0
ticks:      .dword 0
idle_count: .dword 0
disk_ok:    .dword 0
vq_last_used: .dword 0

    .bss
    .align 12
kernel_root: .space 4096
proc_pages:  .space NPROC * PROC_PAGES
vq_desc:     .space 4096
vq_avail:    .space 4096
vq_used:     .space 4096
disk_buf:    .space 512
    .align 4
vq_req:      .space 16
vq_status:   .space 16
    .align 6
procs:       .space NPROC * PROC_SIZE
m_scratch:   .space 64
    .align 4
             .space 16384
kstack_top:
             .space 4096
mstack_top:
