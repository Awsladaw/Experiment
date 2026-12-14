use alloc::{boxed::Box, vec::Vec};
use core::{arch::asm, slice};

use crate::config::{PAGE_SIZE, TRAP_CONTEXT};
use crate::loader;
use crate::mm::{KERNEL_SPACE, MemorySet, PTEFlags, PhysAddr, VirtAddr};
use crate::sync::UPSafeCell;

use super::{
    PagedTrapContext, TrapContext, __paged_alltraps, __paged_restore,
    SUPERVISOR_TIMER, enable_timer_interrupt, trampoline_va,
};

#[repr(align(16))]
struct KernelStack([u8; 2 * PAGE_SIZE]);

struct Task {
    space: MemorySet,
    _kernel_stack: Box<KernelStack>,
    exited: bool,
    timer_seen: bool,
}

struct Scheduler {
    tasks: Vec<Task>,
    current: usize,
    failed: usize,
}

lazy_static::lazy_static! {
    static ref SCHEDULER: UPSafeCell<Option<Scheduler>> =
        unsafe { UPSafeCell::new(None) };
}

core::arch::global_asm!(
    ".section .text",
    ".balign 4",
    ".global __paged_task_kernel_fault",
    "__paged_task_kernel_fault:",
    "tail {handler}",
    handler = sym kernel_fault,
);

unsafe extern "C" {
    fn __paged_task_kernel_fault();
}

extern "C" fn kernel_fault() -> ! {
    let cause: usize;
    let value: usize;

    unsafe {
        asm!("csrr {}, scause", out(reg) cause);
        asm!("csrr {}, stval", out(reg) value);
    }

    panic!("Kernel trap during paged task execution: cause={:#x}, stval={:#x}", cause, value);
}

fn enter_user(user_satp: usize) -> ! {
    let vector = trampoline_va(__paged_alltraps);
    let restore = trampoline_va(__paged_restore);

    unsafe {
        asm!(
            "fence.i",
            "csrw stvec, {vector}",
            "jr {restore}",
            vector = in(reg) vector,
            restore = in(reg) restore,
            in("a0") TRAP_CONTEXT,
            in("a1") user_satp,
            options(noreturn),
        );
    }
}

fn write_user(space: &MemorySet, fd: usize, addr: usize, len: usize) -> isize {
    if fd != 1 || len > isize::MAX as usize {
        return -1;
    }
    if len == 0 {
        return 0;
    }

    let Some(end) = addr.checked_add(len) else {
        return -1;
    };
    if end > (1usize << 38) {
        return -1;
    }

    let mut bytes = Vec::new();
    let mut cursor = addr;

    while cursor < end {
        let va = VirtAddr::from(cursor);
        let Some(pte) = space.translate(va.floor()) else {
            return -1;
        };
        if !pte.readable() || !pte.flags().contains(PTEFlags::U) {
            return -1;
        }

        let offset = va.page_offset();
        let count = (end - cursor).min(PAGE_SIZE - offset);
        let base: PhysAddr = pte.ppn().into();

        // The app is paused and the kernel identity-maps these frames.
        let chunk = unsafe {
            slice::from_raw_parts((base.0 + offset) as *const u8, count)
        };
        bytes.extend_from_slice(chunk);
        cursor += count;
    }

    let Ok(text) = core::str::from_utf8(&bytes) else {
        return -1;
    };
    print!("{}", text);
    len as isize
}

fn context_ppn(space: &MemorySet) -> crate::mm::PhysPageNum {
    space.translate(VirtAddr::from(TRAP_CONTEXT).floor())
        .expect("Missing Trap context mapping")
        .ppn()
}

