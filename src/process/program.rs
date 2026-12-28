//! Programs: finds them, and puts them in memory.
//!
//! They are ELF files. Some are in the `programs` folder of the disk that the
//! kernel started from. The firmware loads those, so this works on any kind of
//! disk. All others are files in unoFS.

use crate::FRAMES;
use crate::abi::Error;
use crate::boot::uefi::ProgramFile;
use crate::cpu::paging::{Access, AddressSpace, MapError, PROGRAMS};
use crate::memory::frames::FRAME_SIZE;
use crate::process::task::{self, Program, Root};
use crate::storage::files;
use crate::storage::unofs::{self, Path};
use crate::users::sudo;
use crate::util::sync::BootCell;
use crate::util::text::Text;

pub const MAX_ARGUMENT: usize = 1024;
/// The folder for programs that people have added.
const FOLDER: &str = "/programs";

/// Memory that programs cannot take, so that the kernel can go on without it.
pub const RESERVED_FRAMES: u64 = 1024;

// Where the parts of a program are. Nothing is mapped between them.
const IMAGE: u64 = PROGRAMS.start;
const IMAGE_END: u64 = IMAGE + MAX_IMAGE;
pub const MEMORY: u64 = IMAGE + (1 << 32);
pub const MEMORY_END: u64 = STACK_END - (1 << 32);
/// How many could ever fit there.
pub const MOST_PAGES: u64 = (MEMORY_END - MEMORY) / FRAME_SIZE;
const STACK_END: u64 = PROGRAMS.end - (1 << 32);
/// What a program starts with. It gets more when it needs that.
const STACK_SIZE: u64 = 64 * 1024;
const MAX_STACK: u64 = 8 * 1024 * 1024;

/// Programs can still add more memory while they run.
const MAX_IMAGE: u64 = 1024 * 1024 * 1024;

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

/// Where the contents of a program come from.
#[derive(Clone, Copy)]
enum File<'a> {
    Loaded(&'a [u8]),
    Stored(&'a Path),
}

impl File<'_> {
    /// Fills the buffer from an offset in the file. All of it has to be there.
    fn read(&self, offset: u64, buffer: &mut [u8]) -> Result<(), Error> {
        match self {
            Self::Loaded(data) => {
                let data = usize::try_from(offset)
                    .ok()
                    .and_then(|offset| data.get(offset..)?.get(..buffer.len()))
                    .ok_or(Error::BadProgram)?;
                buffer.copy_from_slice(data);
            }
            Self::Stored(path) => {
                if files::read(path, offset, buffer)? < buffer.len() {
                    return Err(Error::BadProgram);
                }
            }
        }
        Ok(())
    }

    /// Reads a little-endian number.
    fn number<const N: usize>(&self, offset: u64) -> Result<u64, Error> {
        let mut number = [0; 8];
        self.read(offset, &mut number[..N])?;
        Ok(u64::from_le_bytes(number))
    }
}

/// Starts a program, and returns the number of its task. A name with a slash is
/// a path. Others can be on the disk that the kernel started from, or in the
/// folder for programs.
///
/// The program uses the channel `terminal` instead of the screen, or the one of
/// the program that starts it.
pub fn start(
    name: &str,
    argument: &str,
    parent: Option<u64>,
    terminal: Option<u64>,
) -> Result<u64, Error> {
    let (name, program) = prepare(name, argument, terminal)?;
    task::add_program(name, parent, program, Root::AsBefore)
}

/// The same, but the program gets root, if the person agrees. It is in memory
/// before they get asked, so it cannot change after that.
pub fn start_sudo(name: &str, argument: &str, parent: Option<u64>) -> Result<u64, Error> {
    let (name, program) = prepare(name, argument, None)?;
    let start = sudo::Start {
        name: name.as_str(),
        origin: program.origin.as_ref(),
    };
    if let Err(error) = sudo::ask(Some(start), argument) {
        // SAFETY: it never ran.
        unsafe { program.space.free(&mut FRAMES.lock()) };
        return Err(error);
    }
    task::add_program(name, parent, program, Root::Gets)
}

/// The same for a program that came with the system. It works for root, whoever
/// starts it, and nobody waits for it.
pub fn start_background(name: &str, argument: &str) -> Result<u64, Error> {
    let mut files = FILES.get().iter();
    if !files.any(|file| file.name.as_str().eq_ignore_ascii_case(name)) {
        return Err(Error::NotFound);
    }
    let (name, mut program) = prepare(name, argument, None)?;
    program.terminal = None;
    task::add_program(name, None, program, Root::Is)
}

/// Where a program is that did not come with the system.
pub fn path_of(name: &str) -> Result<Path, Error> {
    let folder = if name.contains('/') {
        task::folder()
    } else {
        Path::TOP.join(FOLDER)?
    };
    folder.join(name)
}

