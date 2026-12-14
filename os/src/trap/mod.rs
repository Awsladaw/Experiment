mod context;
mod paged_task;
pub(crate) use paged_task::run_paged_tasks;

use core::arch::{asm, global_asm};

use crate::{loader, task, timer};
use core::sync::atomic::{AtomicUsize, Ordering};

const SUPERVISOR_TIMER: usize = (1usize << (usize::BITS - 1)) | 5;
static TIMER_SEEN: AtomicUsize = AtomicUsize::new(0);

pub fn enable_timer_interrupt() {
    unsafe {
        // Keep interrupts disabled in kernel mode during startup.
        asm!("csrci sstatus, 8");
        // Enable supervisor timer interrupts.
        asm!("csrs sie, {}", in(reg) (1usize << 5));
    }
}

pub use context::TrapContext;

global_asm!(include_str!("trap.S"));

unsafe extern "C" {
    fn __alltraps();
}

pub fn init() {
    let entry = __alltraps as *const () as usize;
    unsafe { asm!("csrw stvec, {}", in(reg) entry); }
    println!("[kernel] Trap entry set to {:#x}", entry);
}

fn syscall(id: usize, args: [usize; 3]) -> isize {
    match id {
        64 => {
            let [fd, addr, len] = args;
            if fd != 1 || !loader::user_buffer_valid(task::current_id(), addr, len) {
                return -1;
            }
            let bytes = unsafe { core::slice::from_raw_parts(addr as *const u8, len) };
            let Ok(text) = core::str::from_utf8(bytes) else {
                return -1;
            };
            print!("{}", text);
            len as isize
        }
        93 => {
            println!("[kernel] Application exited with code {}", args[0] as i32);
            task::exit_current();
        }
        124 => task::yield_current(),
        169 => crate::timer::get_time_ms() as isize,
        _ => -1,
    }
}

#[unsafe(no_mangle)]
extern "C" fn trap_handler(context: *mut TrapContext) {
    let cause: usize;
    let value: usize;
    unsafe {
        asm!("csrr {}, scause", out(reg) cause);
        asm!("csrr {}, stval", out(reg) value);
    }

    match cause {
        SUPERVISOR_TIMER => {
            timer::set_next_trigger();
            let id = task::current_id();
            let bit = 1usize << id;
            if TIMER_SEEN.fetch_or(bit, Ordering::Relaxed) & bit == 0 {
                println!("[kernel] Timer interrupt on app_{}", id);
            }
            task::yield_current();
        }
        8 => {
            let cx = unsafe { &mut *context };
            cx.sepc += 4;
            cx.x[10] = syscall(cx.x[17], [cx.x[10], cx.x[11], cx.x[12]]) as usize;
        }
        2 | 7 | 15 => {
            println!("[kernel] Task fault: cause {:#x}, stval {:#x}", cause, value);
            task::exit_current();
        }
        _ => panic!("Unsupported trap {:#x}, stval = {:#x}", cause, value),
    }
}

use crate::config::{PAGE_SIZE, TRAMPOLINE, TRAP_CONTEXT};
use crate::mm::{KERNEL_SPACE, MapArea, MapPermission, MapType, MemorySet, VirtAddr};
use context::PagedTrapContext;

const TEST_USER_ENTRY: usize = 0x10000;
const TEST_USER_STACK_TOP: usize = 0x12000;

unsafe extern "C" {
    fn strampoline();
    fn __paged_alltraps();
    fn __paged_restore();
}

#[repr(align(16))]
struct PagedTestStack([u8; PAGE_SIZE * 2]);

static mut PAGED_TEST_STACK: PagedTestStack =
    PagedTestStack([0; PAGE_SIZE * 2]);

fn trampoline_va(symbol: unsafe extern "C" fn()) -> usize {
    let offset = symbol as usize - strampoline as *const () as usize;
    assert!(offset < PAGE_SIZE);
    TRAMPOLINE + offset
}

extern "C" fn paged_kernel_trap() -> ! {
    panic!("Unexpected trap in kernel during trampoline test");
}

extern "C" fn paged_test_handler() -> ! {
    let cause: usize;
    let pc: usize;
    let satp: usize;

    unsafe {
        asm!(
            "csrw stvec, {vector}",
            vector = in(reg) paged_kernel_trap as *const () as usize,
        );
        asm!("csrr {}, scause", out(reg) cause);
        asm!("csrr {}, sepc", out(reg) pc);
        asm!("csrr {}, satp", out(reg) satp);
    }

    assert_eq!(cause, 8);
    assert_eq!(pc, TEST_USER_ENTRY);
    assert_eq!(satp, KERNEL_SPACE.exclusive_access().token());

    println!("[kernel] User ecall received: scause={}, sepc={:#x}", cause, pc);
    println!("[kernel] Kernel page table restored: satp={:#x}", satp);
    println!("trampoline_test passed!");
    crate::sbi::shutdown();
}

pub fn run_trampoline_test() -> ! {
    let mut user = MemorySet::new_bare();
    user.map_trampoline();

    // A single RV64 ecall instruction.
    let code = 0x0000_0073u32.to_le_bytes();
    user.push(
        MapArea::new(
            TEST_USER_ENTRY.into(),
            (TEST_USER_ENTRY + PAGE_SIZE).into(),
            MapType::Framed,
            MapPermission::R | MapPermission::X | MapPermission::U,
        ),
        Some(&code),
    );
    user.insert_framed_area(
        (TEST_USER_STACK_TOP - PAGE_SIZE).into(),
        TEST_USER_STACK_TOP.into(),
        MapPermission::R | MapPermission::W | MapPermission::U,
    );
    user.insert_framed_area(
        TRAP_CONTEXT.into(),
        TRAMPOLINE.into(),
        MapPermission::R | MapPermission::W,
    );

    let kernel_satp = KERNEL_SPACE.exclusive_access().token();
    let kernel_sp =
        (&raw mut PAGED_TEST_STACK as usize) + core::mem::size_of::<PagedTestStack>();
    let mut saved = TrapContext::app_init_context(TEST_USER_ENTRY, TEST_USER_STACK_TOP);
    // Disable supervisor interrupts for this isolated test.
    saved.sstatus &= !((1 << 1) | (1 << 5));

    let context_ppn = user
        .translate(VirtAddr::from(TRAP_CONTEXT).floor())
        .unwrap()
        .ppn();
    unsafe {
        *context_ppn.get_mut::<PagedTrapContext>() = PagedTrapContext {
            user: saved,
            kernel_satp,
            kernel_sp,
            handler: paged_test_handler as *const () as usize,
        };
    }

    let user_satp = user.token();
    let vector = trampoline_va(__paged_alltraps);
    let restore = trampoline_va(__paged_restore);

    println!("--- Trampoline Test ---");
    println!("[kernel] Entering user mode: entry={:#x}, satp={:#x}",
        TEST_USER_ENTRY, user_satp);

    // Keep the test address space alive until the test handler shuts down.
    core::mem::forget(user);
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
