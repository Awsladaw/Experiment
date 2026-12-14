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

use crate::config::{MEMORY_END, TRAMPOLINE};
use super::PhysAddr;

unsafe extern "C" {
    fn stext();
    fn etext();
    fn srodata();
    fn erodata();
    fn sdata();
    fn edata();
    fn sbss_with_stack();
    fn ebss();
    fn ekernel();
    fn strampoline();
    fn etrampoline();
}

impl MemorySet {
    pub(crate) fn map_trampoline(&mut self) {
        let start = strampoline as *const () as usize;
        let end = etrampoline as *const () as usize;

        assert_eq!(start % PAGE_SIZE, 0);
        assert!(end > start && end - start <= PAGE_SIZE);

        self.page_table.map(
            VirtAddr::from(TRAMPOLINE).floor(),
            PhysAddr::from(start).floor(),
            PTEFlags::R | PTEFlags::X,
        );
    }

    pub fn new_kernel() -> Self {
        let mut memory_set = Self::new_bare();

        println!("--- Kernel Address Space ---");

        memory_set.map_trampoline();

        println!("Trampoline mapped successfully!");

        let sections = [
            (
                ".text",
                stext as *const () as usize,
                etext as *const () as usize,
                MapPermission::R | MapPermission::X,
            ),
            (
                ".rodata",
                srodata as *const () as usize,
                erodata as *const () as usize,
                MapPermission::R,
            ),
            (
                ".data",
                sdata as *const () as usize,
                edata as *const () as usize,
                MapPermission::R | MapPermission::W,
            ),
            (
                ".bss",
                sbss_with_stack as *const () as usize,
                ebss as *const () as usize,
                MapPermission::R | MapPermission::W,
            ),
            (
                "Physical memory",
                ekernel as *const () as usize,
                MEMORY_END,
                MapPermission::R | MapPermission::W,
            ),
        ];

        for (name, start, end, permission) in sections {
            println!(
                "{} [{:#x}, {:#x}) {:?}",
                name, start, end, permission
            );

            if start == end {
                continue;
            }

            memory_set.push(
                MapArea::new(
                    VirtAddr::from(start),
                    VirtAddr::from(end),
                    MapType::Identical,
                    permission,
                ),
                None,
            );
        }

        println!("Kernel address space created!");

        memory_set
    }
}

pub fn kernel_space_test() {
    let kernel = MemorySet::new_kernel();

    println!("--- Kernel Permission Test ---");

    let sections = [
        (
            ".text",
            stext as *const () as usize,
            etext as *const () as usize,
            true, false, true,
        ),
        (
            ".rodata",
            srodata as *const () as usize,
            erodata as *const () as usize,
            true, false, false,
        ),
        (
            ".data",
            sdata as *const () as usize,
            edata as *const () as usize,
            true, true, false,
        ),
        (
            ".bss",
            sbss_with_stack as *const () as usize,
            ebss as *const () as usize,
            true, true, false,
        ),
    ];

    for (name, start, end, r, w, x) in sections {
        if start == end {
            continue;
        }

        for addr in (start..end).step_by(PAGE_SIZE) {
            let vpn = VirtAddr::from(addr).floor();
            let pte = kernel.translate(vpn).unwrap();

            assert_eq!(pte.ppn().0, vpn.0);
            assert_eq!(pte.readable(), r);
            assert_eq!(pte.writable(), w);
            assert_eq!(pte.executable(), x);
            assert!(!pte.flags().contains(PTEFlags::U));
        }

        println!(
            "{} R={} W={} X={} passed!",
            name, r, w, x
        );
    }

    let trampoline = kernel.translate(
        VirtAddr::from(TRAMPOLINE).floor()
    ).unwrap();

    assert!(trampoline.executable());
    assert!(trampoline.readable());
    assert!(!trampoline.writable());

    assert_eq!(
        trampoline.ppn(),
        PhysAddr::from(
            strampoline as *const () as usize
        ).floor()
    );

    println!("Trampoline permission test passed!");
    println!("kernel_space_test passed!");
}

impl MemorySet {
    pub fn from_elf(elf_data: &[u8]) -> (Self, usize, usize) {
        use crate::config::TRAP_CONTEXT;
        use xmas_elf::{ElfFile, program::Type};

        const USER_STACK_SIZE: usize = 2 * PAGE_SIZE;

        let elf = ElfFile::new(elf_data).expect("Invalid user ELF");
        let entry = elf.header.pt2.entry_point() as usize;
        let mut space = Self::new_bare();
        let mut image_end = 0;

        space.map_trampoline();

        for header in elf.program_iter() {
            if header.get_type().expect("Invalid program header") != Type::Load
                || header.mem_size() == 0
            {
                continue;
            }

            let start = header.virtual_addr() as usize;
            let end = start.checked_add(header.mem_size() as usize).unwrap();
            assert_eq!(start % PAGE_SIZE, 0, "Unaligned ELF segment");
            assert!(header.file_size() <= header.mem_size());

            let offset = header.offset() as usize;
            let file_end = offset.checked_add(header.file_size() as usize).unwrap();
            let data = elf_data.get(offset..file_end).expect("Invalid ELF segment range");

            let flags = header.flags();
            let mut permission = MapPermission::U;
            if flags.is_read() {
                permission |= MapPermission::R;
            }
            if flags.is_write() {
                permission |= MapPermission::W;
            }
            if flags.is_execute() {
                permission |= MapPermission::X;
            }

            space.push(
                MapArea::new(start.into(), end.into(), MapType::Framed, permission),
                Some(data),
            );
            image_end = image_end.max(end);
        }

        let entry_pte = space.translate(VirtAddr::from(entry).floor())
            .expect("ELF entry is not mapped");
        assert!(entry_pte.executable() && entry_pte.flags().contains(PTEFlags::U));

        let stack_bottom = image_end.div_ceil(PAGE_SIZE) * PAGE_SIZE + PAGE_SIZE;
        let stack_top = stack_bottom + USER_STACK_SIZE;
        space.insert_framed_area(
            stack_bottom.into(),
            stack_top.into(),
            MapPermission::R | MapPermission::W | MapPermission::U,
        );

        space.insert_framed_area(
            TRAP_CONTEXT.into(),
            TRAMPOLINE.into(),
            MapPermission::R | MapPermission::W,
        );

        (space, stack_top, entry)
    }
}

