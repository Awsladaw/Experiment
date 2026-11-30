#[repr(C, align(16))]
pub struct TaskContext {
    ra: usize,
    saved: [usize; 12],
}

unsafe extern "C" {
    fn __restore();
}

impl TaskContext {
    pub fn first_run() -> Self {
        Self {
            ra: __restore as *const () as usize,
            saved: [0; 12],
        }
    }
}

core::arch::global_asm!(include_str!("switch.S"));

const _: () = assert!(core::mem::size_of::<TaskContext>() == 112);

unsafe extern "C" {
    pub fn __switch(current_sp: *mut usize, next_sp: usize);
}
