//! The small part of UEFI the kernel needs: find the screen, get the memory
//! map, and shut the firmware down. Layouts follow the UEFI specification.

mod files;

pub use files::{Files, ProgramFile};

use crate::console::screen::{Framebuffer, PixelFormat};
use crate::util::text::Text;
use core::ffi::c_void;
use core::fmt;
use core::mem::{offset_of, size_of};
use core::ptr;

pub type Handle = *mut c_void;
pub type Status = usize;

const SUCCESS: Status = 0;
const ERROR: Status = 1 << (usize::BITS - 1);
const LOAD_ERROR: Status = ERROR | 1;
const INVALID_PARAMETER: Status = ERROR | 2;

#[repr(C)]
pub struct TableHeader {
    signature: u64,
    revision: u32,
    header_size: u32,
    crc32: u32,
    reserved: u32,
}

#[repr(C)]
pub struct SystemTable {
    header: TableHeader,
    firmware_vendor: *const u16,
    firmware_revision: u32,
    console_in_handle: Handle,
    console_in: *mut c_void,
    console_out_handle: Handle,
    console_out: *mut c_void,
    console_error_handle: Handle,
    console_error: *mut c_void,
    runtime_services: *mut c_void,
    boot_services: *const BootServices,
    table_count: usize,
    tables: *const ConfigurationTable,
}

/// Points to information in some other standard's format.
#[repr(C)]
struct ConfigurationTable {
    kind: Guid,
    address: u64,
}

type GetMemoryMap = unsafe extern "efiapi" fn(
    size: *mut usize,
    map: *mut c_void,
    key: *mut usize,
    descriptor_size: *mut usize,
    descriptor_version: *mut u32,
) -> Status;
type AllocatePages =
    unsafe extern "efiapi" fn(how: u32, kind: u32, pages: usize, address: *mut u64) -> Status;
type ExitBootServices = unsafe extern "efiapi" fn(image: Handle, key: usize) -> Status;
type HandleProtocol = unsafe extern "efiapi" fn(
    handle: Handle,
    protocol: *const Guid,
    interface: *mut *mut c_void,
) -> Status;
type LocateHandleBuffer = unsafe extern "efiapi" fn(
    search_type: u32,
    protocol: *const Guid,
    search_key: *mut c_void,
    count: *mut usize,
    handles: *mut *mut Handle,
) -> Status;

const SEARCH_BY_PROTOCOL: u32 = 2;

/// Services we never call are kept as gaps, counted in pointers.
#[repr(C)]
struct BootServices {
    header: TableHeader,
    _task_priority: [usize; 2],
    allocate_pages: AllocatePages,
    _free_pages: usize,
    get_memory_map: GetMemoryMap,
    _pool_events_and_installing: [usize; 11],
    handle_protocol: HandleProtocol,
    _locating_and_images: [usize; 9],
    exit_boot_services: ExitBootServices,
    _misc_and_opening: [usize; 9],
    locate_handle_buffer: LocateHandleBuffer,
}

const _: () = {
    assert!(offset_of!(SystemTable, runtime_services) == 88);
    assert!(offset_of!(SystemTable, boot_services) == 96);
    assert!(offset_of!(SystemTable, tables) == 112);
    assert!(size_of::<ConfigurationTable>() == 24);
    assert!(offset_of!(BootServices, allocate_pages) == 40);
    assert!(offset_of!(BootServices, get_memory_map) == 56);
    assert!(offset_of!(BootServices, handle_protocol) == 152);
    assert!(offset_of!(BootServices, exit_boot_services) == 232);
    assert!(offset_of!(BootServices, locate_handle_buffer) == 312);
};

#[repr(C)]
#[derive(PartialEq, Eq)]
pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);

const GRAPHICS_OUTPUT: Guid = Guid(
    0x9042_a9de,
    0x23dc,
    0x4a38,
    [0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a],
);

const ACPI: Guid = Guid(
    0x8868_e871,
    0xe4f1,
    0x11d3,
    [0xbc, 0x22, 0x00, 0x80, 0xc7, 0x3c, 0x88, 0x81],
);

