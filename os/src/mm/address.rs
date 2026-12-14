use crate::config::{PAGE_SIZE, PAGE_SIZE_BITS};
use core::fmt::{self, Debug, Formatter};

#[repr(C)]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub struct PhysAddr(pub usize);

#[repr(C)]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub struct VirtAddr(pub usize);

#[repr(C)]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub struct PhysPageNum(pub usize);

#[repr(C)]
#[derive(Copy, Clone, Ord, PartialOrd, Eq, PartialEq)]
pub struct VirtPageNum(pub usize);

macro_rules! impl_address {
    ($t:ident, $label:literal) => {
        impl From<usize> for $t {
            fn from(v: usize) -> Self {
                Self(v)
            }
        }

        impl From<$t> for usize {
            fn from(v: $t) -> Self {
                v.0
            }
        }

        impl Debug for $t {
            fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
                write!(f, concat!($label, ":{:#x}"), self.0)
            }
        }
    };
}

impl_address!(PhysAddr, "PA");
impl_address!(VirtAddr, "VA");
impl_address!(PhysPageNum, "PPN");
impl_address!(VirtPageNum, "VPN");

impl VirtAddr {
    pub fn floor(&self) -> VirtPageNum {
        VirtPageNum(self.0 / PAGE_SIZE)
    }

    pub fn ceil(&self) -> VirtPageNum {
        VirtPageNum(self.0.div_ceil(PAGE_SIZE))
    }

    pub fn page_offset(&self) -> usize {
        self.0 & (PAGE_SIZE - 1)
    }

    pub fn aligned(&self) -> bool {
        self.page_offset() == 0
    }
}

impl From<VirtAddr> for VirtPageNum {
    fn from(v: VirtAddr) -> Self {
        assert!(v.aligned());
        v.floor()
    }
}

impl From<VirtPageNum> for VirtAddr {
    fn from(v: VirtPageNum) -> Self {
        Self(v.0 << PAGE_SIZE_BITS)
    }
}

impl PhysAddr {
    pub fn floor(&self) -> PhysPageNum {
        PhysPageNum(self.0 / PAGE_SIZE)
    }

    pub fn ceil(&self) -> PhysPageNum {
        PhysPageNum(self.0.div_ceil(PAGE_SIZE))
    }

    pub fn page_offset(&self) -> usize {
        self.0 & (PAGE_SIZE - 1)
    }

    pub fn aligned(&self) -> bool {
        self.page_offset() == 0
    }
}

impl From<PhysAddr> for PhysPageNum {
    fn from(v: PhysAddr) -> Self {
        assert!(v.aligned());
        v.floor()
    }
}

impl From<PhysPageNum> for PhysAddr {
    fn from(v: PhysPageNum) -> Self {
        Self(v.0 << PAGE_SIZE_BITS)
    }
}

impl VirtPageNum {
    pub fn indexes(&self) -> [usize; 3] {
        let mut vpn = self.0;
        let mut idx = [0usize; 3];

        for i in (0..3).rev() {
            idx[i] = vpn & 511;
            vpn >>= 9;
        }

        idx
    }
}

pub fn address_test() {
    let va = VirtAddr::from(0x80401234usize);
    let pa = PhysAddr::from(0x80201234usize);

    println!("[kernel] Address test start");

    println!("Virtual address: {:?}", va);
    println!("Virtual page number: {:?}", va.floor());
    println!("Virtual page offset: {:#x}", va.page_offset());

    println!("Physical address: {:?}", pa);
    println!("Physical page number: {:?}", pa.floor());
    println!("Physical page offset: {:#x}", pa.page_offset());

    println!("SV39 indexes: {:?}", va.floor().indexes());

    assert_eq!(va.floor().0, 0x80401);
    assert_eq!(pa.floor().0, 0x80201);
    assert_eq!(va.page_offset(), 0x234);
    assert_eq!(pa.page_offset(), 0x234);
    assert_eq!(va.ceil().0, 0x80402);
    assert_eq!(va.floor().indexes(), [2, 2, 1]);

    assert_eq!(VirtAddr::from(va.floor()).0, 0x80401000);
    assert_eq!(PhysAddr::from(pa.floor()).0, 0x80201000);

    println!("address_test passed!");
}

impl PhysPageNum {
    pub unsafe fn get_pte_array(
        &self,
    ) -> &'static mut [super::PageTableEntry] {
        let pa: PhysAddr = (*self).into();
        unsafe {
            core::slice::from_raw_parts_mut(
                pa.0 as *mut super::PageTableEntry,
                512,
            )
        }
    }

    pub unsafe fn get_bytes_array(&self) -> &'static mut [u8] {
        let pa: PhysAddr = (*self).into();
        unsafe {
            core::slice::from_raw_parts_mut(
                pa.0 as *mut u8,
                PAGE_SIZE,
            )
        }
    }

    pub unsafe fn get_mut<T>(&self) -> &'static mut T {
        let pa: PhysAddr = (*self).into();
        unsafe {
            &mut *(pa.0 as *mut T)
        }
    }
}

pub trait StepByOne {
    fn step(&mut self);
}

impl StepByOne for VirtPageNum {
    fn step(&mut self) {
        self.0 += 1;
    }
}

#[derive(Copy, Clone)]
pub struct SimpleRange<T> {
    l: T,
    r: T,
}

impl<T: Copy + PartialOrd> SimpleRange<T> {
    pub fn new(start: T, end: T) -> Self {
        assert!(start <= end);
        Self { l: start, r: end }
    }

    pub fn get_start(&self) -> T {
        self.l
    }

    pub fn get_end(&self) -> T {
        self.r
    }
}

pub struct SimpleRangeIterator<T> {
    current: T,
    end: T,
}

impl<T: StepByOne + Copy + PartialOrd> Iterator
    for SimpleRangeIterator<T>
{
    type Item = T;

    fn next(&mut self) -> Option<T> {
        if self.current >= self.end {
            None
        } else {
            let result = self.current;
            self.current.step();
            Some(result)
        }
    }
}

impl<T: StepByOne + Copy + PartialOrd> IntoIterator
    for SimpleRange<T>
{
    type Item = T;
    type IntoIter = SimpleRangeIterator<T>;

    fn into_iter(self) -> Self::IntoIter {
        SimpleRangeIterator {
            current: self.l,
            end: self.r,
        }
    }
}

pub type VPNRange = SimpleRange<VirtPageNum>;
