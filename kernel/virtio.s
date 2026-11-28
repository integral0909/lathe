# A polled driver for the virtio-mmio (version 2) block device.
#
# One request at a time: header, data buffer and status byte in three
# chained descriptors. lathe completes requests during the notify write,
# but the driver still waits for the used ring like it would on hardware.

    .equ VIO_MAGIC, 0x000
    .equ VIO_VERSION, 0x004
    .equ VIO_DEVICE_ID, 0x008
    .equ VIO_DEV_FEATURES, 0x010
    .equ VIO_DEV_FEATURES_SEL, 0x014
    .equ VIO_DRV_FEATURES, 0x020
    .equ VIO_DRV_FEATURES_SEL, 0x024
    .equ VIO_QUEUE_SEL, 0x030
    .equ VIO_QUEUE_NUM_MAX, 0x034
    .equ VIO_QUEUE_NUM, 0x038
    .equ VIO_QUEUE_READY, 0x044
    .equ VIO_QUEUE_NOTIFY, 0x050
    .equ VIO_INT_STATUS, 0x060
    .equ VIO_INT_ACK, 0x064
    .equ VIO_STATUS, 0x070
    .equ VIO_QUEUE_DESC, 0x080
    .equ VIO_QUEUE_DRIVER, 0x090
    .equ VIO_QUEUE_DEVICE, 0x0a0
    .equ VIO_CAPACITY, 0x100
    .equ VQ_SIZE, 8

    .text
# virtio_init: find and set up the disk; sets disk_ok.
virtio_init:
    addi    sp, sp, -16
    sd      ra, 0(sp)
    sd      s0, 8(sp)
    li      s0, VIRTIO
    lw      t0, VIO_MAGIC(s0)
    li      t1, 0x74726976
    bne     t0, t1, 9f
    lw      t0, VIO_VERSION(s0)
    li      t1, 2
    bne     t0, t1, 9f
    lw      t0, VIO_DEVICE_ID(s0)
    li      t1, 2
    bne     t0, t1, 9f
    sw      zero, VIO_STATUS(s0)    # reset
    li      t0, 1                   # ACKNOWLEDGE
    sw      t0, VIO_STATUS(s0)
    li      t0, 3                   # + DRIVER
    sw      t0, VIO_STATUS(s0)
    li      t0, 1
    sw      t0, VIO_DEV_FEATURES_SEL(s0)
    lw      t1, VIO_DEV_FEATURES(s0)
    andi    t1, t1, 1               # VIRTIO_F_VERSION_1 (bit 32)
    beqz    t1, 9f
    sw      zero, VIO_DRV_FEATURES_SEL(s0)
    sw      zero, VIO_DRV_FEATURES(s0)
    sw      t0, VIO_DRV_FEATURES_SEL(s0)
    sw      t0, VIO_DRV_FEATURES(s0)
    li      t0, 11                  # + FEATURES_OK
    sw      t0, VIO_STATUS(s0)
    lw      t1, VIO_STATUS(s0)
    andi    t1, t1, 8
    beqz    t1, 9f
    sw      zero, VIO_QUEUE_SEL(s0)
    lw      t0, VIO_QUEUE_NUM_MAX(s0)
    li      t1, VQ_SIZE
    bltu    t0, t1, 9f
    sw      t1, VIO_QUEUE_NUM(s0)
    la      t0, vq_desc
    sw      t0, VIO_QUEUE_DESC(s0)
    srli    t0, t0, 32
    sw      t0, VIO_QUEUE_DESC + 4(s0)
    la      t0, vq_avail
    sw      t0, VIO_QUEUE_DRIVER(s0)
    srli    t0, t0, 32
    sw      t0, VIO_QUEUE_DRIVER + 4(s0)
    la      t0, vq_used
    sw      t0, VIO_QUEUE_DEVICE(s0)
    srli    t0, t0, 32
    sw      t0, VIO_QUEUE_DEVICE + 4(s0)
    li      t0, 1
    sw      t0, VIO_QUEUE_READY(s0)
    li      t0, 15                  # + DRIVER_OK
    sw      t0, VIO_STATUS(s0)
    la      t0, disk_ok
    li      t1, 1
    sd      t1, 0(t0)
    la      a0, msg_disk1
    call    puts
    ld      a0, VIO_CAPACITY(s0)
    call    print_dec
    la      a0, msg_disk2
    call    puts
    j       10f
9:  la      a0, msg_nodisk
    call    puts
10: ld      ra, 0(sp)
    ld      s0, 8(sp)
    addi    sp, sp, 16
    ret

# virtio_read(a0 = sector, a1 = physical buffer of 512 bytes) -> a0 = 0 or -1
virtio_read:
    la      t0, disk_ok
    ld      t0, 0(t0)
    beqz    t0, 9f
    # Request header: type 0 (read), reserved, sector.
    la      t2, vq_req
    sw      zero, 0(t2)
    sw      zero, 4(t2)
    sd      a0, 8(t2)
    la      t3, vq_status
    li      t4, 0xff
    sb      t4, 0(t3)
    la      t0, vq_desc
    # desc 0: header, device reads
    sd      t2, 0(t0)
    li      t4, 16
    sw      t4, 8(t0)
    li      t4, 1                   # NEXT
    sh      t4, 12(t0)
    sh      t4, 14(t0)
    # desc 1: data, device writes
    sd      a1, 16(t0)
    li      t4, 512
    sw      t4, 24(t0)
    li      t4, 3                   # NEXT | WRITE
    sh      t4, 28(t0)
    li      t4, 2
    sh      t4, 30(t0)
    # desc 2: status byte, device writes
    sd      t3, 32(t0)
    li      t4, 1
    sw      t4, 40(t0)
    li      t4, 2                   # WRITE
    sh      t4, 44(t0)
    sh      zero, 46(t0)
    # Publish descriptor 0 in the available ring.
    la      t0, vq_avail
    lhu     t1, 2(t0)               # idx
    andi    t2, t1, VQ_SIZE - 1
    slli    t2, t2, 1
    add     t2, t2, t0
    sh      zero, 4(t2)
    fence   w, w
    addi    t1, t1, 1
    sh      t1, 2(t0)
    fence   w, w
    li      t0, VIRTIO
    sw      zero, VIO_QUEUE_NOTIFY(t0)
    # Wait for the used ring to move.
    la      t0, vq_last_used
    lhu     t1, 0(t0)
    la      t2, vq_used
1:  fence   r, r
    lhu     t3, 2(t2)
    beq     t3, t1, 1b
    addi    t1, t1, 1
    sh      t1, 0(t0)
    li      t0, VIRTIO
    lw      t1, VIO_INT_STATUS(t0)
    sw      t1, VIO_INT_ACK(t0)
    la      t3, vq_status
    lbu     t4, 0(t3)
    bnez    t4, 9f
    li      a0, 0
    ret
9:  li      a0, -1
    ret