/// Two versions of the same thing, the newer one first.
const SMBIOS: [Guid; 2] = [
    Guid(
        0xf2fd_1544,
        0x9794,
        0x4a2c,
        [0x99, 0x2e, 0xe5, 0xbb, 0xcf, 0x20, 0xe3, 0x94],
    ),
    Guid(
        0xeb9d_2d31,
        0x2d88,
        0x11d3,
        [0x9a, 0x16, 0x00, 0x90, 0x27, 0x3f, 0xc1, 0x4d],
    ),
];

/// Marks the devices the firmware shows its own text on.
const CONSOLE_OUT_DEVICE: Guid = Guid(
    0xd3b3_6f2c,
    0xd551,
    0x11d4,
    [0x9a, 0x46, 0x00, 0x90, 0x27, 0x3f, 0xc1, 0x4d],
);

#[repr(C)]
struct GraphicsOutput {
    query_mode: usize,
    set_mode: usize,
    blt: usize,
    mode: *const GraphicsMode,
}

#[repr(C)]
struct GraphicsMode {
    max_mode: u32,
    mode: u32,
    info: *const GraphicsModeInfo,
    info_size: usize,
    framebuffer_base: u64,
    framebuffer_size: usize,
}

#[repr(C)]
struct GraphicsModeInfo {
    version: u32,
    width: u32,
    height: u32,
    pixel_format: u32,
    pixel_masks: [u32; 4],
    pixels_per_scan_line: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MemoryDescriptor {
    kind: u32,
    physical_start: u64,
    virtual_start: u64,
    pages: u64,
    attributes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MemoryKind {
    /// Free for the kernel to take.
    Free,
    /// The firmware's leftovers, which include its page tables. Free once the
    /// kernel runs on its own.
    Reclaimable,
    /// Real memory with something in it, such as the kernel itself.
    InUse,
    /// Not ordinary memory.
    Unavailable,
}

impl MemoryKind {
    /// Sorts the memory types that the UEFI specification numbers.
    fn from_uefi(kind: u32) -> Self {
        match kind {
            7 => Self::Free,
            3 | 4 => Self::Reclaimable, // boot services code and data
            // The loaded kernel, runtime services, and hardware description.
            1 | 2 | 5 | 6 | 9 | 10 => Self::InUse,
            _ => Self::Unavailable,
        }
    }
}

/// A run of physical memory, counted in 4 KiB pages.
#[derive(Clone, Copy, Debug)]
pub struct MemoryRegion {
    pub start: u64,
    pub pages: u64,
    pub kind: MemoryKind,
    pub used_by: Firmware,
}

/// What the firmware still needs a region for after it hands over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Firmware {
    Nothing,
    Code,
    Data,
}

/// The attribute of regions that runtime services use.
const NEEDED_LATER: u64 = 1 << 63;
const RUNTIME_CODE: u32 = 5;

const MAP_BYTES: usize = 64 * 1024;

#[repr(C, align(16))]
pub struct MemoryMap {
    bytes: [u8; MAP_BYTES],
    size: usize,
    descriptor_size: usize,
}

impl MemoryMap {
    pub fn regions(&self) -> impl Iterator<Item = MemoryRegion> + Clone + '_ {
        self.bytes[..self.size]
            .chunks_exact(self.descriptor_size)
            .map(|chunk| {
                // SAFETY: `take_over` checked that descriptors are at least this
                // big, and any bit pattern is a valid descriptor.
                let d = unsafe { ptr::read_unaligned(chunk.as_ptr().cast::<MemoryDescriptor>()) };
                MemoryRegion {
                    start: d.physical_start,
                    pages: d.pages,
                    kind: MemoryKind::from_uefi(d.kind),
                    used_by: match (d.attributes & NEEDED_LATER != 0, d.kind) {
                        (false, _) => Firmware::Nothing,
                        (true, RUNTIME_CODE) => Firmware::Code,
                        (true, _) => Firmware::Data,
                    },
                }
            })
    }
}

