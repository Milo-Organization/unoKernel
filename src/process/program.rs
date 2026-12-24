//! Programs: finds them, and puts them in memory.
//!
//! They are ELF files in the `programs` folder of the disk that the kernel
//! started from. The firmware loads them, so this works on any kind of disk.

use crate::FRAMES;
use crate::abi::Error;
use crate::boot::uefi::ProgramFile;
use crate::cpu::paging::{Access, AddressSpace, MapError, PROGRAMS};
use crate::memory::frames::{FRAME_SIZE, FrameAllocator};
use crate::process::task::{self, Program};
use crate::util::sync::BootCell;
use crate::util::text::Text;

pub const MAX_ARGUMENT: usize = 256;

/// Memory that programs cannot take, so that the kernel can go on without it.
pub const RESERVED_FRAMES: u64 = 1024;

// Where the parts of a program are. Nothing is mapped between them.
const IMAGE: u64 = PROGRAMS.start;
const IMAGE_END: u64 = IMAGE + MAX_IMAGE;
pub const MEMORY: u64 = IMAGE + (1 << 32);
pub const MEMORY_END: u64 = STACK_END - (1 << 32);
const STACK_END: u64 = PROGRAMS.end - (1 << 32);
const STACK_SIZE: u64 = 256 * 1024;

/// Loading a file cannot be interrupted, so a damaged one must not be able to
/// ask for gigabytes. Programs can still add more memory while they run.
const MAX_IMAGE: u64 = 64 * 1024 * 1024;

static FILES: BootCell<&[ProgramFile]> = BootCell::new(&[]);

/// # Safety
/// Must be called once, before anything else here.
pub unsafe fn init(files: &'static [ProgramFile]) {
    // SAFETY: nothing has read this yet.
    unsafe { *FILES.get_mut() = files };
}

pub fn names() -> impl Iterator<Item = Text> {
    FILES.get().iter().map(|file| file.name)
}

/// Starts a program, and returns the number of its task.
pub fn start(name: &str, argument: &str, parent: Option<u64>) -> Result<u64, Error> {
    let file = FILES
        .get()
        .iter()
        .find(|file| file.name.as_str().eq_ignore_ascii_case(name))
        .ok_or(Error::NotFound)?;
    if argument.len() > MAX_ARGUMENT || !crate::cpu::timer::is_running() {
        return Err(Error::BadArgument);
    }
    let program = load(file.data, argument, &mut FRAMES.lock())?;
    task::add_program(file.name, parent, program)
}

/// Makes the memory of a new program.
fn load(file: &[u8], argument: &str, frames: &mut FrameAllocator) -> Result<Program, Error> {
    let mut space = AddressSpace::for_program(frames).map_err(|_| Error::OutOfMemory)?;
    match fill(&mut space, file, argument, frames) {
        Ok((entry, stack)) => Ok(Program {
            space,
            next_page: MEMORY,
            entry,
            stack,
            argument: (stack + 8, argument.len() as u64),
        }),
        Err(error) => {
            // SAFETY: nothing has used it.
            unsafe { space.free(frames) };
            Err(error)
        }
    }
}

/// Reads a little-endian number.
fn number<const N: usize>(file: &[u8], offset: u64) -> Result<u64, Error> {
    let bytes = usize::try_from(offset)
        .ok()
        .and_then(|offset| file.get(offset..)?.get(..N))
        .ok_or(Error::BadProgram)?;
    let mut number = [0; 8];
    number[..N].copy_from_slice(bytes);
    Ok(u64::from_le_bytes(number))
}

// The kinds of segments.
const LOAD: u64 = 1;
const DYNAMIC: u64 = 2;
const INTERPRETER: u64 = 3;

struct Segment {
    kind: u64,
    flags: u64,
    /// Where it is in the file.
    offset: u64,
    address: u64,
    size_in_file: u64,
    size: u64,
}

fn segments(file: &[u8]) -> Result<impl Iterator<Item = Result<Segment, Error>>, Error> {
    let start = number::<8>(file, 32)?;
    let count = number::<2>(file, 56)?;
    if number::<2>(file, 54)? != 56 {
        return Err(Error::BadProgram);
    }
    Ok((0..count).map(move |i| {
        let start = start.checked_add(i * 56).ok_or(Error::BadProgram)?;
        // Any overflow below leads outside of the file, and stops there.
        let field = |offset| number::<8>(file, start.saturating_add(offset));
        Ok(Segment {
            kind: number::<4>(file, start)?,
            flags: number::<4>(file, start.saturating_add(4))?,
            offset: field(8)?,
            address: field(16)?,
            size_in_file: field(32)?,
            size: field(40)?,
        })
    }))
}