/// Android apps begin like this, as all ZIP archives do.
const APP_START: &[u8] = b"PK\x03\x04";
/// The program that runs them.
const APP_RUNNER: &str = "android";

/// Puts a program from a file in memory. For an Android app, that is the program
/// that runs it. It gets the path instead of an argument, but it still counts as the
/// app, so that every app has limits of its own.
fn load_stored(path: &Path, argument: &str) -> Result<Program, Error> {
    let mut start = [0; APP_START.len()];
    if files::read(path, 0, &mut start)? < start.len() || start != APP_START {
        return load(File::Stored(path), argument);
    }
    let mut files = FILES.get().iter();
    let runner = files.find(|file| file.name.as_str().eq_ignore_ascii_case(APP_RUNNER));
    let runner = runner.ok_or(Error::BadProgram)?;
    load(File::Loaded(runner.data), path.as_str())
}

/// Finds a program and puts it in memory.
fn prepare(name: &str, argument: &str, terminal: Option<u64>) -> Result<(Text, Program), Error> {
    if argument.len() > MAX_ARGUMENT || !crate::cpu::timer::is_running() {
        return Err(Error::BadArgument);
    }
    let mut files = FILES.get().iter();
    let (name, mut program) = match files.find(|file| file.name.as_str().eq_ignore_ascii_case(name))
    {
        Some(file) => (file.name, load(File::Loaded(file.data), argument)?),
        None => {
            let path = path_of(name)?;
            let program = load_stored(&path, argument);
            let mut program = program.map_err(|error| match error {
                // Without a disk, there is no such program either.
                Error::NoStorage | Error::NotFormatted => Error::NotFound,
                Error::IsAFolder => Error::BadProgram,
                error => error,
            })?;
            program.origin = Some(path);
            (Text::new(path.name().chars()), program)
        }
    };
    let own_terminal = || task::with_program(|program| program.terminal).ok()?;
    program.terminal = terminal.or_else(own_terminal);
    Ok((name, program))
}

/// Makes the memory of a new program.
fn load(file: File, argument: &str) -> Result<Program, Error> {
    let space = AddressSpace::for_program(&mut FRAMES.lock());
    let mut space = space.map_err(|_| Error::OutOfMemory)?;
    match fill(&mut space, file, argument) {
        Ok((entry, stack)) => Ok(Program {
            space,
            first_free: MEMORY,
            is_growing: false,
            entry,
            stack,
            argument: (stack + 8, argument.len() as u64),
            terminal: None,
            wants_events: false,
            takes_stop: false,
            letters: None,
            origin: None,
        }),
        Err(error) => {
            // SAFETY: nothing has used it.
            unsafe { space.free(&mut FRAMES.lock()) };
            Err(error)
        }
    }
}

/// Adds the pages of the stack that a range of addresses is in, if they are
/// missing. Returns whether there were any like that.
pub fn add_stack(address: u64, length: u64) -> bool {
    const LOWEST: u64 = STACK_END - MAX_STACK;
    let end = address.saturating_add(length).min(STACK_END);
    let first = address.max(LOWEST) / FRAME_SIZE * FRAME_SIZE;
    if first >= end {
        return false;
    }
    let result = task::with_program(|program| {
        let mut was_missing = false;
        for page in (first..end).step_by(FRAME_SIZE as usize) {
            if program.space.look_up(page).is_none() {
                add_page(&mut program.space, page, Access::ReadWrite)?;
                was_missing = true;
            }
        }
        Ok::<_, Error>(was_missing)
    });
    matches!(result, Ok(Ok(true)))
}

/// While this exists, no other thread of the program can add memory.
pub struct Growth {
    /// Where the program has room for the new pages.
    pub address: u64,
    size: u64,
}

impl Growth {
    /// Waits for other threads, and finds free addresses.
    pub fn start(pages: u64) -> Result<Self, Error> {
        let size = pages
            .checked_mul(FRAME_SIZE)
            .filter(|&size| size > 0 && size <= MEMORY_END - MEMORY)
            .ok_or(Error::BadArgument)?;
        let mut result = Ok(());
        let begin = || {
            let is_free =
                task::with_program(|program| !core::mem::replace(&mut program.is_growing, true));
            result = is_free.map(|_| ());
            is_free.unwrap_or(true)
        };
        if !task::wait_for(None, begin) {
            return Err(Error::Stopping);
        }
        result?;
        // From here on, dropping it lets the others go on.
        let mut growth = Self { address: 0, size };
        growth.address = task::with_program(|program| {
            program
                .space
                .find_free(program.first_free..MEMORY_END, size)
        })?
        .ok_or(Error::OutOfMemory)?;
        Ok(growth)
    }

    /// Remembers that the addresses are in use now.
    pub fn finish(self) {
        let _ = task::with_program(|program| {
            if program.first_free == self.address {
                program.first_free += self.size;
            }
        });
    }
}

