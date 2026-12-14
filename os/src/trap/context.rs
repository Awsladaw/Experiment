use core::arch::asm;

#[repr(C)]
pub struct TrapContext {
    pub x: [usize; 32],
    pub sstatus: usize,
    pub sepc: usize,
}

impl TrapContext {
    pub fn app_init_context(entry: usize, user_sp: usize) -> Self {
        let mut sstatus: usize;
        unsafe {
            asm!("csrr {}, sstatus", out(reg) sstatus);
        }

        // SPP = 0 让 sret 进入用户态。
        sstatus &= !(1 << 8);

        let mut x = [0; 32];
        x[2] = user_sp;

        Self { x, sstatus, sepc: entry }
    }
}

#[repr(C)]
pub struct PagedTrapContext {
    pub user: TrapContext,
    pub kernel_satp: usize,
    pub kernel_sp: usize,
    pub handler: usize,
}

const _: () = {
    assert!(core::mem::offset_of!(TrapContext, sstatus) == 256);
    assert!(core::mem::offset_of!(TrapContext, sepc) == 264);
    assert!(core::mem::offset_of!(PagedTrapContext, kernel_satp) == 272);
    assert!(core::mem::offset_of!(PagedTrapContext, kernel_sp) == 280);
    assert!(core::mem::offset_of!(PagedTrapContext, handler) == 288);
};