/// Loads the file and adds a stack. Returns the entry point and the top of the
/// stack, which has the argument above it.
fn fill(
    space: &mut AddressSpace,
    file: &[u8],
    argument: &str,
    frames: &mut FrameAllocator,
) -> Result<(u64, u64), Error> {
    const EXECUTABLE: u64 = 2;
    /// Can be loaded at any address, which is what Rust makes by default.
    const MOVABLE: u64 = 3;

    // 64-bit, little-endian, and for this kind of processor.
    if !file.starts_with(b"\x7FELF\x02\x01\x01") || number::<2>(file, 18)? != 62 {
        return Err(Error::BadProgram);
    }
    let base = match number::<2>(file, 16)? {
        EXECUTABLE => 0,
        MOVABLE => IMAGE,
        _ => return Err(Error::BadProgram),
    };
    let in_image = |address: u64, size: u64| {
        let start = address.checked_add(base).ok_or(Error::BadProgram)?;
        let end = start.checked_add(size).ok_or(Error::BadProgram)?;
        if start < IMAGE || end > IMAGE_END {
            return Err(Error::BadProgram);
        }
        Ok(start..end)
    };

    let mut dynamic = None;
    for segment in segments(file)? {
        let segment = segment?;
        match segment.kind {
            LOAD => {
                let span = in_image(segment.address, segment.size)?;
                load_segment(space, file, &segment, span, frames)?;
            }
            DYNAMIC => dynamic = Some(segment),
            // It needs a loader of its own, and libraries.
            INTERPRETER => return Err(Error::BadProgram),
            _ => {}
        }
    }
    if let Some(dynamic) = dynamic {
        relocate(space, file, &dynamic, base, in_image)?;
    }

    for page in (STACK_END - STACK_SIZE..STACK_END).step_by(FRAME_SIZE as usize) {
        add_page(space, page, Access::ReadWrite, frames)?;
    }
    let argument_start = (STACK_END - argument.len() as u64) & !15;
    space.fill_program(argument_start, argument.as_bytes())?;

    let entry = in_image(number::<8>(file, 24)?, 1)?.start;
    // Functions expect the address to return to on the stack. This has none, so
    // the zero there makes the program crash if it tries to return.
    Ok((entry, argument_start - 8))
}

fn add_page(
    space: &mut AddressSpace,
    page: u64,
    access: Access,
    frames: &mut FrameAllocator,
) -> Result<(), Error> {
    if (frames.free_frames() as u64) < RESERVED_FRAMES {
        return Err(Error::OutOfMemory);
    }
    space
        .add_program_page(page, access, frames)
        .map_err(|error| match error {
            MapError::OutOfMemory => Error::OutOfMemory,
            _ => Error::BadProgram,
        })
}

fn load_segment(
    space: &mut AddressSpace,
    file: &[u8],
    segment: &Segment,
    span: core::ops::Range<u64>,
    frames: &mut FrameAllocator,
) -> Result<(), Error> {
    const EXECUTE: u64 = 1;
    const WRITE: u64 = 2;

    let access = match (segment.flags & WRITE != 0, segment.flags & EXECUTE != 0) {
        (true, true) => return Err(Error::BadProgram),
        (true, false) => Access::ReadWrite,
        (false, true) => Access::Execute,
        (false, false) => Access::ReadOnly,
    };
    let data = usize::try_from(segment.offset)
        .ok()
        .and_then(|offset| file.get(offset..)?.get(..segment.size_in_file as usize))
        .filter(|_| segment.size_in_file <= segment.size)
        .ok_or(Error::BadProgram)?;
    let first = span.start / FRAME_SIZE * FRAME_SIZE;
    for page in (first..span.end).step_by(FRAME_SIZE as usize) {
        add_page(space, page, access, frames)?;
    }
    space.fill_program(span.start, data)
}

/// Adds the address where the program is to every place that needs it.
fn relocate(
    space: &mut AddressSpace,
    file: &[u8],
    dynamic: &Segment,
    base: u64,
    in_image: impl Fn(u64, u64) -> Result<core::ops::Range<u64>, Error>,
) -> Result<(), Error> {
    const END: u64 = 0;
    const NEEDS_LIBRARY: u64 = 1;
    const TABLE: u64 = 7;
    const TABLE_SIZE: u64 = 8;
    const COMPACT_TABLE: u64 = 36;
    /// The only kind that programs without libraries have.
    const RELATIVE: u64 = 8;

    let (mut table, mut size) = (0, 0);
    for i in 0..dynamic.size_in_file / 16 {
        let entry = dynamic.offset.saturating_add(i * 16);
        let value = number::<8>(file, entry.saturating_add(8))?;
        match number::<8>(file, entry)? {
            END => break,
            NEEDS_LIBRARY | COMPACT_TABLE => return Err(Error::BadProgram),
            TABLE => table = value,
            TABLE_SIZE => size = value,
            _ => {}
        }
    }
    let table = in_image(table, size)?;
    for entry in table.step_by(24) {
        let mut fields = [0; 24];
        space.read_program(entry, &mut fields)?;
        let address = number::<8>(&fields, 0)?;
        if number::<8>(&fields, 8)? != RELATIVE {
            return Err(Error::BadProgram);
        }
        let value = base.wrapping_add(number::<8>(&fields, 16)?);
        space.write_program(in_image(address, 8)?.start, &value.to_le_bytes())?;
    }
    Ok(())
}