impl Drop for Growth {
    fn drop(&mut self) {
        let _ = task::with_program(|program| program.is_growing = false);
        // Only other threads could be waiting for this.
        if task::has_threads() {
            task::notify();
        }
    }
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

fn segments(file: File) -> Result<impl Iterator<Item = Result<Segment, Error>>, Error> {
    let start = file.number::<8>(32)?;
    let count = file.number::<2>(56)?;
    if file.number::<2>(54)? != 56 {
        return Err(Error::BadProgram);
    }
    Ok((0..count).map(move |i| {
        let start = start.checked_add(i * 56).ok_or(Error::BadProgram)?;
        // Any overflow below leads outside of the file, and stops there.
        let field = |offset| file.number::<8>(start.saturating_add(offset));
        Ok(Segment {
            kind: file.number::<4>(start)?,
            flags: file.number::<4>(start.saturating_add(4))?,
            offset: field(8)?,
            address: field(16)?,
            size_in_file: field(32)?,
            size: field(40)?,
        })
    }))
}

/// Loads the file and adds a stack. Returns the entry point and the top of the
/// stack, which has the argument above it.
fn fill(space: &mut AddressSpace, file: File, argument: &str) -> Result<(u64, u64), Error> {
    const EXECUTABLE: u64 = 2;
    /// Can be loaded at any address, which is what Rust makes by default.
    const MOVABLE: u64 = 3;

    // 64-bit, little-endian, and for this kind of processor.
    let mut start = [0; 7];
    file.read(0, &mut start)?;
    if &start != b"\x7FELF\x02\x01\x01" || file.number::<2>(18)? != 62 {
        return Err(Error::BadProgram);
    }
    let base = match file.number::<2>(16)? {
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
                load_segment(space, file, &segment, span)?;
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
        add_page(space, page, Access::ReadWrite)?;
    }
    let argument_start = (STACK_END - argument.len() as u64) & !15;
    space.fill_program(argument_start, argument.as_bytes())?;

    let entry = in_image(file.number::<8>(24)?, 1)?.start;
    // Functions expect the address to return to on the stack. This has none, so
    // the zero there makes the program crash if it tries to return.
    Ok((entry, argument_start - 8))
}

fn add_page(space: &mut AddressSpace, page: u64, access: Access) -> Result<(), Error> {
    let mut frames = FRAMES.lock();
    if (frames.free_frames() as u64) < RESERVED_FRAMES {
        return Err(Error::OutOfMemory);
    }
    space
        .add_program_page(page, access, &mut frames)
        .map_err(|error| match error {
            MapError::OutOfMemory => Error::OutOfMemory,
            _ => Error::BadProgram,
        })
}

fn load_segment(
    space: &mut AddressSpace,
    file: File,
    segment: &Segment,
    span: core::ops::Range<u64>,
) -> Result<(), Error> {
    const EXECUTE: u64 = 1;
    const WRITE: u64 = 2;

    let access = match (segment.flags & WRITE != 0, segment.flags & EXECUTE != 0) {
        (true, true) => return Err(Error::BadProgram),
        (true, false) => Access::ReadWrite,
        (false, true) => Access::Execute,
        (false, false) => Access::ReadOnly,
    };
    if segment.size_in_file > segment.size {
        return Err(Error::BadProgram);
    }
    segment
        .offset
        .checked_add(segment.size_in_file)
        .ok_or(Error::BadProgram)?;
    let first = span.start / FRAME_SIZE * FRAME_SIZE;
    for page in (first..span.end).step_by(FRAME_SIZE as usize) {
        add_page(space, page, access)?;
        give_way_after(page - first)?;
    }
    let mut buffer = [0; FRAME_SIZE as usize];
    let mut done = 0;
    while done < segment.size_in_file {
        // Going on at the start of a block means reading each of them once.
        let offset = segment.offset + done;
        let whole = FRAME_SIZE - offset % FRAME_SIZE;
        let part = &mut buffer[..whole.min(segment.size_in_file - done) as usize];
        file.read(offset, part)?;
        space.fill_program(span.start + done, part)?;
        done += part.len() as u64;
        give_way_after(done / FRAME_SIZE * FRAME_SIZE)?;
    }
    Ok(())
}

/// Lets others run once for every MiB of work.
fn give_way_after(done: u64) -> Result<(), Error> {
    if done > 0 && done.is_multiple_of(1 << 20) {
        task::give_way();
        if task::is_stopping() {
            return Err(Error::Stopping);
        }
    }
    Ok(())
}

/// Adds the address where the program is to every place that needs it.
fn relocate(
    space: &mut AddressSpace,
    file: File,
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
        let value = file.number::<8>(entry.saturating_add(8))?;
        match file.number::<8>(entry)? {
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
        let fields = File::Loaded(&fields);
        let address = fields.number::<8>(0)?;
        if fields.number::<8>(8)? != RELATIVE {
            return Err(Error::BadProgram);
        }
        let value = base.wrapping_add(fields.number::<8>(16)?);
        space.write_program(in_image(address, 8)?.start, &value.to_le_bytes())?;
    }
    Ok(())
}

/// Runs the test program, which checks from the outside what it is allowed to do.
pub fn self_test() {
    use crate::abi::Ending;
    use crate::cpu::{processors, timer};

    let run = |argument: &str| {
        let me = Some(task::current_id());
        let id = start("test", argument, me, None).expect("it can start");
        task::wait_for_program(id)
    };
    // The first run makes page tables that stay.
    assert_eq!(run(""), Ok(Ending::Exited(0)));
    let free = FRAMES.lock().free_frames();
    assert_eq!(run(""), Ok(Ending::Exited(0)));
    assert_eq!(run("exit"), Ok(Ending::Exited(7)));
    assert_eq!(run("thread-exit"), Ok(Ending::Exited(8)));
    assert_eq!(run("stack"), Ok(Ending::Exited(9)));

    // Parts of the kernel can end too, for example without their device.
    extern "sysv64" fn end() -> ! {
        task::finish(Ending::Exited(0));
    }
    let id = task::add_kernel_task("end", end).expect("there is room");
    let is_gone = || task::describe_all().all(|task| task.id != id);
    assert!(task::poll_for(5_000, is_gone));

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
        "thread-crash",
        "thread-overflow",
        "use-released",
        "use-detached",
    ] {
        assert_eq!(run(crime), Ok(Ending::Crashed), "{crime}");
    }

