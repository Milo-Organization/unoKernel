//! USB drives. The USB driver does the work, and this makes them look like any
//! other disk.

use super::{Direction, Disk, Disks, Driver, Failure, Properties};
use crate::drivers::pci::SharedPage;
use crate::drivers::usb::storage::{self, Work};
use crate::memory::frames::FRAME_SIZE;

pub struct Drive {
    id: u64,
    sector_size: usize,
}

/// Adds drives that are new, and removes ones that are gone. Returns whether
/// there were any.
pub fn update(disks: &mut Disks) -> bool {
    let drives = storage::drives();
    let mut has_changed = false;
    let id_of = |disk: &Option<Disk>| match disk.as_ref()?.drive {
        super::Drive::Usb(Drive { id, .. }) => Some(id),
        _ => None,
    };
    for place in &mut disks.list {
        let Some(id) = id_of(place) else {
            continue;
        };
        if !drives.iter().flatten().any(|drive| drive.id == id) {
            if let Some(disk) = place.take() {
                // SAFETY: the drive never knew about this page. The USB driver
                // has its own.
                unsafe { disk.page.free() };
            }
            super::parts::CHANGES.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            has_changed = true;
        }
    }
    for drive in drives.into_iter().flatten() {
        if disks.list.iter().any(|disk| id_of(disk) == Some(drive.id)) {
            continue;
        }
        let properties = Properties {
            model: drive.model,
            sectors: drive.sectors,
            sector_size: drive.sector_size,
        };
        let new = Drive {
            id: drive.id,
            sector_size: drive.sector_size,
        };
        let disk = SharedPage::new(true)
            .and_then(|page| Disk::new(super::Drive::Usb(new), properties, page));
        // One that is not usable would be reported again every time.
        if let Ok(disk) = disk
            && disks.count() < super::MAX_DISKS
        {
            disks.add(Ok(disk));
            has_changed = true;
        }
    }
    has_changed
}

impl From<crate::drivers::usb::Failure> for Failure {
    fn from(failure: crate::drivers::usb::Failure) -> Self {
        match failure {
            crate::drivers::usb::Failure::NoAnswer => Self::NoAnswer,
            _ => Self::Refused,
        }
    }
}

impl Driver for Drive {
    fn kind(&self) -> &'static str {
        "USB "
    }

    fn transfer(
        &mut self,
        sector: u64,
        sectors: u16,
        page: &SharedPage,
        direction: Direction,
    ) -> Result<(), Failure> {
        let mut buffer = [0; FRAME_SIZE as usize];
        let data = &mut buffer[..usize::from(sectors) * self.sector_size];
        let work = match direction {
            Direction::Read => Work::Read { sector, sectors },
            Direction::Write => {
                page.copy_to(data);
                Work::Write { sector, sectors }
            }
        };
        storage::run(self.id, work, data)?;
        if direction == Direction::Read {
            page.copy_from(data);
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), Failure> {
        Ok(storage::run(self.id, Work::Flush, &mut [])?)
    }
}
