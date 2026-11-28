# rv64ui: self-modifying code, made visible with fence.i.
    .include "../macros.s"
    RVTEST_BEGIN

    TEST 2
    # Run the code once so it is in the decoded-instruction cache.
    li      a0, 0
    call    patch_me
    EXPECT  a0, 100
    # Rewrite "addi a0, a0, 100" into "addi a0, a0, 200".
    la      t0, patch_me
    la      t1, replacement
    lw      t2, 0(t1)
    sw      t2, 0(t0)
    fence.i
    li      a0, 0
    call    patch_me
    EXPECT  a0, 200

    TEST 3
    # Copy a function into data memory and run it there.
    la      t0, copy_src
    la      t1, buffer
    lw      t2, 0(t0)
    sw      t2, 0(t1)
    lw      t2, 4(t0)
    sw      t2, 4(t1)
    fence.i
    li      a0, 5
    jalr    ra, 0(t1)
    EXPECT  a0, 12
    # Change it again in place.
    la      t0, replacement
    lw      t2, 0(t0)
    sw      t2, 0(t1)
    fence.i
    li      a0, 5
    jalr    ra, 0(t1)
    EXPECT  a0, 205

    j pass

patch_me:
    addi    a0, a0, 100
    ret
replacement:
    addi    a0, a0, 200
copy_src:
    addi    a0, a0, 7
    ret
    RVTEST_END

    .data
    .align 2
buffer: .space 16
