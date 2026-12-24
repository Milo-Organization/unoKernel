//! Disks, and the part of them that programs can store things in.
//!
//! Disks can hold other systems and people's files, so the kernel only ever
//! writes to a partition that is marked as its own.

mod nvme;
mod sata;

use crate::abi::{BLOCK_SIZE, Error};
use crate::pci::{self, SharedPage};
use crate::sync::{BootCell, SpinGuard, SpinLock};
use crate::text::Text;
use crate::{println, task};

const MAX_DISKS: usize = 8;

/// The type of a partition for unoKernel, as it is on the disk. Written the
/// usual way it is 756E6F4B-6572-4E65-AC2D-73746F726167.
const PARTITION_TYPE: [u8; 16] = *b"KonureeN\xAC-storag";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// From the disk to memory.
    Read,
    Write,
}

/// What a driver has to offer.
enum Drive {
    Sata(sata::Drive),
    Nvme(nvme::Drive),
}

/// What a driver finds out about a disk.
struct Properties {
    model: Text,
    sectors: u64,
    sector_size: usize,
}

struct Disk {
    drive: Drive,
    properties: Properties,
    page: SharedPage,
    /// It did not answer in time. It could still do so later and change the
    /// shared page, so nothing uses the disk any more.
    is_lost: bool,
}

/// A partition that belongs to the kernel.
#[derive(Clone, Copy, Debug)]
struct Storage {
    disk: usize,
    first_sector: u64,
    blocks: u64,
}

static DISKS: SpinLock<[Option<Disk>; MAX_DISKS]> = SpinLock::new([const { None }; MAX_DISKS]);
static STORAGE: BootCell<Option<Storage>> = BootCell::new(None);

/// Drivers wait for their disk while they have this lock, and other tasks can
/// run in that time, so just waiting for it would be forever.
fn lock_disks() -> SpinGuard<'static, [Option<Disk>; MAX_DISKS]> {
    loop {
        if let Some(disks) = DISKS.try_lock() {
            return disks;
        }
        task::give_way();
    }
}

impl Disk {
    fn new(drive: Drive, properties: Properties, page: SharedPage) -> Result<Self, &'static str> {
        if !matches!(properties.sector_size, 512 | 4096) {
            return Err("its sectors have an unusual size");
        }
        if properties.sectors == 0 {
            return Err("it is empty");
        }
        Ok(Self {
            drive,
            properties,
            page,
            is_lost: false,
        })
    }

    /// Moves up to a page between the disk and the shared page.
    fn transfer(&mut self, sector: u64, size: usize, direction: Direction) -> Result<(), Error> {
        let sectors = size.div_ceil(self.properties.sector_size) as u64;
        let end = sector.checked_add(sectors).ok_or(Error::BadArgument)?;
        if end > self.properties.sectors || size > BLOCK_SIZE {
            return Err(Error::BadArgument);
        }
        if self.is_lost {
            return Err(Error::DeviceFailed);
        }
        let page = self.page.address();
        let sectors = sectors as u16;
        let result = match &mut self.drive {
            Drive::Sata(drive) => drive.transfer(sector, sectors, page, direction),
            Drive::Nvme(drive) => drive.transfer(sector, sectors, page, direction),
        };
        self.check(result)
    }

    /// Makes the disk save what it only has in its cache.
    fn flush(&mut self) -> Result<(), Error> {
        let result = match &mut self.drive {
            Drive::Sata(drive) => drive.flush(),
            Drive::Nvme(drive) => drive.flush(),
        };
        self.check(result)
    }

    fn check(&mut self, result: Result<(), Failure>) -> Result<(), Error> {
        self.is_lost |= result == Err(Failure::NoAnswer);
        result.map_err(|_| Error::DeviceFailed)
    }

    /// Reads up to a page.
    fn read(&mut self, sector: u64, buffer: &mut [u8]) -> Result<(), Error> {
        self.transfer(sector, buffer.len(), Direction::Read)?;
        self.page.copy_to(buffer);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    NoAnswer,
    /// The disk says that it did not work.
    Refused,
}

