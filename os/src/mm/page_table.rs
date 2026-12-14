use bitflags::bitflags;
use super::address::PhysPageNum;

bitflags! {
    pub struct PTEFlags: u8 {
        const V = 1 << 0;
        const R = 1 << 1;
        const W = 1 << 2;
        const X = 1 << 3;
        const U = 1 << 4;
        const G = 1 << 5;
        const A = 1 << 6;
        const D = 1 << 7;
    }
}

#[derive(Copy, Clone)]
#[repr(C)]
pub struct PageTableEntry {
    pub bits: usize,
}

impl PageTableEntry {
    pub fn new(ppn: PhysPageNum, flags: PTEFlags) -> Self {
        assert!(ppn.0 < (1usize << 44));
        Self {
            bits: (ppn.0 << 10) | flags.bits() as usize,
        }
    }

    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn ppn(&self) -> PhysPageNum {
        ((self.bits >> 10) & ((1usize << 44) - 1)).into()
    }

    pub fn flags(&self) -> PTEFlags {
        PTEFlags::from_bits_truncate(self.bits as u8)
    }

    pub fn is_valid(&self) -> bool {
        self.flags().contains(PTEFlags::V)
    }

    pub fn readable(&self) -> bool {
        self.flags().contains(PTEFlags::R)
    }

    pub fn writable(&self) -> bool {
        self.flags().contains(PTEFlags::W)
    }

    pub fn executable(&self) -> bool {
        self.flags().contains(PTEFlags::X)
    }
}

pub fn page_table_entry_test() {
    println!("[kernel] Page table entry test start");

    let ppn = PhysPageNum::from(0x80201usize);

    let flags = PTEFlags::V
        | PTEFlags::R
        | PTEFlags::W
        | PTEFlags::U;

    let pte = PageTableEntry::new(ppn, flags);

    println!("PTE bits: {:#x}", pte.bits);
    println!("Physical page number: {:?}", pte.ppn());
    println!("Valid: {}", pte.is_valid());
    println!("Readable: {}", pte.readable());
    println!("Writable: {}", pte.writable());
    println!("Executable: {}", pte.executable());
    println!("User accessible: {}",
        pte.flags().contains(PTEFlags::U));

    assert_eq!(pte.ppn(), ppn);
    assert_eq!(pte.flags(), flags);
    assert!(pte.is_valid());
    assert!(pte.readable());
    assert!(pte.writable());
    assert!(!pte.executable());

    let empty = PageTableEntry::empty();
    assert!(!empty.is_valid());

    println!("page_table_entry_test passed!");
}
