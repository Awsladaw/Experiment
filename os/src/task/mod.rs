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

use crate::{loader, sbi};

#[derive(Clone, Copy)]
struct Task {
    sp: usize,
    exited: bool,
}

const EMPTY_TASK: Task = Task { sp: 0, exited: false };

static mut TASKS: [Task; loader::MAX_APP_NUM] = [EMPTY_TASK; loader::MAX_APP_NUM];
static mut TASK_COUNT: usize = 0;
static mut CURRENT: usize = 0;

pub fn run(count: usize) -> ! {
    assert!((1..=loader::MAX_APP_NUM).contains(&count));
    let tasks = (&raw mut TASKS).cast::<Task>();

    for id in 0..count {
        unsafe {
            tasks.add(id).write(Task {
                sp: loader::init_app_context(id),
                exited: false,
            });
        }
    }

    let mut boot_sp = 0;
    unsafe {
        TASK_COUNT = count;
        CURRENT = 0;
        __switch(&mut boot_sp, (*tasks).sp);
    }
    panic!("Returned to the boot task");
}

pub fn current_id() -> usize {
    unsafe { CURRENT }
}

fn schedule(exiting: bool) {
    // This experiment runs the scheduler on one hart.
    let tasks = (&raw mut TASKS).cast::<Task>();
    let (current, count) = unsafe { (CURRENT, TASK_COUNT) };

    if exiting {
        unsafe { (*tasks.add(current)).exited = true; }
    }

    for offset in 1..=count {
        let next = (current + offset) % count;
        if unsafe { (*tasks.add(next)).exited } {
            continue;
        }
        if next != current {
            unsafe {
                CURRENT = next;
                __switch(&raw mut (*tasks.add(current)).sp, (*tasks.add(next)).sp);
            }
        }
        return;
    }

    println!("[kernel] All applications completed!");
    sbi::shutdown();
}

pub fn yield_current() -> isize {
    schedule(false);
    0
}

pub fn exit_current() -> ! {
    schedule(true);
    panic!("An exited task resumed");
}