impl From<Failure> for &'static str {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::NoAnswer => "it does not answer",
            Failure::Refused => "it reports an error",
        }
    }
}

/// Finds all disks, and the partition to store things in.
///
/// # Safety
/// Must be called once, with tasks and the timer running.
pub unsafe fn init() {
    let mut disks = lock_disks();
    let mut count = 0;
    let mut add = |disk: Result<Disk, &'static str>| match disk {
        Ok(disk) if count < MAX_DISKS => {
            disks[count] = Some(disk);
            count += 1;
        }
        Ok(_) => println!("disk: left out, because there are too many"),
        Err(problem) => println!("disk: not usable, {problem}"),
    };
    for device in pci::devices() {
        // SAFETY: only these drivers use devices of these kinds.
        unsafe {
            match device.kind() {
                sata::KIND => sata::find_disks(&device, &mut add),
                nvme::KIND => add(nvme::open(&device)),
                _ => {}
            }
        }
    }

    let storage = (0..count).find_map(|i| find_storage(i, disks[i].as_mut()?));
    // SAFETY: this runs once, and nothing reads it before.
    unsafe { *STORAGE.get_mut() = storage };
    match storage {
        Some(storage) => println!(
            "disks: {count}, with {} KiB for programs on disk {}",
            storage.blocks * BLOCK_SIZE as u64 / 1024,
            storage.disk + 1
        ),
        None => println!("disks: {count}, but none has a partition for unoKernel"),
    }
}

/// Calculates the checksum that partition tables use, a part at a time.
fn add_to_checksum(checksum: u32, data: &[u8]) -> u32 {
    data.iter().fold(checksum, |checksum, &byte| {
        (0..8).fold(checksum ^ u32::from(byte), |checksum, _| {
            checksum >> 1 ^ if checksum & 1 != 0 { 0xEDB8_8320 } else { 0 }
        })
    })
}

fn checksum(data: &[u8]) -> u32 {
    !add_to_checksum(u32::MAX, data)
}

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().expect("four bytes"))
}

fn u64_at(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset + 8].try_into().expect("eight bytes"))
}

/// The parts of a partition table's header that say where the rest is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct TableHeader {
    first_usable: u64,
    last_usable: u64,
    entries: u64,
    entry_count: usize,
    entry_size: usize,
    entries_checksum: u32,
}

/// Checks the header of a GUID partition table, which is in the second sector.
fn parse_header(sector: &[u8], sectors: u64) -> Option<TableHeader> {
    const SIZE: usize = 92;
    let size = u32_at(sector, 12) as usize;
    if &sector[..8] != b"EFI PART" || !(SIZE..=512).contains(&size) {
        return None;
    }
    let mut copy = [0; 512];
    copy.copy_from_slice(&sector[..512]);
    copy[16..20].fill(0); // the checksum does not cover itself
    if checksum(&copy[..size]) != u32_at(sector, 16) || u64_at(sector, 24) != 1 {
        return None;
    }
    let header = TableHeader {
        first_usable: u64_at(sector, 40),
        last_usable: u64_at(sector, 48),
        entries: u64_at(sector, 72),
        entry_count: u32_at(sector, 80) as usize,
        entry_size: u32_at(sector, 84) as usize,
        entries_checksum: u32_at(sector, 88),
    };
    let is_sane = header.first_usable <= header.last_usable
        && header.last_usable < sectors
        && (128..=BLOCK_SIZE).contains(&header.entry_size)
        && header.entry_size.is_power_of_two()
        && header.entry_count <= 1024;
    is_sane.then_some(header)
}

/// Looks for our partition in a part of the table. Returns its first sector and
/// how many it has.
fn find_partition(entries: &[u8], header: &TableHeader) -> Option<(u64, u64)> {
    entries.chunks_exact(header.entry_size).find_map(|entry| {
        let (first, last) = (u64_at(entry, 32), u64_at(entry, 40));
        let is_ours = entry[..16] == PARTITION_TYPE
            && first >= header.first_usable
            && last <= header.last_usable
            && first <= last;
        is_ours.then(|| (first, last - first + 1))
    })
}