/// Runs the test program, which checks from the outside what it is allowed to do.
pub fn self_test() {
    use crate::abi::Ending;
    use crate::cpu::{processors, timer};

    let run = |argument: &str| {
        let id = start("test", argument, Some(task::current_id())).expect("it can start");
        task::wait_for_program(id)
    };
    // The first run makes page tables that stay.
    assert_eq!(run(""), Ok(Ending::Exited(0)));
    let free = FRAMES.lock().free_frames();
    assert_eq!(run(""), Ok(Ending::Exited(0)));
    assert_eq!(run("exit"), Ok(Ending::Exited(7)));

    // Everything that a program must not be able to do.
    for crime in [
        "read-null",
        "read-kernel",
        "write-kernel",
        "write-code",
        "run-data",
        "run-stack",
        "use-port",
        "stop-interrupts",
        "halt",
        "read-tables",
        "breakpoint",
        "invalid",
        "return",
        "overflow",
    ] {
        assert_eq!(run(crime), Ok(Ending::Crashed), "{crime}");
    }

    // A program that never gives way can still be interrupted and stopped.
    let me = Some(task::current_id());
    let ids = [(); 3].map(|()| start("test", "forever", me).expect("it can start"));
    let before = timer::milliseconds();
    task::sleep(100);
    assert!(timer::milliseconds() < before + 300);
    // This task needs a processor too, and leaves the others to them. Tasks of
    // the kernel can take their place for a moment.
    let expected = ids.len().min(processors::count() - 1);
    let count_running = || {
        let tasks = task::describe_all().into_iter().flatten();
        tasks
            .filter(|task| task.is_program && task.processor.is_some())
            .count()
    };
    assert!(task::poll_for(500, || count_running() >= expected));
    for id in ids {
        assert_eq!(task::stop(id, me), Ok(()));
        assert_eq!(task::wait_for_program(id), Ok(Ending::Stopped));
        assert_eq!(task::wait_for_program(id), Err(Error::NotFound));
    }
    // So can one that waits.
    let id = start("test", "sleep", me).expect("it can start");
    task::sleep(30);
    assert_eq!(task::stop(id, me), Ok(()));
    assert_eq!(task::wait_for_program(id), Ok(Ending::Stopped));

    // It runs out of places at some point, and gets them all back.
    let mut ids = [None; crate::cpu::MAX_TASKS];
    for id in &mut ids {
        *id = start("test", "sleep", me).ok();
    }
    assert!(ids[0].is_some() && ids[crate::cpu::MAX_TASKS - 1].is_none());
    for id in ids.into_iter().flatten() {
        assert_eq!(task::stop(id, me), Ok(()));
        assert_eq!(task::wait_for_program(id), Ok(Ending::Stopped));
    }
    assert_eq!(start("missing", "", me), Err(Error::NotFound));
    assert_eq!(FRAMES.lock().free_frames(), free, "memory was lost");

    test_damaged_files();
    assert_eq!(FRAMES.lock().free_frames(), free, "memory was lost");
}

/// Cuts a program off, and changes its headers, to see that `load` stays in
/// bounds. Some changes do no harm, so only the ones that must fail are checked.
fn test_damaged_files() {
    static COPY: crate::util::sync::SpinLock<[u8; 256 * 1024]> =
        crate::util::sync::SpinLock::new([0; 256 * 1024]);

    let files = FILES.get();
    let file = files.iter().find(|file| file.name.as_str() == "hello");
    let file = file.expect("there is a small program").data;
    let mut copy = COPY.lock();
    let copy = &mut copy[..file.len()];
    copy.copy_from_slice(file);
    let mut frames = FRAMES.lock();
    let mut try_loading = |data: &[u8]| {
        load(data, "", &mut frames).map(|program| {
            // SAFETY: it never ran.
            unsafe { program.space.free(&mut frames) };
        })
    };
    assert_eq!(try_loading(copy), Ok(()));
    for length in [0, 1, 16, 63, 64, 100, 200] {
        assert!(try_loading(&copy[..length]).is_err(), "length {length}");
    }
    for offset in 0..64 + 56 * 8 {
        for value in [0, 0x7F, 0xFF] {
            let before = core::mem::replace(&mut copy[offset], value);
            let _ = try_loading(copy);
            copy[offset] = before;
        }
    }
    assert_eq!(try_loading(copy), Ok(()));
}
