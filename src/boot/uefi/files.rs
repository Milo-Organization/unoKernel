//! Loads the programs, and what to do with them, from the disk that the firmware
//! started the kernel from.

use super::{BootServices, Guid, Handle, SUCCESS, Status, find_interface};
use crate::memory::frames::FRAME_SIZE;
use crate::util::sync::BootCell;
use crate::util::text::Text;
use core::ffi::c_void;
use core::mem::offset_of;
use core::{ptr, slice};

/// A program that is in memory, but does not run yet.
#[derive(Clone, Copy)]
pub struct ProgramFile {
    /// The name of the file, without what comes after the dot.
    pub name: Text,
    pub data: &'static [u8],
}

const MAX_PROGRAMS: usize = 32;
const MAX_SIZE: u64 = 64 * 1024 * 1024;

static PROGRAMS: BootCell<[ProgramFile; MAX_PROGRAMS]> = BootCell::new(
    [ProgramFile {
        name: Text::EMPTY,
        data: &[],
    }; MAX_PROGRAMS],
);

const LOADED_IMAGE: Guid = Guid(
    0x5b1b_31a1,
    0x9562,
    0x11d2,
    [0x8e, 0x3f, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);

const FILE_SYSTEM: Guid = Guid(
    0x964e_5b22,
    0x6459,
    0x11d2,
    [0x8e, 0x39, 0x00, 0xa0, 0xc9, 0x69, 0x72, 0x3b],
);

#[repr(C)]
struct LoadedImage {
    revision: u32,
    parent: Handle,
    system_table: *mut c_void,
    /// The disk partition that the kernel came from.
    device: Handle,
    /// Where the kernel is on it, in the same form as in boot entries.
    path: *const u8,
}

#[repr(C)]
struct FileSystem {
    revision: u64,
    open_volume: unsafe extern "efiapi" fn(this: *mut Self, root: *mut *mut File) -> Status,
}

#[repr(C)]
struct File {
    revision: u64,
    open: unsafe extern "efiapi" fn(
        this: *mut Self,
        new: *mut *mut Self,
        name: *const u16,
        mode: u64,
        attributes: u64,
    ) -> Status,
    close: unsafe extern "efiapi" fn(this: *mut Self) -> Status,
    _delete: usize,
    read: unsafe extern "efiapi" fn(this: *mut Self, size: *mut usize, data: *mut c_void) -> Status,
    _write: usize,
    get_position: unsafe extern "efiapi" fn(this: *mut Self, position: *mut u64) -> Status,
    set_position: unsafe extern "efiapi" fn(this: *mut Self, position: u64) -> Status,
}

/// What reading a folder returns for each file. The name comes after it.
#[repr(C)]
struct FileInfo {
    size: u64,
    file_size: u64,
    size_on_disk: u64,
    times: [[u64; 2]; 3],
    attributes: u64,
}

const NAME_OFFSET: usize = size_of::<FileInfo>();

const _: () = {
    assert!(offset_of!(LoadedImage, device) == 24);
    assert!(offset_of!(LoadedImage, path) == 32);
    assert!(offset_of!(File, read) == 32);
    assert!(offset_of!(File, set_position) == 56);
    assert!(offset_of!(FileInfo, attributes) == 72);
};

/// An open file, which closes itself.
struct OpenFile(ptr::NonNull<File>);

impl OpenFile {
    /// # Safety
    /// `open` must put a file from the firmware there if it succeeds.
    unsafe fn from(open: impl FnOnce(*mut *mut File) -> Status) -> Option<Self> {
        let mut file = ptr::null_mut();
        (open(&mut file) == SUCCESS)
            .then(|| ptr::NonNull::new(file).map(Self))
            .flatten()
    }

    fn open(&self, name: *const u16) -> Option<Self> {
        const READ: u64 = 1;
        // SAFETY: the file is open, and all our names end with a zero.
        unsafe { Self::from(|file| (self.0.as_ref().open)(self.0.as_ptr(), file, name, READ, 0)) }
    }

    fn open_named(&self, name: &str) -> Option<Self> {
        let mut units = [0; 40];
        assert!(name.len() < units.len());
        let to = units.iter_mut();
        to.zip(name.encode_utf16())
            .for_each(|(to, from)| *to = from);
        self.open(units.as_ptr())
    }

    fn size(&self) -> Option<u64> {
        /// The firmware takes this as the end of the file.
        const END: u64 = u64::MAX;
        let mut size = 0;
        // SAFETY: the file is open, and the pointer is valid for the call.
        let has_worked = unsafe {
            let (file, this) = (self.0.as_ref(), self.0.as_ptr());
            (file.set_position)(this, END) == SUCCESS
                && (file.get_position)(this, &mut size) == SUCCESS
                && (file.set_position)(this, 0) == SUCCESS
        };
        has_worked.then_some(size)
    }

    /// Reads the next part, and returns how much that was.
    fn read(&self, buffer: &mut [u8]) -> Option<usize> {
        let mut size = buffer.len();
        // SAFETY: the file is open, and the buffer has this size.
        let status = unsafe {
            (self.0.as_ref().read)(self.0.as_ptr(), &mut size, buffer.as_mut_ptr().cast())
        };
        (status == SUCCESS && size <= buffer.len()).then_some(size)
    }
}

impl Drop for OpenFile {
    fn drop(&mut self) {
        // SAFETY: the file is open, and nobody uses it after this.
        unsafe { (self.0.as_ref().close)(self.0.as_ptr()) };
    }
}

/// What the kernel gets from its disk.
#[derive(Clone, Copy)]
pub struct Files {
    /// The kernel itself, for when it gets installed.
    pub kernel: Option<&'static [u8]>,
    /// Every file in the `programs` folder.
    pub programs: &'static [ProgramFile],
    /// The commands in `autostart.txt`.
    pub autostart: &'static [u8],
    /// The picture in `logo.png`, which replaces the logo of the kernel.
    pub logo: Option<&'static [u8]>,
    /// The letters of many languages, for programs.
    pub letters: Option<&'static [u8]>,
    /// What an Intel AX200 runs itself. It comes from Intel, not from us.
    pub wifi_firmware: Option<&'static [u8]>,
}

/// Where these two are, the way the firmware writes it.
const LETTERS: &str = "fonts\\letters.bin";
const WIFI_FIRMWARE: &str = "firmware\\iwlwifi-cc-a0-77.ucode";

/// Loads everything that is there. Nothing has to be.
///
/// # Safety
/// Must be called once, while the firmware is in charge. `image` must be the
/// kernel's own handle.
pub unsafe fn load(boot: &BootServices, image: Handle) -> Files {
    // SAFETY: the caller promises that these are the firmware's.
    let top = unsafe { open_top(boot, image) };
    let folder = top.as_ref().and_then(|top| top.open_named("programs"));
    let autostart = top.as_ref().and_then(|top| top.open_named("autostart.txt"));
    let load_named = |name| {
        let file = top.as_ref()?.open_named(name)?;
        let size = file.size().filter(|size| (1..=MAX_SIZE).contains(size))?;
        load_whole(boot, &file, size as usize)
    };
    // SAFETY: this runs once, so there is no other reference.
    let programs = unsafe { PROGRAMS.get_mut() };
    let mut count = 0;
    if let Some(folder) = folder {
        while count < MAX_PROGRAMS {
            match next_program(boot, &folder) {
                Next::Program(program) => {
                    programs[count] = program;
                    count += 1;
                }
                Next::Other => {}
                Next::End => break,
            }
        }
    }
    let kernel = || {
        // SAFETY: the caller promises that this is the kernel's handle.
        let name = unsafe { own_name(boot, image) }?;
        let file = top.as_ref()?.open(name.as_ptr())?;
        let size = file.size().filter(|size| (1..=MAX_SIZE).contains(size))?;
        load_whole(boot, &file, size as usize)
    };
    Files {
        kernel: kernel(),
        programs: &programs[..count],
        autostart: autostart
            .and_then(|file| load_text(boot, &file))
            .unwrap_or(&[]),
        logo: load_named("logo.png"),
        letters: load_named(LETTERS),
        wifi_firmware: load_named(WIFI_FIRMWARE),
    }
}

/// Loads up to a page of text.
fn load_text(boot: &BootServices, file: &OpenFile) -> Option<&'static [u8]> {
    let page = allocate(boot, FRAME_SIZE as usize)?;
    let mut done = 0;
    while done < page.len() {
        match file.read(&mut page[done..])? {
            0 => break,
            more => done += more,
        }
    }
    Some(&page[..done])
}