/// Reads the partition table of a disk. If any of it is damaged, there is no
/// telling what is where, so nothing is used.
fn find_storage(number: usize, disk: &mut Disk) -> Option<Storage> {
    let mut buffer = [0; BLOCK_SIZE];
    let sector_size = disk.properties.sector_size;
    disk.read(1, &mut buffer[..sector_size]).ok()?;
    let header = parse_header(&buffer, disk.properties.sectors)?;

    let size = header.entry_count * header.entry_size;
    let (mut sum, mut partition) = (u32::MAX, None);
    for done in (0..size).step_by(BLOCK_SIZE) {
        let part = &mut buffer[..BLOCK_SIZE.min(size - done)];
        let sector = header.entries.checked_add((done / sector_size) as u64)?;
        disk.read(sector, part).ok()?;
        sum = add_to_checksum(sum, part);
        partition = partition.or_else(|| find_partition(part, &header));
    }
    if !sum != header.entries_checksum {
        return None;
    }
    let (first_sector, sectors) = partition?;
    Some(Storage {
        disk: number,
        first_sector,
        blocks: sectors / (BLOCK_SIZE / sector_size) as u64,
    })
}

impl Storage {
    /// Finds the disk, and the first sector of a block.
    fn find<'a>(
        &self,
        block: u64,
        disks: &'a mut [Option<Disk>],
    ) -> Result<(&'a mut Disk, u64), Error> {
        if block >= self.blocks {
            return Err(Error::BadArgument);
        }
        let disk = disks[self.disk].as_mut().ok_or(Error::NoStorage)?;
        let sectors = (BLOCK_SIZE / disk.properties.sector_size) as u64;
        let sector = self.first_sector + block * sectors;
        Ok((disk, sector))
    }

    fn read(&self, block: u64, buffer: &mut [u8; BLOCK_SIZE]) -> Result<(), Error> {
        let mut disks = lock_disks();
        let (disk, sector) = self.find(block, &mut *disks)?;
        disk.read(sector, buffer)
    }

    fn write(&self, block: u64, data: &[u8; BLOCK_SIZE]) -> Result<(), Error> {
        let mut disks = lock_disks();
        let (disk, sector) = self.find(block, &mut *disks)?;
        if disk.is_lost {
            return Err(Error::DeviceFailed);
        }
        disk.page.copy_from(data);
        disk.transfer(sector, BLOCK_SIZE, Direction::Write)?;
        disk.flush()
    }
}

fn storage() -> Result<&'static Storage, Error> {
    STORAGE.get().as_ref().ok_or(Error::NoStorage)
}

/// The number of blocks that programs can use.
pub fn storage_size() -> Result<u64, Error> {
    Ok(storage()?.blocks)
}

pub fn read_storage(block: u64, buffer: &mut [u8; BLOCK_SIZE]) -> Result<(), Error> {
    storage()?.read(block, buffer)
}

/// Writes a block. It is safe on the disk when this returns.
pub fn write_storage(block: u64, data: &[u8; BLOCK_SIZE]) -> Result<(), Error> {
    storage()?.write(block, data)
}

/// Shows a list of the disks.
pub fn print_all() {
    let disks = lock_disks();
    if disks[0].is_none() {
        println!("no disks");
    }
    for (i, disk) in disks.iter().flatten().enumerate() {
        let Properties {
            model,
            sectors,
            sector_size,
        } = &disk.properties;
        let mib = sectors.saturating_mul(*sector_size as u64) / (1024 * 1024);
        let kind = match disk.drive {
            Drive::Sata(_) => "SATA",
            Drive::Nvme(_) => "NVMe",
        };
        println!("  {}  {kind}  {mib} MiB  {model}", i + 1);
        if disk.is_lost {
            println!("     does not answer any more");
        }
        if let Some(storage) = STORAGE.get().filter(|storage| storage.disk == i) {
            let kib = storage.blocks * BLOCK_SIZE as u64 / 1024;
            println!("     has {kib} KiB for programs");
        }
    }
}

