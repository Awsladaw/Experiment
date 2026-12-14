use super::address::{PhysAddr, PhysPageNum};
use alloc::vec::Vec;
use crate::sync::UPSafeCell;
use crate::config::{MEMORY_END, PAGE_SIZE};
use lazy_static::lazy_static;

#[derive(Debug)]
pub struct FrameTracker {
    pub ppn: PhysPageNum,
}

impl FrameTracker {
    fn new(ppn: PhysPageNum) -> Self {
        let pa: PhysAddr = ppn.into();

        unsafe {
            core::ptr::write_bytes(
                pa.0 as *mut u8,
                0,
                PAGE_SIZE,
            );
        }

        Self { ppn }
    }
}

impl Drop for FrameTracker {
    fn drop(&mut self) {
        frame_dealloc(self.ppn);
    }
}

pub struct StackFrameAllocator {
    start: usize,
    current: usize,
    end: usize,
    recycled: Vec<usize>,
}

impl StackFrameAllocator {
    pub fn new() -> Self {
        Self {
            start: 0,
            current: 0,
            end: 0,
            recycled: Vec::new(),
        }
    }

    pub fn init(&mut self, l: PhysPageNum, r: PhysPageNum) {
        assert!(l.0 < r.0);
        assert_eq!(self.end, 0);

        self.start = l.0;
        self.current = l.0;
        self.end = r.0;

        println!("[kernel] Start PPN: {:#x}", self.current);
        println!("[kernel] End PPN: {:#x}", self.end);
        println!("[kernel] Available physical frames: {}",
            self.end - self.current);
    }

    pub fn alloc(&mut self) -> Option<PhysPageNum> {
        if let Some(ppn) = self.recycled.pop() {
            Some(ppn.into())
        } else if self.current == self.end {
            None
        } else {
            let ppn = self.current;
            self.current += 1;
            Some(ppn.into())
        }
    }

    pub fn dealloc(&mut self, ppn: PhysPageNum) {
        let ppn = ppn.0;

        if ppn < self.start
            || ppn >= self.current
            || self.recycled.contains(&ppn)
        {
            panic!("Invalid frame: {:#x}", ppn);
        }

        self.recycled.push(ppn);
    }
}

lazy_static! {
    static ref FRAME_ALLOCATOR: UPSafeCell<StackFrameAllocator> =
        unsafe {
            UPSafeCell::new(StackFrameAllocator::new())
        };
}

pub fn init_frame_allocator() {
    unsafe extern "C" {
        fn ekernel();
    }

    FRAME_ALLOCATOR.exclusive_access().init(
        PhysAddr::from(ekernel as *const () as usize).ceil(),
        PhysAddr::from(MEMORY_END).floor(),
    );
}

pub fn frame_alloc() -> Option<FrameTracker> {
    let ppn = FRAME_ALLOCATOR.exclusive_access().alloc()?;
    Some(FrameTracker::new(ppn))
}

fn frame_dealloc(ppn: PhysPageNum) {
    FRAME_ALLOCATOR.exclusive_access().dealloc(ppn);
}

pub fn frame_allocator_test() {
    println!("[kernel] Frame allocator test start");

    let mut frames: Vec<FrameTracker> = Vec::new();
    let mut original: Vec<usize> = Vec::new();

    println!("--- First allocation ---");

    for i in 0..5 {
        let frame = frame_alloc().unwrap();

        println!("Allocated frame {}: {:#x}",
            i, frame.ppn.0);

        assert!(!original.contains(&frame.ppn.0));

        original.push(frame.ppn.0);
        frames.push(frame);
    }

    println!("--- Release all frames ---");

    frames.clear();

    println!("--- Second allocation ---");

    for i in 0..5 {
        let frame = frame_alloc().unwrap();

        println!("Reallocated frame {}: {:#x}",
            i, frame.ppn.0);

        assert!(original.contains(&frame.ppn.0));
        assert!(!frames.iter().any(
            |f| f.ppn == frame.ppn
        ));

        frames.push(frame);
    }

    drop(frames);

    println!("frame_allocator_test passed!");
}
