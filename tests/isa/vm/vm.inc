# Helpers for the Sv39 tests.
#
# Layout: root[0] maps the first GiB (devices) as an S-mode RW gigapage,
# root[2] maps 0x80000000 (RAM) as an S-mode RWX gigapage, and root[1]
# points to a level-1 table whose entry 0 points to the level-0 table
# `pt_l0`, which covers virtual 0x40000000..0x40200000 in 4 KiB pages.
#
# Page faults (12, 13, 15) are delegated to S-mode. The S handler records
# scause in s10, stval in s9, sets s11 = 1 and skips the instruction.

    .equ PTE_V, 1
    .equ PTE_R, 2
    .equ PTE_W, 4
    .equ PTE_X, 8
    .equ PTE_U, 16
    .equ PTE_G, 32
    .equ PTE_A, 64
    .equ PTE_D, 128
    .equ VBASE, 0x40000000

# table[index] = PTE for physical address `phys` with `flags`.
.macro SET_PTE table, index, phys, flags
    la      t0, \table
    la      t1, \phys
    srli    t1, t1, 12
    slli    t1, t1, 10
    ori     t1, t1, \flags
    sd      t1, (\index * 8)(t0)
.endm

# Same, for a constant physical address.
.macro SET_PTE_PA table, index, phys, flags
    la      t0, \table
    li      t1, \phys
    srli    t1, t1, 12
    slli    t1, t1, 10
    ori     t1, t1, \flags
    sd      t1, (\index * 8)(t0)
.endm

# Map virtual page VBASE + n * 4096 to `phys`.
.macro MAP_PAGE n, phys, flags
    SET_PTE pt_l0, \n, \phys, \flags
.endm

.macro VM_SETUP
    la      t0, m_trap
    csrw    mtvec, t0
    la      t0, s_trap
    csrw    stvec, t0
    li      t0, (1 << 12) | (1 << 13) | (1 << 15)
    csrw    medeleg, t0
    SET_PTE_PA pt_root, 0, 0, PTE_V | PTE_R | PTE_W | PTE_A | PTE_D | PTE_G
    SET_PTE_PA pt_root, 2, 0x80000000, PTE_V | PTE_R | PTE_W | PTE_X | PTE_A | PTE_D | PTE_G
    SET_PTE pt_root, 1, pt_l1, PTE_V
    SET_PTE pt_l1, 0, pt_l0, PTE_V
    la      t0, pt_root
    srli    t0, t0, 12
    li      t1, 8 << 60
    or      t0, t0, t1
    csrw    satp, t0
    sfence.vma
.endm

# Expect the previous access to have trapped with `cause` and stval `addr`.
.macro EXPECT_FAULT cause, addr
    li      t6, 1
    bne     s11, t6, fail
    li      t6, \cause
    bne     s10, t6, fail
    li      t6, \addr
    bne     s9, t6, fail
    li      s11, 0
.endm

.macro EXPECT_NO_FAULT
    bnez    s11, fail
.endm

# Trap handlers and page tables; place after the test code.
.macro VM_HANDLERS
    .align 2
s_trap:
    csrr    s10, scause
    csrr    s9, stval
    li      s11, 1
    # Instruction faults return to ra; others skip the instruction.
    li      t6, 12
    bne     s10, t6, 1f
    csrw    sepc, ra
    sret
1:  csrr    t6, sepc
    addi    t6, t6, 4
    csrw    sepc, t6
    sret

    # ecall from S: return to S-mode after the ecall. ecall from U: return
    # to S-mode at the address in s8. Anything else is a failure.
    .align 2
m_trap:
    csrr    t6, mcause
    addi    t6, t6, -8
    li      t5, 2
    bgeu    t6, t5, __unexpected_trap
    csrr    t5, mepc
    addi    t5, t5, 4
    bnez    t6, 2f
    mv      t5, s8
2:  csrw    mepc, t5
    li      t6, 3 << 11
    csrc    mstatus, t6
    li      t6, 1 << 11
    csrs    mstatus, t6
    mret
.endm

.macro VM_TABLES
    .bss
    .align 12
pt_root: .space 4096
pt_l1:   .space 4096
pt_l0:   .space 4096
page_a:  .space 4096
page_b:  .space 4096
page_c:  .space 4096
.endm
