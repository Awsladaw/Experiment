use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use bitflags::bitflags;

use super::{
    PageTable, PageTableEntry, PTEFlags,
    PhysPageNum, VirtAddr, VirtPageNum,
    FrameTracker, frame_alloc,
};

use super::address::VPNRange;
use crate::config::PAGE_SIZE;

#[derive(Copy, Clone, PartialEq, Debug)]
pub enum MapType {
    Identical,
    Framed,
}

bitflags! {
    pub struct MapPermission: u8 {
        const R = 1 << 1;
        const W = 1 << 2;
        const X = 1 << 3;
        const U = 1 << 4;
    }
}

pub struct MapArea {
    vpn_range: VPNRange,
    data_frames: BTreeMap<VirtPageNum, FrameTracker>,
    map_type: MapType,
    map_perm: MapPermission,
}

pub struct MemorySet {
    page_table: PageTable,
    areas: Vec<MapArea>,
}

impl MapArea {
    pub fn new(
        start_va: VirtAddr,
        end_va: VirtAddr,
        map_type: MapType,
        map_perm: MapPermission,
    ) -> Self {
        assert!(start_va <= end_va);

        Self {
            vpn_range: VPNRange::new(
                start_va.floor(),
                end_va.ceil(),
            ),
            data_frames: BTreeMap::new(),
            map_type,
            map_perm,
        }
    }

    pub fn map_one(
        &mut self,
        page_table: &mut PageTable,
        vpn: VirtPageNum,
    ) {
        let ppn = match self.map_type {
            MapType::Identical => {
                PhysPageNum(vpn.0)
            }

            MapType::Framed => {
                let frame = frame_alloc().unwrap();
                let ppn = frame.ppn;
                self.data_frames.insert(vpn, frame);
                ppn
            }
        };

        let flags = PTEFlags::from_bits(
            self.map_perm.bits()
        ).unwrap();

        page_table.map(vpn, ppn, flags);
    }

    pub fn unmap_one(
        &mut self,
        page_table: &mut PageTable,
        vpn: VirtPageNum,
    ) {
        page_table.unmap(vpn);

        if self.map_type == MapType::Framed {
            self.data_frames.remove(&vpn);
        }
    }

    pub fn map(&mut self, page_table: &mut PageTable) {
        for vpn in self.vpn_range {
            self.map_one(page_table, vpn);
        }
    }

    pub fn unmap(&mut self, page_table: &mut PageTable) {
        for vpn in self.vpn_range {
            self.unmap_one(page_table, vpn);
        }
    }

    pub fn copy_data(
        &self,
        page_table: &PageTable,
        data: &[u8],
    ) {
        assert_eq!(self.map_type, MapType::Framed);

        let start = self.vpn_range.get_start();
        let end = self.vpn_range.get_end();

        assert!(data.len() <= (end.0 - start.0) * PAGE_SIZE);

        for (i, chunk) in data.chunks(PAGE_SIZE).enumerate() {
            let vpn = VirtPageNum(start.0 + i);

            let ppn = page_table
                .translate(vpn)
                .unwrap()
                .ppn();

            let dst = unsafe {
                ppn.get_bytes_array()
            };

            dst[..chunk.len()].copy_from_slice(chunk);
        }
    }
}

impl MemorySet {
    pub fn new_bare() -> Self {
        Self {
            page_table: PageTable::new(),
            areas: Vec::new(),
        }
    }

    pub fn token(&self) -> usize {
        self.page_table.token()
    }

    pub fn push(
        &mut self,
        mut area: MapArea,
        data: Option<&[u8]>,
    ) {
        area.map(&mut self.page_table);

        if let Some(data) = data {
            area.copy_data(&self.page_table, data);
        }

        self.areas.push(area);
    }

    pub fn insert_framed_area(
        &mut self,
        start_va: VirtAddr,
        end_va: VirtAddr,
        permission: MapPermission,
    ) {
        self.push(
            MapArea::new(
                start_va,
                end_va,
                MapType::Framed,
                permission,
            ),
            None,
        );
    }

    pub fn translate(
        &self,
        vpn: VirtPageNum,
    ) -> Option<PageTableEntry> {
        self.page_table.translate(vpn)
    }

    pub fn remove_area(
        &mut self,
        start_vpn: VirtPageNum,
    ) {
        if let Some(index) = self.areas.iter().position(
            |area| area.vpn_range.get_start() == start_vpn
        ) {
            let mut area = self.areas.remove(index);
            area.unmap(&mut self.page_table);
        }
    }
}

pub fn memory_set_test() {
    println!("--- Memory Set Test ---");

    let mut memory_set = MemorySet::new_bare();

    let start = VirtAddr::from(0x10000usize);
    let end = VirtAddr::from(0x13000usize);

    println!("Start VA: {:#x}", start.0);
    println!("End VA: {:#x}", end.0);
    println!("Page count: 3");

    let area = MapArea::new(
        start,
        end,
        MapType::Framed,
        MapPermission::R
            | MapPermission::W
            | MapPermission::U,
    );

    let mut data = alloc::vec![0u8; PAGE_SIZE * 2 + 1];

    data[0] = 11;
    data[PAGE_SIZE] = 22;
    data[PAGE_SIZE * 2] = 33;

    memory_set.push(area, Some(&data));

    println!("Memory area mapped successfully!");

    let mut ppns = Vec::new();

    for i in 0..3 {
        let vpn = VirtPageNum(0x10 + i);

        let pte = memory_set.translate(vpn).unwrap();

        println!(
            "VPN {:#x} -> PPN {:#x}",
            vpn.0,
            pte.ppn().0
        );

        assert!(pte.is_valid());
        assert!(pte.readable());
        assert!(pte.writable());
        assert!(!pte.executable());
        assert!(pte.flags().contains(PTEFlags::U));

        assert!(!ppns.contains(&pte.ppn()));
        ppns.push(pte.ppn());

        let bytes = unsafe {
            pte.ppn().get_bytes_array()
        };

        assert_eq!(bytes[0], data[i * PAGE_SIZE]);
    }

    println!("Page permission test passed!");
    println!("Cross-page data copy passed!");

    memory_set.remove_area(start.floor());

    for i in 0..3 {
        let vpn = VirtPageNum(0x10 + i);
        assert!(memory_set.translate(vpn).is_none());
    }

    println!("Memory area unmapped successfully!");
    println!("memory_set_test passed!");
}
