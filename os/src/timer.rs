use core::arch::asm;

use crate::sbi::set_timer;

const CLOCK_FREQ: usize = 10_000_000;
const TICKS_PER_SEC: usize = 100;

fn get_time() -> usize {
    let ticks: usize;
    unsafe {
        asm!("rdtime {}", out(reg) ticks);
    }
    ticks
}

pub fn get_time_ms() -> usize {
    get_time() / (CLOCK_FREQ / 1000)
}

pub fn set_next_trigger() {
    set_timer(get_time() + CLOCK_FREQ / TICKS_PER_SEC);
}
