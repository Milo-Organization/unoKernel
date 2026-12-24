//! The PCI bus, which connects the CPU to nearly every device. This finds
//! devices, and gives drivers what they need to talk to them.

use crate::cpu::{context, paging, port};
use crate::memory::frames::{FRAME_SIZE, Frame};
use crate::{FRAMES, process::task};
use core::ptr;
use core::sync::atomic::{Ordering, fence};

const ADDRESS: u16 = 0xCF8;
const DATA: u16 = 0xCFC;

// Offsets in the settings that every device has.
const COMMAND: u8 = 0x04;
const CLASS: u8 = 0x08;
const HEADER: u8 = 0x0C;
const FIRST_RANGE: u8 = 0x10;
const CAPABILITIES: u8 = 0x34;

const USE_MEMORY: u32 = 1 << 1;
/// Lets the device read and write memory by itself.
const USE_BUS: u32 = 1 << 2;
const NO_INTERRUPTS: u32 = 1 << 10;

#[derive(Clone, Copy)]
pub struct Device {
    bus: u8,
    slot: u8,
    function: u8,
}

/// What a device is for: its class, subclass and interface.
pub type Kind = [u8; 3];

/// Every device that answers.
pub fn devices() -> impl Iterator<Item = Device> {
    let places = (0..=255).flat_map(|bus| (0..32).map(move |slot| (bus, slot)));
    places.flat_map(|(bus, slot)| {
        let first = Device {
            bus,
            slot,
            function: 0,
        };
        let functions = match (first.exists(), first.read(HEADER) >> 16 & 0x80) {
            (false, _) => 0,
            (true, 0) => 1,
            (true, _) => 8,
        };
        (0..functions)
            .map(move |function| Device { function, ..first })
            .filter(Device::exists)
    })
}

impl Device {
    fn select(&self, offset: u8) {
        let address = 1 << 31
            | u32::from(self.bus) << 16
            | u32::from(self.slot) << 11
            | u32::from(self.function) << 8
            | u32::from(offset & !3);
        // SAFETY: this only picks what `DATA` leads to.
        unsafe { port::write_u32(ADDRESS, address) };
    }

    pub fn read(&self, offset: u8) -> u32 {
        self.select(offset);
        // SAFETY: reading the settings has no side effects.
        unsafe { port::read_u32(DATA) }
    }

    /// # Safety
    /// The device has to be able to handle the change.
    unsafe fn write(&self, offset: u8, value: u32) {
        self.select(offset);
        unsafe { port::write_u32(DATA, value) };
    }

    fn exists(&self) -> bool {
        self.read(0) & 0xFFFF != 0xFFFF
    }

    pub fn kind(&self) -> Kind {
        let [_, interface, subclass, class] = self.read(CLASS).to_le_bytes();
        [class, subclass, interface]
    }

    /// Who made it, and their number for the model.
    pub fn model(&self) -> (u16, u16) {
        let model = self.read(0);
        (model as u16, (model >> 16) as u16)
    }

    /// The revision of that model.
    pub fn revision(&self) -> u8 {
        self.read(CLASS) as u8
    }

