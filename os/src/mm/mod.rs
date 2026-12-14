mod page_table;
pub use page_table::{PageTableEntry, PTEFlags};
pub mod address;
mod heap_allocator;

pub fn init() {
    heap_allocator::init_heap();
    heap_allocator::heap_test();
    address::address_test();
    page_table::page_table_entry_test();
}
