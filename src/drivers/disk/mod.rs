//! Disks, and the partition on them that unoFS keeps files on.
//!
//! Disks can hold other systems and people's files, so the kernel only ever
//! writes to a partition that is marked as its own. The exception are files on
//! USB sticks and SD cards, see `parts`.

mod nvme;
pub mod parts;
mod sata;
mod sd;
mod usb;

use crate::abi::{BLOCK_SIZE, Error};
use crate::drivers::pci::{self, SharedPage};
use crate::util::checksum::{Checksum, checksum};
use crate::util::sync::{SpinGuard, SpinLock};
use crate::util::text::Text;
use crate::{println, process::task};

use core::sync::atomic::{AtomicU64, Ordering};

const MAX_DISKS: usize = 8;

/// The type of a partition for unoKernel, as it is on the disk. Written the
/// usual way it is 756E6F4B-6572-4E65-AC2D-73746F726167.
pub const PARTITION_TYPE: [u8; 16] = *b"KonureeN\xAC-storag";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// From the disk to memory.
    Read,
    Write,
}

/// What a driver has to offer. Nothing else here knows what kind of disk it is,
/// so a new driver only has to do this, and be part of `Drive`.
trait Driver {
    /// What to call this kind of disk.
    fn kind(&self) -> &'static str;

    /// Moves sectors between the disk and the page. They always fit into it.
    fn transfer(
        &mut self,
        sector: u64,
        sectors: u16,
        page: &SharedPage,
        direction: Direction,
    ) -> Result<(), Failure>;

    /// Makes the disk save what it only has in its cache.
    fn flush(&mut self) -> Result<(), Failure>;
}

enum Drive {
    Sata(sata::Drive),
    Nvme(nvme::Drive),
    Sd(sd::Drive),
    Usb(usb::Drive),
}

impl Drive {
    fn driver(&mut self) -> &mut dyn Driver {
        match self {
            Self::Sata(drive) => drive,
            Self::Nvme(drive) => drive,
            Self::Sd(drive) => drive,
            Self::Usb(drive) => drive,
        }
    }
}

/// What a driver finds out about a disk.
struct Properties {
    model: Text,
    sectors: u64,
    sector_size: usize,
}

struct Disk {
    id: u64,
    drive: Drive,
    properties: Properties,
    page: SharedPage,
    /// It did not answer in time. It could still do so later and change the
    /// shared page, so nothing uses the disk any more.
    is_lost: bool,
}

/// A partition that belongs to the kernel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Storage {
    disk: usize,
    /// Tells disks apart that were at the same place one after another.
    disk_id: u64,
    first_sector: u64,
    blocks: u64,
}

struct Disks {
    list: [Option<Disk>; MAX_DISKS],
    /// The first partition for files that was found.
    storage: Option<Storage>,
}

static DISKS: SpinLock<Disks> = SpinLock::new(Disks {
    list: [const { None }; MAX_DISKS],
    storage: None,
});

/// Drivers wait for their disk while they have this lock, and other tasks can
/// run in that time, so just waiting for it would be forever.
fn lock_disks() -> SpinGuard<'static, Disks> {
    loop {
        if let Some(mut disks) = DISKS.try_lock() {
            disks.update();
            return disks;
        }
        task::give_way();
    }
}

impl Disks {
    fn add(&mut self, disk: Result<Disk, &'static str>) {
        let place = self.list.iter_mut().find(|place| place.is_none());
        match (disk, place) {
            (Ok(disk), Some(place)) => {
                *place = Some(disk);
                parts::CHANGES.fetch_add(1, Ordering::Relaxed);
            }
            (Ok(_), None) => println!("disk: left out, because there are too many"),
            (Err(problem), _) => println!("disk: not usable, {problem}"),
        }
    }

    /// Drives can come and go while the kernel is running.
    fn update(&mut self) {
        let has_changed = usb::update(self);
        if has_changed && self.storage().is_none() {
            self.find_storage();
        }
    }