pub struct BootInfo {
    pub framebuffer: Option<Framebuffer>,
    pub memory_map: &'static MemoryMap,
    /// Address of the ACPI root pointer.
    pub acpi: Option<u64>,
    /// Address of the SMBIOS entry point.
    pub smbios: Option<u64>,
    /// Address of the runtime services.
    pub runtime_services: Option<u64>,
    /// Who made the firmware.
    pub firmware: Text,
    pub uefi_version: Version,
    pub files: Files,
}

/// The version of the UEFI specification that the firmware follows.
#[derive(Clone, Copy)]
pub struct Version(u32);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        // The lower half has two parts, as in 2.3.1.
        let (major, minor) = (self.0 >> 16, self.0 & 0xFFFF);
        write!(f, "{major}.{}", minor / 10)?;
        if minor % 10 != 0 {
            write!(f, ".{}", minor % 10)?;
        }
        Ok(())
    }
}

static MEMORY_MAP: crate::util::sync::BootCell<MemoryMap> =
    crate::util::sync::BootCell::new(MemoryMap {
        bytes: [0; MAP_BYTES],
        size: 0,
        descriptor_size: size_of::<MemoryDescriptor>(),
    });

/// Collects the boot information, then shuts the firmware down and turns
/// interrupts off. On success, no firmware boot service may be used again. An
/// error means the firmware is untouched and still in charge.
///
/// # Safety
/// Must be called once, with the arguments the firmware gave to `efi_main`.
pub unsafe fn take_over(image: Handle, table: *const SystemTable) -> Result<BootInfo, Status> {
    // SAFETY: the caller passes the firmware's own system table.
    let boot = unsafe {
        table
            .as_ref()
            .and_then(|table| table.boot_services.as_ref())
    }
    .ok_or(INVALID_PARAMETER)?;
    let framebuffer = unsafe { find_framebuffer(boot) };
    if let Some(framebuffer) = framebuffer {
        // SAFETY: the firmware described this screen. It may still draw on it,
        // but only until we stop using the firmware, and we draw nothing before.
        unsafe { crate::console::log::prepare_panic_screen(framebuffer) };
    }
    // SAFETY: `table` is not null, since it led to the boot services.
    let table = unsafe { &*table };
    // SAFETY: it is the firmware's own table.
    let (acpi, smbios, firmware) = unsafe {
        let smbios = SMBIOS.iter().find_map(|kind| find_table(table, kind));
        (find_table(table, &ACPI), smbios, read_vendor(table))
    };
    // SAFETY: the firmware is still in charge, and this runs once.
    let files = unsafe { files::load(boot, image) };
    // SAFETY: this is the only reference, since `take_over` runs once.
    let map = unsafe { MEMORY_MAP.get_mut() };

    // Exiting fails if the memory map changed after we read it, in which case
    // the specification says to read it again and retry.
    let mut status = SUCCESS;
    for attempt in 0..8 {
        let mut size = MAP_BYTES;
        let (mut key, mut descriptor_size, mut version) = (0, 0, 0);
        // SAFETY: the buffer is `size` bytes long and suitably aligned.
        status = unsafe {
            (boot.get_memory_map)(
                &mut size,
                map.bytes.as_mut_ptr().cast(),
                &mut key,
                &mut descriptor_size,
                &mut version,
            )
        };
        if status == SUCCESS && descriptor_size < size_of::<MemoryDescriptor>() {
            status = LOAD_ERROR;
        }
        if status != SUCCESS {
            if attempt == 0 {
                return Err(status);
            }
            break;
        }
        map.size = size;
        map.descriptor_size = descriptor_size;

        // SAFETY: `key` belongs to the map we just read.
        status = unsafe { (boot.exit_boot_services)(image, key) };
        if status == SUCCESS {
            crate::cpu::disable_interrupts();
            return Ok(BootInfo {
                framebuffer,
                memory_map: map,
                acpi,
                smbios,
                runtime_services: Some(table.runtime_services as u64).filter(|&a| a != 0),
                firmware,
                uefi_version: Version(table.header.revision),
                files,
            });
        }
    }
    // The first attempt already shut parts of the firmware down, so going back
    // to it is not an option.
    crate::cpu::disable_interrupts();
    panic!("the firmware refused to shut down: status {status:#x}");
}