/// # Safety
/// The same as for `load`.
unsafe fn open_top(boot: &BootServices, image: Handle) -> Option<OpenFile> {
    // SAFETY: these are the firmware's own interfaces, which have these types.
    unsafe {
        let image = find_interface(boot, image, &LOADED_IMAGE)?.cast::<LoadedImage>();
        let device = image.as_ref()?.device;
        let system = find_interface(boot, device, &FILE_SYSTEM)?.cast::<FileSystem>();
        let open_volume = system.as_ref()?.open_volume;
        OpenFile::from(|root| open_volume(system, root))
    }
}

/// Finds out what the file of the kernel is called.
///
/// # Safety
/// The same as for `load`.
unsafe fn own_name(boot: &BootServices, image: Handle) -> Option<[u16; 128]> {
    let mut name = [0; 128];
    // SAFETY: the firmware's list of steps ends with one of the kind 0x7F, and
    // every step says how long it is.
    unsafe {
        let image = find_interface(boot, image, &LOADED_IMAGE)?.cast::<LoadedImage>();
        let mut step = ptr::NonNull::new(image.as_ref()?.path.cast_mut())?.as_ptr();
        let mut length = 0;
        while *step != 0x7F {
            let size = usize::from(u16::from_le_bytes([*step.add(2), *step.add(3)]));
            if size < 4 {
                return None;
            }
            if (*step, *step.add(1)) == (4, 4) {
                for at in (4..size - 1).step_by(2) {
                    let unit = u16::from_le_bytes([*step.add(at), *step.add(at + 1)]);
                    // The last one stays zero, to mark the end.
                    if unit != 0 && length < name.len() - 1 {
                        name[length] = unit;
                        length += 1;
                    }
                }
            }
            step = step.add(size);
        }
        (length > 0).then_some(name)
    }
}

