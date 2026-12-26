//! Puts the kernel onto a built-in disk, next to whatever is there.
//!
//! It only uses space that belongs to no partition, and gets two partitions
//! there: one that the firmware can start the kernel from, and one for files. If
//! the disk has these already, only what is on the first one gets replaced.

mod table;
mod test;

use crate::abi::{Error, InstallPlace};
use crate::boot::entry;
use crate::boot::uefi::Files;
use crate::drivers::disk::PARTITION_TYPE;
use crate::drivers::disk::parts::{self, FOR_STARTING, Part};
use crate::println;
use crate::storage::fat::{self, Medium, Volume};
use crate::storage::unofs::{Path, from_slice};
use crate::util::sync::{BootCell, SpinLock};
use table::{Partition, Range, State, Table};

/// What gets installed. All of it is in memory since the start.
static FILES: BootCell<Option<Files>> = BootCell::new(None);

/// This is too large for a stack. It also makes sure that only one task works on
/// the partitions.
static TABLE: SpinLock<Table> = SpinLock::new(Table::EMPTY);

const START_NAME: &str = "unoKernel start";
const FILES_NAME: &str = "unoKernel files";
/// Small ones cannot have FAT32, which some firmware insists on.
const START_SIZE: u64 = 300 * 1024 * 1024;
const LEAST_ROOM: u64 = 1024 * 1024 * 1024;
/// unoFS cannot use more.
const MOST_ROOM: u64 = 2 << 40;
/// Where the firmware looks if it has no boot entry.
const KERNEL_PATH: &str = "/EFI/BOOT/BOOTX64.EFI";

/// # Safety
/// Must be called once, before anything else here.
pub unsafe fn init(files: Files) {
    // SAFETY: nothing has read this yet.
    unsafe { *FILES.get_mut() = Some(files) };
}

/// What installing would do to a disk.
struct Plan {
    state: State,
    /// Both can be there already.
    start: Option<Partition>,
    has_files: bool,
    gap: Range,
}

impl Plan {
    fn new(disk: &mut impl Medium, table: &mut Table) -> Result<Self, Error> {
        let state = table.read(disk)?;
        let mut partitions = table.partitions(START_NAME);
        let start = partitions.find(|partition| {
            // Only this kernel makes partitions with this name. All others stay
            // as they are.
            partition.kind == FOR_STARTING && partition.is_named
        });
        let mut partitions = table.partitions(START_NAME);
        Ok(Self {
            state,
            start,
            has_files: partitions.any(|partition| partition.kind == PARTITION_TYPE),
            gap: table.largest_gap(),
        })
    }

    fn is_update(&self) -> bool {
        self.state == State::Good && self.start.is_some() && self.has_files
    }

    /// How much room both partitions would take, in bytes.
    fn room(&self, sector_size: usize) -> u64 {
        let most = if self.has_files {
            START_SIZE
        } else {
            MOST_ROOM
        };
        (self.gap.sectors * sector_size as u64).min(most)
    }

    fn check(&self, sector_size: usize) -> u32 {
        let least = if self.has_files {
            START_SIZE
        } else {
            LEAST_ROOM
        };
        match self.state {
            State::Other => InstallPlace::OTHER_TABLE,
            State::Damaged => InstallPlace::DAMAGED,
            _ if self.is_update() => InstallPlace::UPDATE,
            // Only half of it is there. Making another one would help nobody.
            _ if self.start.is_some() => InstallPlace::DAMAGED,
            _ if self.room(sector_size) < least => InstallPlace::NO_ROOM,
            _ => InstallPlace::READY,
        }
    }
}

/// Describes the built-in disk at a place, if there is one.
pub fn describe(number: usize) -> Result<Option<InstallPlace>, Error> {
    let Some((mut disk, model)) = parts::built_in(number) else {
        return Ok(None);
    };
    let mut table = TABLE.try_lock().ok_or(Error::AlreadyInUse)?;
    let plan = Plan::new(&mut disk, &mut table)?;
    let mut place = InstallPlace {
        id: disk.disk_id(),
        size: disk.sectors * disk.sector_size as u64,
        room: plan.room(disk.sector_size),
        state: plan.check(disk.sector_size),
        ..InstallPlace::EMPTY
    };
    let model = model.as_str().trim().as_bytes();
    let length = model.len().min(place.model.len());
    place.model[..length].copy_from_slice(&model[..length]);
    place.model_length = length as u32;
    Ok(Some(place))
}

/// How many places there are for disks, some of them empty.
pub const PLACES: usize = 8;

/// Installs the kernel on the disk with this number, or replaces the one that is
/// there. If `is_first`, the firmware starts it from now on without being asked.
pub fn install(id: u64, is_first: bool) -> Result<(), Error> {
    let files = (*FILES.get()).ok_or(Error::NotFound)?;
    let mut disks = (0..PLACES).filter_map(parts::built_in);
    let disk = disks.find(|(disk, _)| disk.disk_id() == id);
    let (mut disk, _) = disk.ok_or(Error::NotFound)?;
    let mut table = TABLE.try_lock().ok_or(Error::AlreadyInUse)?;
    let start = put_on(&mut disk, &mut table, &files, |disk: &Part, range| {
        disk.slice(range.first, range.sectors)
    })?;
    println!("install: the disk is ready");
    entry::add("unoKernel", &start.into(), is_first).map_err(|problem| {
        println!("install: {problem}");
        Error::Refused
    })
}