pub fn app_space_test() {
    use crate::config::TRAP_CONTEXT;
    use crate::loader::{get_app_data, get_num_app};

    println!("--- App Address Space Test ---");
    assert!(get_num_app() >= 2);

    let (app0, sp0, entry0) = MemorySet::from_elf(get_app_data(0));
    let (app1, sp1, entry1) = MemorySet::from_elf(get_app_data(1));

    assert_eq!(entry0, 0);
    assert_eq!(entry0, entry1);
    assert_ne!(app0.token(), app1.token());

    let mut entry_frames = [0; 2];
    for (id, (space, sp, entry)) in [(app0, sp0, entry0), (app1, sp1, entry1)]
        .iter()
        .enumerate()
    {
        let pte = space.translate(VirtAddr::from(*entry).floor()).unwrap();
        entry_frames[id] = pte.ppn().0;

        let stack_pte = space.translate(VirtAddr::from(*sp - 1).floor()).unwrap();
        assert!(stack_pte.writable() && stack_pte.flags().contains(PTEFlags::U));

        let guard = VirtAddr::from(*sp - 3 * PAGE_SIZE).floor();
        assert!(space.translate(guard).is_none());

        let trap_pte = space.translate(VirtAddr::from(TRAP_CONTEXT).floor()).unwrap();
        assert!(trap_pte.writable() && !trap_pte.flags().contains(PTEFlags::U));

        println!("app_{} entry VA={:#x} -> PPN={:#x}", id, entry, pte.ppn().0);
        println!("app_{} stack top={:#x}, guard and trap page checks passed", id, sp);
    }

    assert_ne!(entry_frames[0], entry_frames[1]);
    println!("Same entry VA, different physical frames!");
    println!("app_space_test passed!");
}

use core::arch::asm;
use crate::sync::UPSafeCell;
use lazy_static::lazy_static;

lazy_static! {
    pub static ref KERNEL_SPACE: UPSafeCell<MemorySet> =
        unsafe { UPSafeCell::new(MemorySet::new_kernel()) };
}

impl MemorySet {
    fn activate(&self) {
        let token = self.token();
        unsafe {
            asm!(
                "csrw satp, {token}",
                "sfence.vma zero, zero",
                token = in(reg) token,
                options(nostack),
            );
        }
    }
}

pub fn activate_kernel_paging() {
    const TEST_VA: usize = 0x4000_0000;
    const TEST_VALUE: usize = 0x1234_5678_9abc_def0;

    let mut kernel = KERNEL_SPACE.exclusive_access();
    let va = VirtAddr::from(TEST_VA);
    assert!(kernel.translate(va.floor()).is_none());

    // 为测试地址分配一帧，并把已知值写到页首。
    kernel.push(
        MapArea::new(
            va,
            VirtAddr::from(TEST_VA + PAGE_SIZE),
            MapType::Framed,
            MapPermission::R,
        ),
        Some(&TEST_VALUE.to_ne_bytes()),
    );

    let pa = kernel.page_table.translate_va(va).unwrap();
    assert_ne!(pa.0, TEST_VA);

    println!("--- Sv39 Hardware Paging Test ---");
    println!("Test mapping: VA {:#x} -> PA {:#x}", TEST_VA, pa.0);

    kernel.activate();

    let satp: usize;
    let actual: usize;
    unsafe {
        asm!("csrr {value}, satp", value = out(reg) satp, options(nostack));
        asm!(
            "ld {value}, 0({address})",
            value = out(reg) actual,
            address = in(reg) TEST_VA,
            options(nostack, readonly),
        );
    }

    assert_eq!(satp, kernel.token());
    assert_eq!(satp >> 60, 8);
    assert_eq!(actual, TEST_VALUE);

    println!("satp = {:#x}, mode = {}", satp, satp >> 60);
    println!("Read through virtual address: {:#x}", actual);

    kernel.remove_area(va.floor());
    unsafe { asm!("sfence.vma zero, zero", options(nostack)) }
    assert!(kernel.translate(va.floor()).is_none());

    println!("kernel_paging_test passed!");
}
