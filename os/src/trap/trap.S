    .section .text
    .balign 4
    .globl __alltraps
    .globl __restore

    .altmacro
    .macro SAVE_GP n
        sd x\n, (\n * 8)(sp)
    .endm

    .macro LOAD_GP n
        ld x\n, (\n * 8)(sp)
    .endm

__alltraps:
    csrrw sp, sscratch, sp
    addi sp, sp, -272

    sd zero, 0(sp)
    sd ra, 8(sp)
    .set n, 3
    .rept 29
        SAVE_GP %n
        .set n, n + 1
    .endr

    csrr t0, sscratch
    sd t0, 16(sp)
    csrr t0, sstatus
    sd t0, 256(sp)
    csrr t0, sepc
    sd t0, 264(sp)

    mv a0, sp
    call trap_handler

__restore:
    mv sp, a0

    ld t0, 256(sp)
    csrw sstatus, t0
    ld t0, 264(sp)
    csrw sepc, t0
    ld t0, 16(sp)
    csrw sscratch, t0

    ld ra, 8(sp)
    .set n, 3
    .rept 29
        LOAD_GP %n
        .set n, n + 1
    .endr

    addi sp, sp, 272
    csrrw sp, sscratch, sp
    sret
