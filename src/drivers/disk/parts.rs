//! Partitions on USB sticks and SD cards, which people use to carry files around.
//!
//! The kernel leaves partitions of others on built-in disks alone. They belong to
//! the systems that are installed there.

use super::{Direction, Disk, Drive, lock_disks, parse_header, u32_at, u64_at};
use crate::abi::{BLOCK_SIZE, Error};
use crate::util::text::Text;
use core::sync::atomic::{AtomicU64, Ordering};

/// Goes up each time that a disk comes or goes.
pub(super) static CHANGES: AtomicU64 = AtomicU64::new(0);

/// The type of a partition that the firmware starts systems from:
/// C12A7328-F81F-11D2-BA4B-00A0C93EC93B.
pub const FOR_STARTING: [u8; 16] = [
    0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9, 0x3B,
];

/// More partitions than anyone has on a stick.
pub const MOST_PARTS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    disk: usize,
    disk_id: u64,
    first_sector: u64,
    pub sectors: u64,
    pub sector_size: usize,
    /// A device starts from it, so changing it could break that.
    pub is_for_starting: bool,
    pub is_card: bool,
}

/// Returns a number that is different after a disk came or went. This also
/// notices whether one did.
pub fn changes() -> u64 {
    drop(lock_disks());
    CHANGES.load(Ordering::Relaxed)
}

/// All partitions that could have files on them.
pub fn list() -> [Option<Part>; MOST_PARTS] {
    let mut parts = [None; MOST_PARTS];
    let mut count = 0;
    let mut disks = lock_disks();
    let list = disks.list.iter_mut().enumerate();
    for (number, disk) in list.filter_map(|(i, disk)| Some((i, disk.as_mut()?))) {
        let is_card = matches!(disk.drive, Drive::Sd(_));
        if !is_card && !matches!(disk.drive, Drive::Usb(_)) || disk.is_lost {
            continue;
        }
        let whole = Part {
            disk: number,
            disk_id: disk.id,
            first_sector: 0,
            sectors: disk.properties.sectors,
            sector_size: disk.properties.sector_size,
            is_for_starting: false,
            is_card,
        };
        // One that cannot be read has nothing to offer.
        let _ = find_parts(disk, |first, sectors, is_for_starting| {
            if let Some(place) = parts.get_mut(count) {
                *place = Some(Part {
                    first_sector: first,
                    sectors,
                    is_for_starting,
                    ..whole
                });
                count += 1;
            }
        });
    }
    parts
}

/// Hands out the first sector and the size of each partition, and if a device
/// starts from it.
fn find_parts(disk: &mut Disk, mut add: impl FnMut(u64, u64, bool)) -> Result<(), Error> {
    let mut buffer = [0; BLOCK_SIZE];
    let sector_size = disk.properties.sector_size;
    let end = disk.properties.sectors;
    disk.read(0, &mut buffer[..sector_size])?;
    if buffer[510..512] != [0x55, 0xAA] {
        return Ok(());
    }
    // Some have no partitions, and the files start at once. Such a sector starts
    // with a jump, and a name instead of code.
    let is_jump = matches!(buffer[0], 0xEB | 0xE9);
    let starts_at_once =
        &buffer[3..11] == b"EXFAT   " || &buffer[54..57] == b"FAT" || &buffer[82..85] == b"FAT";
    if is_jump && starts_at_once {
        add(0, end, false);
        return Ok(());
    }

    const NEW_TABLE: u8 = 0xEE;
    let entries = buffer[446..510].as_chunks::<16>().0;
    if !entries.iter().any(|entry| entry[4] == NEW_TABLE) {
        for entry in entries {
            const FOR_STARTING: u8 = 0xEF;
            let (first, sectors) = (u64::from(u32_at(entry, 8)), u64::from(u32_at(entry, 12)));
            if entry[4] != 0 && first > 0 && sectors > 0 && first + sectors <= end {
                add(first, sectors, entry[4] == FOR_STARTING);
            }
        }
        return Ok(());
    }

    /// EBD0A0A2-B9E5-4433-87C0-68B6B72699C7, for files of any system.
    const FILES: [u8; 16] = [
        0xA2, 0xA0, 0xD0, 0xEB, 0xE5, 0xB9, 0x33, 0x44, 0x87, 0xC0, 0x68, 0xB6, 0xB7, 0x26, 0x99,
        0xC7,
    ];
    disk.read(1, &mut buffer[..sector_size])?;
    let header = parse_header(&buffer, 1, end).ok_or(Error::Damaged)?;
    let size = header.entry_count * header.entry_size;
    for done in (0..size).step_by(BLOCK_SIZE) {
        let part = &mut buffer[..BLOCK_SIZE.min(size - done)];
        disk.read(header.entries + (done / sector_size) as u64, part)?;
        for entry in part.chunks_exact(header.entry_size) {
            let (first, last) = (u64_at(entry, 32), u64_at(entry, 40));
            let is_for_starting = entry[..16] == FOR_STARTING;
            let is_inside =
                first >= header.first_usable && first <= last && last <= header.last_usable;
            if is_inside && (is_for_starting || entry[..16] == FILES) {
                add(first, last - first + 1, is_for_starting);
            }
        }
    }
    Ok(())
}

