# vm: U-mode under Sv39, the U bit, SUM, and MPRV.
    .include "../macros.s"
    .include "vm.inc"
    RVTEST_BEGIN
    VM_SETUP

    # Prepare a user page with code that loads from a user data page,
    # stores the result, then ecalls.
    la      t0, page_a
    la      t1, user_code
    la      t2, user_code_end
1:  lw      t3, 0(t1)
    sw      t3, 0(t0)
    addi    t0, t0, 4
    addi    t1, t1, 4
    bltu    t1, t2, 1b
    fence.i
    MAP_PAGE 0, page_a, PTE_V | PTE_R | PTE_X | PTE_U | PTE_A
    MAP_PAGE 1, page_b, PTE_V | PTE_R | PTE_W | PTE_U | PTE_A | PTE_D
    MAP_PAGE 2, page_c, PTE_V | PTE_R | PTE_W | PTE_A | PTE_D
    sfence.vma

    TEST 2
    # MPRV: M-mode loads through the S-mode translation.
    la      t0, page_c
    li      t1, 0x77
    sd      t1, 0(t0)
    li      t0, (1 << 17) | (1 << 11)
    li      t1, 3 << 11
    csrc    mstatus, t1
    csrs    mstatus, t0
    li      a0, VBASE + 0x2000
    ld      a1, 0(a0)
    li      t0, 1 << 17
    csrc    mstatus, t0
    EXPECT  a1, 0x77

    ENTER_S
    li      s11, 0

    TEST 3
    # S-mode cannot read a U page without SUM.
    li      a0, VBASE + 0x1000
    ld      a1, 0(a0)
    EXPECT_FAULT 13, VBASE + 0x1000
    li      t0, 1 << 18
    csrs    sstatus, t0
    li      a1, 40
    sd      a1, 0(a0)
    EXPECT_NO_FAULT
    # S-mode can never execute a U page, even with SUM.
    li      t0, VBASE
    la      ra, 2f
    jalr    ra, 0(t0)
2:  EXPECT_FAULT 12, VBASE
    li      t0, 1 << 18
    csrc    sstatus, t0

    TEST 4
    # Run the user code in U-mode.
    li      t0, 1 << 8
    csrc    sstatus, t0
    li      t0, VBASE
    csrw    sepc, t0
    li      a0, VBASE + 0x1000
    la      s8, 4f
    sret
    # m_trap returns here in S-mode after the user's ecall.
4:
    EXPECT  a2, 42
    li      t0, 1 << 18
    csrs    sstatus, t0
    li      a0, VBASE + 0x1000
    ld      a3, 8(a0)
    EXPECT  a3, 42

    TEST 5
    # U-mode cannot touch S pages.
    li      t0, 1 << 8
    csrc    sstatus, t0
    la      t0, 3f
    li      t1, VBASE
    la      t2, user_code
    sub     t0, t0, t2
    add     t0, t0, t1
    csrw    sepc, t0
    li      a0, VBASE + 0x2000
    la      s8, 5f
    sret
5:  EXPECT_FAULT 13, VBASE + 0x2000
    j       pass

    # Copied to page_a and run at VBASE.
user_code:
    ld      a2, 0(a0)
    addi    a2, a2, 2
    sd      a2, 8(a0)
    ecall
3:  ld      a2, 0(a0)
    ecall
user_code_end:

    VM_HANDLERS
    RVTEST_END
    VM_TABLES
