#![no_std]
#![no_main]

use core::{ptr, slice};
use user_lib::{println, write, yield_};

const PAGE_SIZE: usize = 4096;
const MARKER: &[u8] = b"[paging_check] cross-page stdout OK\n";

#[repr(C, align(4096))]
struct PagePair { _bytes: [u8; 2 * PAGE_SIZE] }

static mut PAGES: PagePair = PagePair { _bytes: [0; 2 * PAGE_SIZE] };

#[unsafe(no_mangle)]
fn main() -> i32 {
    let base = (&raw mut PAGES).cast::<u8>();
    let start = PAGE_SIZE - MARKER.len() / 2;

    unsafe {
        for offset in 0..2 * PAGE_SIZE {
            assert_eq!(ptr::read_volatile(base.add(offset)), 0);
        }
        for (index, &byte) in MARKER.iter().enumerate() {
            ptr::write_volatile(base.add(start + index), byte);
        }
    }
    println!("[paging_check] two BSS pages initially zero");

    assert_eq!(yield_(), 0);

    unsafe {
        for (index, &byte) in MARKER.iter().enumerate() {
            assert_eq!(ptr::read_volatile(base.add(start + index)), byte);
        }
        let bytes = slice::from_raw_parts(base.add(start), MARKER.len());
        assert_eq!(write(1, bytes), MARKER.len() as isize);
    }

    println!("[paging_check] data retained after yield");
    println!("paging_check passed!");
    0
}
