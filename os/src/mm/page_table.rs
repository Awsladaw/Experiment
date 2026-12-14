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

use alloc::vec;
use alloc::vec::Vec;
use super::{frame_alloc, FrameTracker, VirtPageNum, VirtAddr, PhysAddr};

pub struct PageTable {
    root_ppn: PhysPageNum,
    frames: Vec<FrameTracker>,
}

impl PageTable {
    pub fn new() -> Self {
        let frame = frame_alloc().unwrap();

        Self {
            root_ppn: frame.ppn,
            frames: vec![frame],
        }
    }

    pub fn token(&self) -> usize {
        (8usize << 60) | self.root_ppn.0
    }

    pub unsafe fn from_token(satp: usize) -> Self {
        Self {
            root_ppn: PhysPageNum::from(
                satp & ((1usize << 44) - 1)
            ),
            frames: Vec::new(),
        }
    }
}

impl PageTable {
    fn find_pte_create(
        &mut self,
        vpn: VirtPageNum,
    ) -> &mut PageTableEntry {
        let indexes = vpn.indexes();
        let mut ppn = self.root_ppn;

        for i in 0..2 {
            let pte = unsafe {
                &mut ppn.get_pte_array()[indexes[i]]
            };

            if !pte.is_valid() {
                let frame = frame_alloc().unwrap();

                *pte = PageTableEntry::new(
                    frame.ppn,
                    PTEFlags::V,
                );

                self.frames.push(frame);
            }

            assert!(!pte.readable()
                && !pte.writable()
                && !pte.executable());

            ppn = pte.ppn();
        }

        unsafe {
            &mut ppn.get_pte_array()[indexes[2]]
        }
    }

    pub fn map(
        &mut self,
        vpn: VirtPageNum,
        ppn: PhysPageNum,
        flags: PTEFlags,
    ) {
        let pte = self.find_pte_create(vpn);

        assert!(!pte.is_valid(), "VPN already mapped");

        *pte = PageTableEntry::new(
            ppn,
            flags | PTEFlags::V,
        );
    }

    pub fn unmap(&mut self, vpn: VirtPageNum) {
        assert!(self.translate(vpn).is_some(),
            "VPN is not mapped");

        let pte = self.find_pte_create(vpn);
        *pte = PageTableEntry::empty();
    }
}

impl PageTable {
    fn find_pte(
        &self,
        vpn: VirtPageNum,
    ) -> Option<PageTableEntry> {
        let indexes = vpn.indexes();
        let mut ppn = self.root_ppn;

        for i in 0..3 {
            let pa: PhysAddr = ppn.into();

            let pte = unsafe {
                (pa.0 as *const PageTableEntry)
                    .add(indexes[i])
                    .read()
            };

            if !pte.is_valid() {
                return None;
            }

            if i == 2 {
                return Some(pte);
            }

            if pte.readable()
                || pte.writable()
                || pte.executable()
            {
                return None;
            }

            ppn = pte.ppn();
        }

        None
    }

    pub fn translate(
        &self,
        vpn: VirtPageNum,
    ) -> Option<PageTableEntry> {
        self.find_pte(vpn)
    }

    pub fn translate_va(
        &self,
        va: VirtAddr,
    ) -> Option<PhysAddr> {
        self.translate(va.floor()).map(|pte| {
            let base: PhysAddr = pte.ppn().into();
            PhysAddr::from(base.0 + va.page_offset())
        })
    }
}

pub fn page_table_test() {
    println!("--- SV39 Page Table Test ---");

    let mut page_table = PageTable::new();
    let frame = frame_alloc().unwrap();

    let va = VirtAddr::from(0x12345234usize);
    let vpn = va.floor();
    let ppn = frame.ppn;

    println!("Root PPN: {:#x}", page_table.root_ppn.0);
    println!("Virtual address: {:#x}", va.0);
    println!("Virtual page number: {:#x}", vpn.0);
    println!("Physical page number: {:#x}", ppn.0);
    println!("Page indexes: {:?}", vpn.indexes());

    assert!(page_table.translate(vpn).is_none());

    page_table.map(
        vpn,
        ppn,
        PTEFlags::R | PTEFlags::W | PTEFlags::U,
    );

    println!("Page mapping successful!");

    let pte = page_table.translate(vpn).unwrap();

    assert_eq!(pte.ppn(), ppn);
    assert!(pte.readable());
    assert!(pte.writable());

    let pa = page_table.translate_va(va).unwrap();
    let expected: PhysAddr = ppn.into();

    assert_eq!(pa.0, expected.0 + va.page_offset());

    println!("Translated physical address: {:#x}", pa.0);
    println!("Page offset: {:#x}", pa.page_offset());
    println!("Address translation successful!");

    page_table.unmap(vpn);

    assert!(page_table.translate(vpn).is_none());

    println!("Page unmapping successful!");
    println!("page_table_test passed!");
}