    // A program that never gives way can still be interrupted and stopped.
    let me = Some(task::current_id());
    let ids = [(); 3].map(|()| start("test", "forever", me, None).expect("it can start"));
    let before = timer::milliseconds();
    task::sleep(100);
    assert!(timer::milliseconds() < before + 300);
    // This task needs a processor too, and leaves the others to them. Tasks of
    // the kernel can take their place for a moment.
    let expected = ids.len().min(processors::count() - 1);
    let count_running = || {
        let tasks = task::describe_all();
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
    let id = start("test", "sleep", me, None).expect("it can start");
    task::sleep(30);
    assert_eq!(task::stop(id, me), Ok(()));
    assert_eq!(task::wait_for_program(id), Ok(Ending::Stopped));

    // It runs out of places at some point, and gets them all back.
    let mut ids = [None; crate::cpu::MAX_TASKS];
    for id in &mut ids {
        *id = start("test", "sleep", me, None).ok();
    }
    assert!(ids[0].is_some() && ids[crate::cpu::MAX_TASKS - 1].is_none());
    for id in ids.into_iter().flatten() {
        assert_eq!(task::stop(id, me), Ok(()));
        assert_eq!(task::wait_for_program(id), Ok(Ending::Stopped));
    }
    assert_eq!(start("missing", "", me, None), Err(Error::NotFound));
    test_stored_files(me);
    assert_eq!(FRAMES.lock().free_frames(), free, "memory was lost");

    test_damaged_files();
    assert_eq!(FRAMES.lock().free_frames(), free, "memory was lost");
}

/// Runs a program that is in unoFS.
fn test_stored_files(me: Option<u64>) {
    use crate::abi::Ending;

    let files = FILES.get();
    let file = files.iter().find(|file| file.name.as_str() == "test");
    let data = file.expect("it is there").data;
    let path = |path: &str| Path::TOP.join(path).expect("this is a path");
    files::make_folder(&path(FOLDER)).expect("there is room");
    let stored = path("/programs/stored");
    let length = data.len() as u64;
    files::replace(&stored, length, &mut unofs::from_slice(data)).expect("there is room");
    for name in ["stored", "/programs/stored", "programs/STORED"] {
        let id = start(name, "exit", me, None).expect("it can start");
        assert_eq!(task::wait_for_program(id), Ok(Ending::Exited(7)), "{name}");
    }
    // Only the first half of it.
    let half = &mut unofs::from_slice(&data[..data.len() / 2]);
    files::replace(&stored, length / 2, half).expect("there is room");
    let result = start("stored", "exit", me, None);
    assert_eq!(result, Err(Error::BadProgram));
    assert_eq!(start("/programs", "", me, None), Err(Error::BadProgram));
    assert_eq!(start("/missing", "", me, None), Err(Error::NotFound));
    files::remove(&stored).expect("it is there");
    files::remove(&path(FOLDER)).expect("it is empty");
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
    let try_loading = |data: &[u8]| {
        load(File::Loaded(data), "").map(|program| {
            // SAFETY: it never ran.
            unsafe { program.space.free(&mut FRAMES.lock()) };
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
