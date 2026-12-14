use buddy_system_allocator::LockedHeap;
use crate::config::KERNEL_HEAP_SIZE;

#[global_allocator]
static HEAP_ALLOCATOR: LockedHeap = LockedHeap::empty();

static mut HEAP_SPACE: [u8; KERNEL_HEAP_SIZE] =
    [0; KERNEL_HEAP_SIZE];

pub fn init_heap() {
    unsafe {
        HEAP_ALLOCATOR.lock().init(
            core::ptr::addr_of_mut!(HEAP_SPACE) as usize,
            KERNEL_HEAP_SIZE,
        );
    }
}

#[alloc_error_handler]
pub fn handle_alloc_error(layout: core::alloc::Layout) -> ! {
    panic!("Heap allocation error, layout = {:?}", layout);
}

pub fn heap_test() {
    use alloc::boxed::Box;
    use alloc::vec::Vec;

    let start = core::ptr::addr_of_mut!(HEAP_SPACE) as usize;
    let end = start + KERNEL_HEAP_SIZE;
    let heap_range = start..end;

    println!("[kernel] Heap range: {:#x} - {:#x}", start, end);

    let a = Box::new(5);
    assert_eq!(*a, 5);
    assert!(heap_range.contains(
        &(a.as_ref() as *const _ as usize)
    ));
    println!("[kernel] Box test passed!");
    drop(a);

    let mut v: Vec<usize> = Vec::new();

    for i in 0..500 {
        v.push(i);
    }

    for i in 0..500 {
        assert_eq!(v[i], i);
    }

    assert!(heap_range.contains(&(v.as_ptr() as usize)));
    println!("[kernel] Vec test passed!");
    drop(v);

    println!("heap_test passed!");
}