/// # Safety
/// `table` must be the firmware's live system table.
unsafe fn find_table(table: &SystemTable, kind: &Guid) -> Option<u64> {
    if table.tables.is_null() {
        return None;
    }
    // SAFETY: the firmware says how many there are.
    let tables = unsafe { core::slice::from_raw_parts(table.tables, table.table_count) };
    tables
        .iter()
        .find(|table| table.kind == *kind)
        .map(|table| table.address)
        .filter(|&address| address != 0)
}

/// # Safety
/// `table` must be the firmware's live system table.
unsafe fn read_vendor(table: &SystemTable) -> Text {
    let vendor = table.firmware_vendor;
    if vendor.is_null() {
        return Text::EMPTY;
    }
    // SAFETY: the text ends with a zero, where `Text` stops reading.
    Text::from_utf16((0..64).map(|i| unsafe { vendor.add(i).read_unaligned() }))
}

/// Looks for a screen we can draw on. There can be several graphics outputs, and
/// some have no real display behind them, so prefer one the firmware uses for
/// its own text.
///
/// # Safety
/// `boot` must be the firmware's live boot services table.
unsafe fn find_framebuffer(boot: &BootServices) -> Option<Framebuffer> {
    let mut count = 0;
    let mut handles = ptr::null_mut();
    // SAFETY: all pointers are valid for the call.
    let status = unsafe {
        (boot.locate_handle_buffer)(
            SEARCH_BY_PROTOCOL,
            &GRAPHICS_OUTPUT,
            ptr::null_mut(),
            &mut count,
            &mut handles,
        )
    };
    if status != SUCCESS || handles.is_null() {
        return None;
    }
    // SAFETY: the firmware returned `count` handles. The list is never freed,
    // but the firmware's memory all goes away soon anyway.
    let handles = unsafe { core::slice::from_raw_parts(handles, count) };

    let mut fallback = None;
    for &handle in handles {
        // SAFETY: the handle is live, and has the type we ask for.
        let framebuffer = unsafe {
            find_interface(boot, handle, &GRAPHICS_OUTPUT)
                .and_then(|output| describe_framebuffer(output.cast()))
        };
        if framebuffer.is_some() {
            // SAFETY: as above.
            if unsafe { find_interface(boot, handle, &CONSOLE_OUT_DEVICE) }.is_some() {
                return framebuffer;
            }
            fallback = fallback.or(framebuffer);
        }
    }
    fallback
}

/// Returns `Some` if the handle supports the protocol. The pointer can be null,
/// because some protocols are only markers.
///
/// # Safety
/// `boot` must be the firmware's live boot services table, and `handle` valid.
unsafe fn find_interface(
    boot: &BootServices,
    handle: Handle,
    protocol: &Guid,
) -> Option<*mut c_void> {
    let mut interface = ptr::null_mut();
    // SAFETY: all pointers are valid for the call.
    let status = unsafe { (boot.handle_protocol)(handle, protocol, &mut interface) };
    (status == SUCCESS).then_some(interface)
}

/// # Safety
/// `output` must be null or a graphics output protocol from the firmware.
unsafe fn describe_framebuffer(output: *const GraphicsOutput) -> Option<Framebuffer> {
    // SAFETY: the firmware's own pointers are valid unless they are null.
    let (mode, info) = unsafe {
        let mode = output.as_ref()?.mode.as_ref()?;
        (mode, mode.info.as_ref()?)
    };
    let format = match info.pixel_format {
        0 => PixelFormat::Rgb,
        1 => PixelFormat::Bgr,
        _ => return None,
    };
    let framebuffer = Framebuffer {
        base: mode.framebuffer_base as *mut u32,
        width: info.width as usize,
        height: info.height as usize,
        stride: info.pixels_per_scan_line as usize,
        format,
    };
    let bytes = framebuffer
        .stride
        .checked_mul(framebuffer.height)?
        .checked_mul(4)?;
    let fits = framebuffer.stride >= framebuffer.width && bytes <= mode.framebuffer_size;
    (fits && !framebuffer.base.is_null()).then_some(framebuffer)
}
