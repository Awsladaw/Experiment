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
