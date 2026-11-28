# vm: Sv39 translation, superpages, A/D bits, sfence.vma, and faults.
    .include "../macros.s"
    .include "vm.inc"
    RVTEST_BEGIN
    VM_SETUP
    ENTER_S
    li      s11, 0

    TEST 2
    # Code and data run through the RAM gigapage.
    la      a0, value
    ld      a1, 0(a0)
    EXPECT  a1, 0x1122334455667788

    TEST 3
    # A 4 KiB mapping; writes through it land in the physical page.
    MAP_PAGE 0, page_a, PTE_V | PTE_R | PTE_W | PTE_A | PTE_D
    sfence.vma
    li      a0, VBASE
    li      a1, 0xabcdef
    sd      a1, 8(a0)
    la      a2, page_a
    ld      a3, 8(a2)
    EXPECT  a3, 0xabcdef
    EXPECT_NO_FAULT

    TEST 4
    # Unmapped page: load and store page faults with stval = address.
    li      a0, VBASE + 0x1000
    ld      a1, 16(a0)
    EXPECT_FAULT 13, VBASE + 0x1010
    sd      a1, 24(a0)
    EXPECT_FAULT 15, VBASE + 0x1018

    TEST 5
    # The A bit is set on access, D on write.
    MAP_PAGE 1, page_b, PTE_V | PTE_R | PTE_W
    sfence.vma
    li      a0, VBASE + 0x1000
    ld      a1, 0(a0)
    EXPECT_NO_FAULT
    la      t0, pt_l0
    ld      a2, 8(t0)
    andi    a3, a2, PTE_A
    beqz    a3, fail
    andi    a3, a2, PTE_D
    bnez    a3, fail
    sd      a1, 0(a0)
    ld      a2, 8(t0)
    andi    a3, a2, PTE_D
    beqz    a3, fail

    TEST 6
    # sfence.vma makes a remapping visible.
    la      t0, page_a
    li      t1, 111
    sd      t1, 0(t0)
    la      t0, page_c
    li      t1, 222
    sd      t1, 0(t0)
    li      a0, VBASE
    ld      a1, 0(a0)
    EXPECT  a1, 111
    MAP_PAGE 0, page_c, PTE_V | PTE_R | PTE_W | PTE_A | PTE_D
    sfence.vma
    ld      a1, 0(a0)
    EXPECT  a1, 222
    li      t0, VBASE
    sfence.vma t0
    sfence.vma t0, zero

    TEST 7
    # Read-only page: store faults, load works.
    MAP_PAGE 2, page_a, PTE_V | PTE_R | PTE_A | PTE_D
    sfence.vma
    li      a0, VBASE + 0x2000
    ld      a1, 0(a0)
    EXPECT_NO_FAULT
    sd      a1, 0(a0)
    EXPECT_FAULT 15, VBASE + 0x2000
    # amoadd needs write permission too.
    amoadd.d a1, a1, (a0)
    EXPECT_FAULT 15, VBASE + 0x2000

    TEST 8
    # W without R is reserved: page fault.
    MAP_PAGE 3, page_a, PTE_V | PTE_W | PTE_A | PTE_D
    sfence.vma
    li      a0, VBASE + 0x3000
    ld      a1, 0(a0)
    EXPECT_FAULT 13, VBASE + 0x3000

    TEST 9
    # Execute permission. A page holding "li a0, 5; ret".
    la      t0, page_b
    la      t1, code_src
    lw      t2, 0(t1)
    sw      t2, 0(t0)
    lw      t2, 4(t1)
    sw      t2, 4(t0)
    fence.i
    # page_b is mapped R+W only at VBASE+0x1000: fetching faults.
    li      a0, 0
    li      t0, VBASE + 0x1000
    la      ra, 1f
    jalr    ra, 0(t0)
1:  EXPECT_FAULT 12, VBASE + 0x1000
    MAP_PAGE 4, page_b, PTE_V | PTE_X | PTE_A
    sfence.vma
    li      t0, VBASE + 0x4000
    jalr    ra, 0(t0)
    EXPECT_NO_FAULT
    EXPECT  a0, 5

    TEST 10
    # MXR lets loads read execute-only pages.
    li      a0, VBASE + 0x4000
    lw      a1, 0(a0)
    EXPECT_FAULT 13, VBASE + 0x4000
    li      t0, 1 << 19
    csrs    sstatus, t0
    lw      a1, 0(a0)
    EXPECT_NO_FAULT
    csrc    sstatus, t0

    TEST 11
    # A misaligned megapage (level-1 leaf whose PPN is not 2 MiB aligned).
    SET_PTE pt_l1, 1, page_a, PTE_V | PTE_R | PTE_W | PTE_A | PTE_D
    sfence.vma
    li      a0, VBASE + 0x200000
    ld      a1, 0(a0)
    EXPECT_FAULT 13, VBASE + 0x200000

    TEST 12
    # A properly aligned megapage mapping 0x80200000.
    SET_PTE_PA pt_l1, 1, 0x80200000, PTE_V | PTE_R | PTE_W | PTE_A | PTE_D
    sfence.vma
    li      a0, 0x80200000 + 0x1238
    li      a1, 0x5a5a
    sd      a1, 0(a0)
    li      a0, VBASE + 0x200000 + 0x1238
    ld      a2, 0(a0)
    EXPECT_NO_FAULT
    EXPECT  a2, 0x5a5a

    TEST 13
    # Addresses that are not sign-extended from bit 38 fault.
    li      a0, 0x0000008000000000
    ld      a1, 0(a0)
    EXPECT_FAULT 13, 0x0000008000000000
    li      a0, 0xffffffc000000000
    ld      a1, 0(a0)
    EXPECT_FAULT 13, 0xffffffc000000000

    TEST 14
    # An invalid entry at the root level.
    li      a0, 0xffffffffc0000000
    ld      a1, 0(a0)
    EXPECT_FAULT 13, 0xffffffffc0000000

    TEST 15
    # Misaligned access spanning a mapped and an unmapped page faults on
    # the second page.
    MAP_PAGE 5, page_c, PTE_V | PTE_R | PTE_W | PTE_A | PTE_D
    sfence.vma
    li      a0, VBASE + 0x5ffc
    ld      a1, 0(a0)
    EXPECT_FAULT 13, VBASE + 0x6000

    j pass

code_src:
    li      a0, 5
    ret

    VM_HANDLERS
    RVTEST_END

    .data
    .align 3
value: .dword 0x1122334455667788
    VM_TABLES