impl From<Partition> for entry::Place {
    fn from(partition: Partition) -> Self {
        Self {
            number: partition.number,
            first_sector: partition.range.first,
            sectors: partition.range.sectors,
            id: partition.id,
        }
    }
}

/// Does everything on the disk. Nothing refers to the new partitions until what
/// is on them is complete.
fn put_on<M: Medium, P: Medium>(
    disk: &mut M,
    table: &mut Table,
    files: &Files,
    slice: impl Fn(&M, Range) -> Option<P>,
) -> Result<Partition, Error> {
    let plan = Plan::new(disk, table)?;
    let sector_size = disk.sector_size();
    let part = |disk: &M, range| slice(disk, range).ok_or(Error::BadArgument);
    match plan.check(sector_size) {
        InstallPlace::READY => {}
        InstallPlace::UPDATE => {
            let start = plan.start.ok_or(Error::Damaged)?;
            fill(&mut part(disk, start.range)?, start.range, files)?;
            return Ok(start);
        }
        InstallPlace::NO_ROOM => return Err(Error::Full),
        InstallPlace::OTHER_TABLE => return Err(Error::NotFormatted),
        _ => return Err(Error::Damaged),
    }

    let start_range = Range {
        first: plan.gap.first,
        sectors: START_SIZE / sector_size as u64,
    };
    let start = table.add(FOR_STARTING, start_range, START_NAME)?;
    fill(&mut part(disk, start_range)?, start_range, files)?;
    if !plan.has_files {
        let all = plan.room(sector_size) / sector_size as u64;
        let range = Range {
            first: start_range.first + start_range.sectors,
            sectors: all - start_range.sectors,
        };
        table.add(PARTITION_TYPE, range, FILES_NAME)?;
        // Something old could be there. unoFS only uses what is empty.
        let mut part = part(disk, range)?;
        let step = (4096 / sector_size) as u64;
        for sector in (0..256 * step).step_by(step as usize) {
            part.write(sector, &[0; 4096])?;
        }
        part.flush()?;
    }
    table.write(disk)?;

    // What is on the disk now has to be what this meant to write.
    let plan = Plan::new(disk, table)?;
    let is_there = plan.is_update() && plan.start.is_some_and(|new| new.id == start.id);
    is_there.then_some(start).ok_or(Error::DeviceFailed)
}

/// Makes the partition that the kernel starts from.
fn fill<P: Medium>(part: &mut P, range: Range, files: &Files) -> Result<(), Error> {
    let kernel = files.kernel.ok_or(Error::NotFound)?;
    fat::format(part, range.first, b"UNOKERNEL  ")?;
    let mut volume = Volume::open(part)?.ok_or(Error::Damaged)?;
    for folder in ["/EFI", "/EFI/BOOT", "/programs", "/fonts", "/firmware"] {
        let path = Path::TOP.join(folder)?;
        let parent = volume.find(&path.parent())?;
        volume.make_folder(parent.chain, path.name(), now())?;
    }
    // Then again, to see that all of it arrived.
    for is_check in [false, true] {
        let mut handle = |path: &str, data: &[u8]| {
            let path = Path::TOP.join(path)?;
            if is_check {
                check(&mut volume, &path, data)
            } else {
                let folder = volume.find(&path.parent())?;
                let source = &mut from_slice(data);
                let length = data.len() as u64;
                volume.replace(folder.chain, path.name(), length, source, now())
            }
        };
        handle(KERNEL_PATH, kernel)?;
        handle("/autostart.txt", files.autostart)?;
        for program in files.programs {
            let mut path = Path::TOP.join("/programs")?;
            path = path.join(program.name.as_str())?;
            handle(path.as_str(), program.data)?;
        }
        if let Some(logo) = files.logo {
            handle("/logo.png", logo)?;
        }
        if let Some(letters) = files.letters {
            handle("/fonts/letters.bin", letters)?;
        }
        if let Some(firmware) = files.wifi_firmware {
            handle("/firmware/iwlwifi-cc-a0-77.ucode", firmware)?;
        }
        volume.forget();
    }
    Ok(())
}

fn check<P: Medium>(volume: &mut Volume<P>, path: &Path, data: &[u8]) -> Result<(), Error> {
    let item = volume.find(path)?;
    let mut buffer = [0; 4096];
    let mut is_right = item.size == data.len() as u64;
    for (i, part) in data.chunks(buffer.len()).enumerate() {
        let count = volume.read(&item, i as u64 * 4096, &mut buffer)?;
        is_right &= buffer[..count] == *part;
    }
    is_right.then_some(()).ok_or(Error::DeviceFailed)
}

fn now() -> u64 {
    crate::clock::seconds().unwrap_or(0)
}

pub fn self_test() {
    test::self_test();
}
