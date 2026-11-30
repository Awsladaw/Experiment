use core::{arch::asm, ptr};

const APP_BASE: usize = 0x80400000;
const APP_SLOT_SIZE: usize = 0x20000;
const MAX_APP_NUM: usize = 4;

unsafe extern "C" {
    static _num_app: usize;
}

pub fn app_base(id: usize) -> usize {
    APP_BASE + id * APP_SLOT_SIZE
}

pub fn load_apps() {
    let table = &raw const _num_app;
    let count = unsafe { table.read() };
    assert!((1..=MAX_APP_NUM).contains(&count), "Invalid app count");
    println!("[kernel] num_app = {}", count);

    for id in 0..count {
        let (start, end) = unsafe {
            (table.add(id + 1).read(), table.add(id + 2).read())
        };
        let size = end.checked_sub(start).expect("Invalid app range");
        assert!(size > 0 && size <= APP_SLOT_SIZE, "Invalid app size");

        let base = app_base(id);
        unsafe {
            ptr::write_bytes(base as *mut u8, 0, APP_SLOT_SIZE);
            ptr::copy_nonoverlapping(start as *const u8, base as *mut u8, size);
        }
        println!("[kernel] Loaded app_{} at {:#x}, {} bytes", id, base, size);
    }

    unsafe { asm!("fence.i"); }
}