pub fn self_test() {
    assert_eq!(checksum(b"123456789"), 0xCBF4_3926);

    // Every disk with a partition of ours gets written to, and all others only
    // get read. The first one is where the kernel came from.
    let mut tested = 0;
    for number in 0..MAX_DISKS {
        let storage = {
            let mut disks = lock_disks();
            let Some(disk) = disks[number].as_mut() else {
                continue;
            };
            let mut sector = [0; BLOCK_SIZE];
            assert_eq!(disk.read(0, &mut sector), Ok(()));
            assert_eq!(sector[510..512], [0x55, 0xAA], "disk {number}");
            let end = disk.properties.sectors;
            assert_eq!(disk.read(end, &mut sector), Err(Error::BadArgument));
            assert_eq!(disk.read(u64::MAX, &mut sector), Err(Error::BadArgument));
            find_storage(number, disk)
        };
        if let Some(storage) = storage {
            test_storage(&storage);
            // The partition table has to be intact.
            let mut disks = lock_disks();
            let disk = disks[number].as_mut().expect("it was there");
            let again = find_storage(number, disk).expect("it is still there");
            assert_eq!(again.first_sector, storage.first_sector);
            tested += 1;
        }
    }
    assert_eq!(tested, 2, "the tests need one disk of each kind");
    test_damaged_table();
}

fn test_storage(storage: &Storage) {
    let last = storage.blocks - 1;
    let pattern = |seed: u64| -> [u8; BLOCK_SIZE] {
        core::array::from_fn(|i| (i as u64 * 7 + i as u64 / 256 + seed) as u8)
    };
    let mut buffer = [0; BLOCK_SIZE];
    for (i, block) in [0, 1, last].into_iter().enumerate() {
        assert_eq!(storage.write(block, &pattern(i as u64)), Ok(()));
    }
    for (i, block) in [0, 1, last].into_iter().enumerate() {
        assert_eq!(storage.read(block, &mut buffer), Ok(()));
        assert!(buffer == pattern(i as u64), "block {block}");
    }
    for block in [last + 1, u64::MAX / 8 + 1, u64::MAX] {
        assert_eq!(storage.read(block, &mut buffer), Err(Error::BadArgument));
        assert_eq!(storage.write(block, &buffer), Err(Error::BadArgument));
    }
    for block in [0, 1, last] {
        assert_eq!(storage.write(block, &[0; BLOCK_SIZE]), Ok(()));
    }
}

fn test_damaged_table() {
    let number = STORAGE.get().as_ref().expect("there is storage").disk;
    let mut disks = lock_disks();
    let disk = disks[number].as_mut().expect("it was there");
    let mut sector = [0; BLOCK_SIZE];
    assert_eq!(disk.read(1, &mut sector[..512]), Ok(()));
    let sectors = disk.properties.sectors;
    assert!(parse_header(&sector, sectors).is_some());
    assert!(parse_header(&sector, 100).is_none(), "bigger than the disk");
    // The checksum notices any change to the header.
    for offset in 0..92 {
        sector[offset] ^= 0x10;
        assert!(parse_header(&sector, sectors).is_none(), "byte {offset}");
        sector[offset] ^= 0x10;
    }

    let header = TableHeader {
        first_usable: 40,
        last_usable: 99,
        entries: 2,
        entry_count: 4,
        entry_size: 128,
        entries_checksum: 0,
    };
    let find = |kind: [u8; 16], first: u64, last: u64| {
        let mut entries = [0; 512];
        entries[128..144].copy_from_slice(&kind);
        entries[160..168].copy_from_slice(&first.to_le_bytes());
        entries[168..176].copy_from_slice(&last.to_le_bytes());
        find_partition(&entries, &header)
    };
    assert_eq!(find(PARTITION_TYPE, 40, 99), Some((40, 60)));
    assert_eq!(find([7; 16], 40, 99), None);
    assert_eq!(find(PARTITION_TYPE, 39, 99), None);
    assert_eq!(find(PARTITION_TYPE, 40, 100), None);
    assert_eq!(find(PARTITION_TYPE, 60, 59), None);
}