    /// Turns the device on, and maps one of its ranges of registers.
    ///
    /// # Safety
    /// Only one driver may use a device.
    pub unsafe fn open(&self, range: u8) -> Result<Registers, &'static str> {
        // SAFETY: the caller promises that the device is ours.
        unsafe {
            self.wake_up();
            let (address, size) = self.find_range(range).ok_or("it has no registers")?;
            // The upper half has flags that writing a one clears.
            let command = self.read(COMMAND) & 0xFFFF;
            self.write(COMMAND, command | USE_MEMORY | USE_BUS | NO_INTERRUPTS);
            paging::map_device(address, size, &mut FRAMES.lock())
                .map_err(|_| "its registers could not be mapped")?;
            Ok(Registers { address, size })
        }
    }

    /// Finds out where a range of registers is, and how big.
    ///
    /// # Safety
    /// Nothing may use the device in the meantime.
    unsafe fn find_range(&self, range: u8) -> Option<(u64, u64)> {
        const IN_PORTS: u32 = 1 << 0;
        const IS_64_BIT: u32 = 1 << 2;

        let offset = FIRST_RANGE + range * 4;
        let low = self.read(offset);
        if low & IN_PORTS != 0 {
            return None;
        }
        let is_long = low & IS_64_BIT != 0;
        let high = if is_long { self.read(offset + 4) } else { 0 };
        // The device shows the size when all bits are set, as the ones that stay
        // zero. It must not react to that address for as long as it is there.
        // SAFETY: the caller promises that the device is ours, and everything
        // goes back to how it was.
        let (size_low, size_high) = context::without_interrupts(|| unsafe {
            let command = self.read(COMMAND) & 0xFFFF;
            self.write(COMMAND, command & !(USE_MEMORY | USE_BUS));
            self.write(offset, u32::MAX);
            let size_low = self.read(offset);
            self.write(offset, low);
            let mut size_high = u32::MAX;
            if is_long {
                self.write(offset + 4, u32::MAX);
                size_high = self.read(offset + 4);
                self.write(offset + 4, high);
            }
            self.write(COMMAND, command);
            (size_low, size_high)
        });
        let join = |high: u32, low: u32| u64::from(high) << 32 | u64::from(low & !0xF);
        let (address, mask) = (join(high, low), join(size_high, size_low));
        let size = (!mask).wrapping_add(1);
        (address != 0 && size_low & !0xF != 0).then_some((address, size))
    }

    /// Ends any power saving.
    ///
    /// # Safety
    /// The device must be ours.
    unsafe fn wake_up(&self) {
        const HAS_CAPABILITIES: u32 = 1 << 20;
        const POWER: u32 = 1;
        if self.read(COMMAND) & HAS_CAPABILITIES == 0 {
            return;
        }
        let mut offset = self.read(CAPABILITIES) as u8 & !3;
        // Damaged lists could go in circles.
        for _ in 0..48 {
            if offset < 0x40 {
                return;
            }
            let capability = self.read(offset);
            if capability & 0xFF == POWER {
                let state = self.read(offset + 4);
                if state & 0b11 != 0 {
                    // SAFETY: the caller owns the device. Bit 15 would clear a
                    // flag.
                    unsafe { self.write(offset + 4, state & !(1 << 15 | 0b11)) };
                    task::sleep(20);
                }
                return;
            }
            offset = (capability >> 8) as u8 & !3;
        }
    }
}

/// The registers of a device, in memory.
#[derive(Clone, Copy)]
pub struct Registers {
    address: u64,
    size: u64,
}

impl Registers {
    fn at<T>(&self, offset: u64) -> *mut T {
        let end = offset + size_of::<T>() as u64;
        assert!(end <= self.size && offset.is_multiple_of(size_of::<T>() as u64));
        (self.address + offset) as *mut T
    }

    pub fn read(&self, offset: u64) -> u32 {
        // SAFETY: `at` checks that this is a register, and it is mapped.
        unsafe { self.at::<u32>(offset).read_volatile() }
    }

    /// # Safety
    /// A device can do anything to memory, so the value must be right.
    pub unsafe fn write(&self, offset: u64, value: u32) {
        // Whatever the kernel prepared for the device has to be there first.
        fence(Ordering::SeqCst);
        unsafe { self.at::<u32>(offset).write_volatile(value) };
    }

    /// Reads a register with less than 32 bits.
    pub fn read_part<T: Copy>(&self, offset: u64) -> T {
        // SAFETY: as above.
        unsafe { self.at::<T>(offset).read_volatile() }
    }

    /// # Safety
    /// The same as for `write`.
    pub unsafe fn write_part<T: Copy>(&self, offset: u64, value: T) {
        fence(Ordering::SeqCst);
        unsafe { self.at::<T>(offset).write_volatile(value) };
    }

