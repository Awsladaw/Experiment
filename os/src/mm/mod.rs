mod memory_set;
pub(crate) use memory_set::KERNEL_SPACE;
pub use memory_set::{MemorySet, MapArea, MapType, MapPermission};
mod frame_allocator;
pub use frame_allocator::{FrameTracker, frame_alloc};
pub use address::{PhysAddr, PhysPageNum, VirtAddr, VirtPageNum};
mod page_table;
pub use page_table::{PageTable, PageTableEntry, PTEFlags};
pub mod address;
mod heap_allocator;

pub fn init() {
    heap_allocator::init_heap();
    heap_allocator::heap_test();
    address::address_test();
    page_table::page_table_entry_test();
    frame_allocator::init_frame_allocator();
    frame_allocator::frame_allocator_test();
    page_table::page_table_test();
    memory_set::memory_set_test();
    memory_set::kernel_space_test();
    memory_set::app_space_test();
    memory_set::activate_kernel_paging();
}
