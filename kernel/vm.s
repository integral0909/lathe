# Page tables.
#
# Every address space has the same two kernel gigapages: virtual
# 0x00000000..0x3fffffff maps the devices (read/write, no U) and
# 0x80000000..0xbfffffff maps RAM (read/write/execute, no U). The third
# gigabyte (0x40000000..) belongs to the user program and is mapped with
# 4 KiB pages through a level-1 and a level-0 table.

    .text
# make_pte(a0 = physical address, a1 = flags) -> a0
make_pte:
    srli    a0, a0, 12
    slli    a0, a0, 10
    or      a0, a0, a1
    ret

# vm_init: build the kernel table and turn on Sv39.
vm_init:
    addi    sp, sp, -16
    sd      ra, 0(sp)
    sd      s0, 8(sp)
    la      s0, kernel_root
    li      a0, 0
    li      a1, PTE_V | PTE_R | PTE_W | PTE_G | PTE_A | PTE_D
    call    make_pte
    sd      a0, 0(s0)
    li      a0, 0x80000000
    li      a1, PTE_V | PTE_R | PTE_W | PTE_X | PTE_G | PTE_A | PTE_D
    call    make_pte
    sd      a0, 16(s0)
    srli    t0, s0, 12
    li      t1, 8 << 60
    or      t0, t0, t1
    csrw    satp, t0
    sfence.vma
    la      a0, msg_paging
    call    puts
    ld      ra, 0(sp)
    ld      s0, 8(sp)
    addi    sp, sp, 16
    ret

# map_user(a0 = proc, a1 = code start, a2 = code end, a3 = page base)
# Fills the four pages at a3 (root, L1, L0, stack) and sets proc->satp.
map_user:
    addi    sp, sp, -64
    sd      ra, 0(sp)
    sd      s0, 8(sp)
    sd      s1, 16(sp)
    sd      s2, 24(sp)
    sd      s3, 32(sp)
    sd      s4, 40(sp)
    mv      s0, a0
    mv      s1, a1
    mv      s2, a2
    mv      s3, a3                  # root
    # Kernel gigapages.
    la      t0, kernel_root
    ld      t1, 0(t0)
    sd      t1, 0(s3)
    ld      t1, 16(t0)
    sd      t1, 16(s3)
    # root[1] -> L1, L1[0] -> L0.
    li      t0, 4096
    add     a0, s3, t0
    li      a1, PTE_V
    call    make_pte
    sd      a0, 8(s3)
    li      t0, 8192
    add     a0, s3, t0
    li      a1, PTE_V
    call    make_pte
    li      t0, 4096
    add     t0, s3, t0
    sd      a0, 0(t0)
    # Code pages: L0[0..] -> [start, end), user read/execute.
    li      t0, 8192
    add     s4, s3, t0              # L0
1:  bgeu    s1, s2, 2f
    mv      a0, s1
    li      a1, PTE_V | PTE_R | PTE_X | PTE_U | PTE_A
    call    make_pte
    sd      a0, 0(s4)
    addi    s4, s4, 8
    li      t0, 4096
    add     s1, s1, t0
    j       1b
    # Stack page: L0[STACK_L0_INDEX] -> page 3, user read/write.
2:  li      t0, 12288
    add     a0, s3, t0
    li      a1, PTE_V | PTE_R | PTE_W | PTE_U | PTE_A | PTE_D
    call    make_pte
    li      t0, 8192 + STACK_L0_INDEX * 8
    add     t0, s3, t0
    sd      a0, 0(t0)
    # satp value for this address space.
    srli    t0, s3, 12
    li      t1, 8 << 60
    or      t0, t0, t1
    sd      t0, P_SATP(s0)
    ld      ra, 0(sp)
    ld      s0, 8(sp)
    ld      s1, 16(sp)
    ld      s2, 24(sp)
    ld      s3, 32(sp)
    ld      s4, 40(sp)
    addi    sp, sp, 64
    ret
