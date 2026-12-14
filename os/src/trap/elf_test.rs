use alloc::vec::Vec;
use core::{arch::asm, slice};

use crate::config::{PAGE_SIZE, TRAP_CONTEXT};
use crate::loader;
use crate::mm::{KERNEL_SPACE, MemorySet, PTEFlags, PhysAddr, VirtAddr};
use crate::sync::UPSafeCell;

use super::{
    PagedTrapContext, TrapContext, __paged_alltraps, __paged_restore,
    trampoline_va,
};

lazy_static::lazy_static! {
    static ref APP_SPACE: UPSafeCell<Option<MemorySet>> =
        unsafe { UPSafeCell::new(None) };
}

#[repr(align(16))]
struct KernelStack([u8; 2 * PAGE_SIZE]);

static mut ELF_TEST_STACK: KernelStack = KernelStack([0; 2 * PAGE_SIZE]);

core::arch::global_asm!(
    ".section .text",
    ".balign 4",
    ".global __elf_test_kernel_fault",
    "__elf_test_kernel_fault:",
    "tail {handler}",
    handler = sym kernel_fault,
);

unsafe extern "C" {
    fn __elf_test_kernel_fault();
}

extern "C" fn kernel_fault() -> ! {
    let cause: usize;
    let value: usize;

    unsafe {
        asm!("csrr {}, scause", out(reg) cause);
        asm!("csrr {}, stval", out(reg) value);
    }

    panic!("Kernel trap during ELF test: cause={:#x}, stval={:#x}", cause, value);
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

extern "C" fn handle_elf_trap() -> ! {
    let cause: usize;
    let value: usize;

    unsafe {
        asm!(
            "csrw stvec, {}",
            in(reg) __elf_test_kernel_fault as *const () as usize,
        );
        asm!("csrr {}, scause", out(reg) cause);
        asm!("csrr {}, stval", out(reg) value);
    }

    assert_eq!(cause, 8, "Unexpected application trap, stval={:#x}", value);

    let user_satp = {
        let app = APP_SPACE.exclusive_access();
        let space = app.as_ref().unwrap();
        let ppn = space.translate(VirtAddr::from(TRAP_CONTEXT).floor())
            .unwrap()
            .ppn();
        let cx = unsafe { ppn.get_mut::<PagedTrapContext>() };
        let args = [cx.user.x[10], cx.user.x[11], cx.user.x[12]];

        cx.user.sepc += 4;
        let result = match cx.user.x[17] {
            64 => write_user(space, args[0], args[1], args[2]),
            93 => {
                let code = args[0] as i32;
                println!("[kernel] ELF app exited with code {}", code);
                assert_eq!(code, 0);
                println!("elf_app_test passed!");
                crate::sbi::shutdown();
            }
            124 => 0,
            169 => crate::timer::get_time_ms() as isize,
            _ => -1,
        };

        cx.user.x[10] = result as usize;
        space.token()
    };

    enter_user(user_satp);
}

pub(crate) fn run_elf_test() -> ! {
    let (space, user_sp, entry) = MemorySet::from_elf(loader::get_app_data(0));
    let context_ppn = space.translate(VirtAddr::from(TRAP_CONTEXT).floor())
        .unwrap()
        .ppn();

    let kernel_satp = KERNEL_SPACE.exclusive_access().token();
    let kernel_sp =
        (&raw mut ELF_TEST_STACK as usize) + core::mem::size_of::<KernelStack>();

    let mut user = TrapContext::app_init_context(entry, user_sp);
    user.sstatus &= !((1 << 1) | (1 << 5));

    unsafe {
        *context_ppn.get_mut::<PagedTrapContext>() = PagedTrapContext {
            user,
            kernel_satp,
            kernel_sp,
            handler: handle_elf_trap as *const () as usize,
        };
    }

    let user_satp = space.token();
    *APP_SPACE.exclusive_access() = Some(space);

    println!("[kernel] Run ELF app_0: entry={:#x}, user_sp={:#x}", entry, user_sp);
    enter_user(user_satp);
}