/// The built-in disk at a place, as one large part, with what it is called.
pub fn built_in(number: usize) -> Option<(Part, Text)> {
    let disks = lock_disks();
    let disk = disks.list.get(number)?.as_ref()?;
    let is_built_in = matches!(disk.drive, Drive::Sata(_) | Drive::Nvme(_));
    let part = Part {
        disk: number,
        disk_id: disk.id,
        first_sector: 0,
        sectors: disk.properties.sectors,
        sector_size: disk.properties.sector_size,
        is_for_starting: false,
        is_card: false,
    };
    (is_built_in && !disk.is_lost).then_some((part, disk.properties.model))
}

impl Part {
    /// Tells disks apart, also after one of them has gone.
    pub fn disk_id(&self) -> u64 {
        self.disk_id
    }

    /// Some sectors of this part.
    pub fn slice(&self, first: u64, sectors: u64) -> Option<Self> {
        let is_inside = first.checked_add(sectors)? <= self.sectors;
        is_inside.then_some(Self {
            first_sector: self.first_sector + first,
            sectors,
            ..*self
        })
    }

    fn with_disk<R>(
        &self,
        sector: u64,
        size: usize,
        action: impl FnOnce(&mut Disk, u64) -> Result<R, Error>,
    ) -> Result<R, Error> {
        let count = size.div_ceil(self.sector_size) as u64;
        let end = sector.checked_add(count).ok_or(Error::BadArgument)?;
        if end > self.sectors || !size.is_multiple_of(self.sector_size) {
            return Err(Error::BadArgument);
        }
        let mut disks = lock_disks();
        let disk = disks.list[self.disk].as_mut();
        let disk = disk.filter(|disk| disk.id == self.disk_id);
        let disk = disk.ok_or(Error::NotFound)?;
        if disk.is_lost {
            return Err(Error::DeviceFailed);
        }
        action(disk, self.first_sector + sector)
    }

    pub fn read(&self, sector: u64, buffer: &mut [u8]) -> Result<(), Error> {
        let size = buffer.len();
        self.with_disk(sector, size, |disk, sector| disk.read(sector, buffer))
    }

    pub fn write(&self, sector: u64, data: &[u8]) -> Result<(), Error> {
        self.with_disk(sector, data.len(), |disk, sector| {
            disk.page.copy_from(data);
            disk.transfer(sector, data.len(), Direction::Write)
        })
    }

    pub fn flush(&self) -> Result<(), Error> {
        self.with_disk(0, 0, |disk, _| disk.flush())
    }
}