enum Next {
    Program(ProgramFile),
    /// Something that is not a program, or does not work.
    Other,
    End,
}

fn next_program(boot: &BootServices, folder: &OpenFile) -> Next {
    const IS_FOLDER: u64 = 1 << 4;

    #[repr(align(8))]
    struct Buffer([u8; 1024]);
    let mut buffer = Buffer([0; 1024]);
    let size = match folder.read(&mut buffer.0) {
        Some(size) if size > NAME_OFFSET => size,
        // A name that is too long ends the list too, because the firmware does
        // not go on to the next file.
        _ => return Next::End,
    };
    // SAFETY: the buffer is aligned and big enough, and any contents are fine.
    let info = unsafe { &*buffer.0.as_ptr().cast::<FileInfo>() };
    if info.attributes & IS_FOLDER != 0 || !(1..=MAX_SIZE).contains(&info.file_size) {
        return Next::Other;
    }
    let mut name = [0u16; 128];
    let units = buffer.0[NAME_OFFSET..size].as_chunks().0;
    if units.len() > name.len() {
        return Next::Other;
    }
    for (to, from) in name.iter_mut().zip(units) {
        *to = u16::from_le_bytes(*from);
    }
    if name[name.len() - 1] != 0 {
        return Next::Other;
    }
    let short_name = name
        .iter()
        .copied()
        .take_while(|&unit| unit != u16::from(b'.'));
    let program = folder
        .open(name.as_ptr())
        .and_then(|file| load_whole(boot, &file, info.file_size as usize))
        .map(|data| ProgramFile {
            name: Text::from_utf16(short_name),
            data,
        })
        .filter(|program| !program.name.is_empty());
    program.map_or(Next::Other, Next::Program)
}

/// Takes memory from the firmware that stays, filled with zeros.
fn allocate(boot: &BootServices, size: usize) -> Option<&'static mut [u8]> {
    const ANYWHERE: u32 = 0;
    /// The kernel leaves memory of this type alone.
    const LOADER_DATA: u32 = 2;

    let mut address = 0;
    let pages = size.div_ceil(FRAME_SIZE as usize);
    // SAFETY: the pointer is valid for the call.
    let status = unsafe { (boot.allocate_pages)(ANYWHERE, LOADER_DATA, pages, &mut address) };
    if status != SUCCESS || address == 0 {
        return None;
    }
    // SAFETY: the memory is ours from now on, and big enough.
    unsafe {
        ptr::write_bytes(address as *mut u8, 0, pages * FRAME_SIZE as usize);
        Some(slice::from_raw_parts_mut(address as *mut u8, size))
    }
}

fn load_whole(boot: &BootServices, file: &OpenFile, size: usize) -> Option<&'static [u8]> {
    let data = allocate(boot, size)?;
    let mut done = 0;
    while done < size {
        match file.read(&mut data[done..])? {
            0 => return None,
            more => done += more,
        }
    }
    Some(data)
}