    fn find_storage(&mut self) {
        let mut disks = self.list.iter_mut().enumerate();
        self.storage = disks.find_map(|(i, disk)| find_storage(i, disk.as_mut()?));
    }

    /// The partition for files, unless its disk is gone.
    fn storage(&self) -> Option<Storage> {
        self.storage
            .filter(|storage| self.list[storage.disk].is_some())
    }

    fn count(&self) -> usize {
        self.list.iter().flatten().count()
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
        static LAST_ID: AtomicU64 = AtomicU64::new(0);
        Ok(Self {
            id: LAST_ID.fetch_add(1, Ordering::Relaxed),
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
        let driver = self.drive.driver();
        let result = driver.transfer(sector, sectors as u16, &self.page, direction);
        self.check(result)
    }

    /// Makes the disk save what it only has in its cache.
    fn flush(&mut self) -> Result<(), Error> {
        let result = self.drive.driver().flush();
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
    // Disks that are always there come before the ones that can be taken away, so
    // this does not look for those yet.
    let mut disks = DISKS.lock();
    let mut add = |disk| disks.add(disk);
    for device in pci::devices() {
        // SAFETY: only these drivers use devices of these kinds.
        unsafe {
            match device.kind() {
                sata::KIND => sata::find_disks(&device, &mut add),
                nvme::KIND => add(nvme::open(&device)),
                sd::KIND_PIO | sd::KIND_DMA => sd::find_disks(&device, &mut add),
                _ => {}
            }
        }
    }

    usb::update(&mut disks);
    disks.find_storage();
    let count = disks.count();
    match disks.storage() {
        Some(storage) => println!(
            "disks: {count}, with {} KiB for files on disk {}",
            storage.blocks * BLOCK_SIZE as u64 / 1024,
            storage.disk + 1
        ),
        None => println!("disks: {count}, but none has a partition for unoKernel"),
    }
}

pub fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(data[offset..offset + 4].try_into().expect("four bytes"))
}

pub fn u64_at(data: &[u8], offset: usize) -> u64 {
    u64::from_le_bytes(data[offset..offset + 8].try_into().expect("eight bytes"))
}

/// The parts of a partition table's header that say where the rest is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableHeader {
    pub first_usable: u64,
    pub last_usable: u64,
    pub entries: u64,
    pub entry_count: usize,
    pub entry_size: usize,
    pub entries_checksum: u32,
}

/// Checks the header of a GUID partition table. `own` is the sector that it is
/// in: the second one of the disk, or the last one for the copy.
pub fn parse_header(sector: &[u8], own: u64, sectors: u64) -> Option<TableHeader> {
    const SIZE: usize = 92;
    let size = u32_at(sector, 12) as usize;
    if &sector[..8] != b"EFI PART" || !(SIZE..=512).contains(&size) {
        return None;
    }
    let mut copy = [0; 512];
    copy.copy_from_slice(&sector[..512]);
    copy[16..20].fill(0); // the checksum does not cover itself
    if checksum(&copy[..size]) != u32_at(sector, 16) || u64_at(sector, 24) != own {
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
    let header = parse_header(&buffer, 1, disk.properties.sectors)?;

    let size = header.entry_count * header.entry_size;
    let (mut sum, mut partition) = (Checksum::new(), None);
    for done in (0..size).step_by(BLOCK_SIZE) {
        let part = &mut buffer[..BLOCK_SIZE.min(size - done)];
        let sector = header.entries.checked_add((done / sector_size) as u64)?;
        disk.read(sector, part).ok()?;
        sum = sum.add(part);
        partition = partition.or_else(|| find_partition(part, &header));
    }
    if sum.finish() != header.entries_checksum {
        return None;
    }
    let (first_sector, sectors) = partition?;
    Some(Storage {
        disk: number,
        disk_id: disk.id,
        first_sector,
        blocks: sectors / (BLOCK_SIZE / sector_size) as u64,
    })
}

impl Storage {
    /// Finds the disk, and the first sector of a block.
    fn find<'a>(
        &self,
        block: u64,
        disks: &'a mut [Option<Disk>; MAX_DISKS],
    ) -> Result<(&'a mut Disk, u64), Error> {
        if block >= self.blocks {
            return Err(Error::BadArgument);
        }
        let disk = disks[self.disk].as_mut();
        let disk = disk.filter(|disk| disk.id == self.disk_id);
        let disk = disk.ok_or(Error::NoStorage)?;
        let sectors = (BLOCK_SIZE / disk.properties.sector_size) as u64;
        let sector = self.first_sector + block * sectors;
        Ok((disk, sector))
    }

    pub fn blocks(&self) -> u64 {
        self.blocks
    }

    pub fn read(&self, block: u64, buffer: &mut [u8; BLOCK_SIZE]) -> Result<(), Error> {
        let mut disks = lock_disks();
        let (disk, sector) = self.find(block, &mut disks.list)?;
        disk.read(sector, buffer)
    }

    /// Writes a block. It is only safe on the disk after `flush`.
    pub fn write(&self, block: u64, data: &[u8; BLOCK_SIZE]) -> Result<(), Error> {
        let mut disks = lock_disks();
        let (disk, sector) = self.find(block, &mut disks.list)?;
        if disk.is_lost {
            return Err(Error::DeviceFailed);
        }
        disk.page.copy_from(data);
        disk.transfer(sector, BLOCK_SIZE, Direction::Write)
    }

    /// Everything that was written is safe on the disk when this returns.
    pub fn flush(&self) -> Result<(), Error> {
        let mut disks = lock_disks();
        let (disk, _) = self.find(0, &mut disks.list)?;
        if disk.is_lost {
            return Err(Error::DeviceFailed);
        }
        disk.flush()
    }
}

/// The partition to keep files on.
pub fn storage() -> Option<Storage> {
    lock_disks().storage()
}

/// Shows a list of the disks.
pub fn print_all() {
    let mut disks = lock_disks();
    if disks.count() == 0 {
        println!("no disks");
    }
    let storage = disks.storage();
    for (i, disk) in disks.list.iter_mut().enumerate() {
        let Some(disk) = disk else {
            continue;
        };
        let kind = disk.drive.driver().kind();
        let Properties {
            model,
            sectors,
            sector_size,
        } = &disk.properties;
        let mib = sectors.saturating_mul(*sector_size as u64) / (1024 * 1024);
        println!("  {}  {kind}  {mib} MiB  {model}", i + 1);
        if disk.is_lost {
            println!("     does not answer any more");
        }
        if let Some(storage) = storage.filter(|storage| storage.disk == i) {
            let kib = storage.blocks * BLOCK_SIZE as u64 / 1024;
            println!("     has {kib} KiB for files");
        }
    }
}

pub fn self_test() {
    // Every disk with a partition of ours gets written to, and all others only
    // get read. The first one is where the kernel came from.
    let mut tested = 0;
    for number in 0..MAX_DISKS {
        let storage = {
            let mut disks = lock_disks();
            let Some(disk) = disks.list[number].as_mut() else {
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
            let disk = disks.list[number].as_mut().expect("it was there");
            let again = find_storage(number, disk).expect("it is still there");
            assert_eq!(again.first_sector, storage.first_sector);
            tested += 1;
        }
    }
    assert_eq!(tested, 4, "the tests need one disk of each kind");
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
    assert_eq!(storage.flush(), Ok(()));
}

fn test_damaged_table() {
    let number = storage().expect("there is storage").disk;
    let mut disks = lock_disks();
    let disk = disks.list[number].as_mut().expect("it was there");
    let mut sector = [0; BLOCK_SIZE];
    assert_eq!(disk.read(1, &mut sector[..512]), Ok(()));
    let sectors = disk.properties.sectors;
    assert!(parse_header(&sector, 1, sectors).is_some());
    assert!(
        parse_header(&sector, 1, 100).is_none(),
        "bigger than the disk"
    );
    // The checksum notices any change to the header.
    for offset in 0..92 {
        sector[offset] ^= 0x10;
        assert!(parse_header(&sector, 1, sectors).is_none(), "byte {offset}");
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