    /// Reads a register that consists of two halves.
    pub fn read_long(&self, offset: u64) -> u64 {
        u64::from(self.read(offset + 4)) << 32 | u64::from(self.read(offset))
    }

    /// # Safety
    /// The same as for `write`.
    pub unsafe fn write_long(&self, offset: u64, value: u64) {
        unsafe {
            self.write(offset, value as u32);
            self.write(offset + 4, (value >> 32) as u32);
        }
    }

    /// The registers after an offset.
    pub fn after(&self, offset: u64) -> Option<Self> {
        Some(Self {
            address: self.address + offset,
            size: self.size.checked_sub(offset)?,
        })
    }
}

/// A page of memory that a device uses as well.
pub struct SharedPage(Frame);

impl SharedPage {
    /// `long_addresses` says whether the device can use memory above 4 GiB.
    pub fn new(long_addresses: bool) -> Result<Self, &'static str> {
        let mut frames = FRAMES.lock();
        let frame = if long_addresses {
            frames.allocate()
        } else {
            frames.allocate_low()
        };
        let page = Self(frame.ok_or("there is not enough memory that it can use")?);
        page.clear();
        Ok(page)
    }

    /// Gives the memory back.
    ///
    /// # Safety
    /// The device must not use it any more.
    pub unsafe fn free(self) {
        FRAMES.lock().free(self.0);
    }

    pub fn address(&self) -> u64 {
        self.0.address()
    }

    pub fn clear(&self) {
        // SAFETY: the page is ours, and nobody has a reference to it.
        unsafe { ptr::write_bytes(self.address() as *mut u8, 0, FRAME_SIZE as usize) };
    }

    fn at<T>(&self, offset: usize) -> *mut T {
        assert!(offset + size_of::<T>() <= FRAME_SIZE as usize);
        assert!(offset.is_multiple_of(align_of::<T>()));
        (self.address() + offset as u64) as *mut T
    }

    /// `T` has to be a plain number, or an array of them.
    pub fn read<T: Copy>(&self, offset: usize) -> T {
        // SAFETY: `at` checks that this is inside of the page.
        unsafe { self.at::<T>(offset).read_volatile() }
    }

    pub fn write<T: Copy>(&self, offset: usize, value: T) {
        // SAFETY: as above.
        unsafe { self.at::<T>(offset).write_volatile(value) };
    }

    /// Reads from the middle of the page, where only the kernel uses it.
    pub fn read_bytes(&self, offset: usize, buffer: &mut [u8]) {
        assert!(offset + buffer.len() <= FRAME_SIZE as usize);
        // SAFETY: this is inside of the page, which is not part of the buffer.
        unsafe {
            let from = (self.address() as *const u8).add(offset);
            ptr::copy_nonoverlapping(from, buffer.as_mut_ptr(), buffer.len());
        }
    }

    pub fn write_bytes(&self, offset: usize, data: &[u8]) {
        assert!(offset + data.len() <= FRAME_SIZE as usize);
        // SAFETY: as above.
        unsafe {
            let to = (self.address() as *mut u8).add(offset);
            ptr::copy_nonoverlapping(data.as_ptr(), to, data.len());
        }
    }

    pub fn copy_to(&self, buffer: &mut [u8]) {
        assert!(buffer.len() <= FRAME_SIZE as usize);
        fence(Ordering::SeqCst);
        // SAFETY: the page is at least this big, and is not part of the buffer.
        unsafe {
            ptr::copy_nonoverlapping(self.at(0), buffer.as_mut_ptr(), buffer.len());
        }
    }

    pub fn copy_from(&self, data: &[u8]) {
        assert!(data.len() <= FRAME_SIZE as usize);
        // SAFETY: as above.
        unsafe { ptr::copy_nonoverlapping(data.as_ptr(), self.at(0), data.len()) };
    }
}