extern "C" fn handle_task_trap() -> ! {
    let cause: usize;
    let value: usize;
    unsafe {
        asm!("csrw stvec, {}", in(reg) __paged_task_kernel_fault as *const () as usize);
        asm!("csrr {}, scause", out(reg) cause);
        asm!("csrr {}, stval", out(reg) value);
    }

    let next_token = {
        let mut state = SCHEDULER.exclusive_access();
        let scheduler = state.as_mut().unwrap();
        let current = scheduler.current;
        let task = &mut scheduler.tasks[current];
        let mut first_timer = false;
        let mut failed = false;

        let reschedule = match cause {
            SUPERVISOR_TIMER => {
                crate::timer::set_next_trigger();
                first_timer = !task.timer_seen;
                task.timer_seen = true;
                true
            }
            8 => {
                let cx = unsafe { context_ppn(&task.space).get_mut::<PagedTrapContext>() };
                cx.user.sepc += 4;
                let [a0, a1, a2] = [cx.user.x[10], cx.user.x[11], cx.user.x[12]];
                match cx.user.x[17] {
                    64 => {
                        cx.user.x[10] = write_user(&task.space, a0, a1, a2) as usize;
                        false
                    }
                    93 => {
                        let code = a0 as i32;
                        println!("[kernel] app_{} exited with code {}", current, code);
                        task.exited = true;
                        failed = code != 0;
                        true
                    }
                    124 => {
                        cx.user.x[10] = 0;
                        true
                    }
                    169 => {
                        cx.user.x[10] = crate::timer::get_time_ms();
                        false
                    }
                    _ => {
                        cx.user.x[10] = usize::MAX;
                        false
                    }
                }
            }
            1 | 2 | 5 | 7 | 12 | 13 | 15 => {
                println!(
                    "[kernel] app_{} fault: cause={:#x}, stval={:#x}",
                    current, cause, value
                );
                task.exited = true;
                failed = true;
                true
            }
            _ => panic!("Unsupported user trap: cause={:#x}, stval={:#x}", cause, value),
        };

        if failed {
            scheduler.failed += 1;
        }

        let next = if reschedule {
            let count = scheduler.tasks.len();
            (1..=count)
                .map(|offset| (current + offset) % count)
                .find(|&id| !scheduler.tasks[id].exited)
        } else {
            Some(current)
        };

        match next {
            Some(id) => {
                if first_timer {
                    println!("[kernel] Timer interrupt: app_{} -> app_{}", current, id);
                }
                scheduler.current = id;
                scheduler.tasks[id].space.token()
            }
            None => {
                assert_eq!(scheduler.failed, 0, "One or more applications failed");
                println!("[kernel] All applications completed!");
                crate::sbi::shutdown();
            }
        }
    };

    enter_user(next_token);
}

pub(crate) fn run_paged_tasks() -> ! {
    let count = loader::get_num_app();
    assert!(count > 0);

    let kernel_satp = KERNEL_SPACE.exclusive_access().token();
    let mut tasks = Vec::with_capacity(count);
    println!("[kernel] Starting {} paged applications", count);

    for id in 0..count {
        let (space, user_sp, entry) = MemorySet::from_elf(loader::get_app_data(id));
        let mut kernel_stack = Box::new(KernelStack([0; 2 * PAGE_SIZE]));
        let kernel_sp = kernel_stack.0.as_mut_ptr() as usize + 2 * PAGE_SIZE;
        let mut user = TrapContext::app_init_context(entry, user_sp);
        user.sstatus &= !(1 << 1);
        user.sstatus |= 1 << 5;

        unsafe {
            *context_ppn(&space).get_mut::<PagedTrapContext>() = PagedTrapContext {
                user,
                kernel_satp,
                kernel_sp,
                handler: handle_task_trap as *const () as usize,
            };
        }

        println!("[kernel] app_{} entry={:#x}, satp={:#x}", id, entry, space.token());
        tasks.push(Task {
            space,
            _kernel_stack: kernel_stack,
            exited: false,
            timer_seen: false,
        });
    }

    let first_token = tasks[0].space.token();
    *SCHEDULER.exclusive_access() = Some(Scheduler {
        tasks,
        current: 0,
        failed: 0,
    });

    enable_timer_interrupt();
    crate::timer::set_next_trigger();
    enter_user(first_token);
}
