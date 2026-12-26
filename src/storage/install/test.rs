//! Tests with a disk of which only the start and the end are real.

use super::table::{Range, State};
use crate::abi::Error;
use crate::drivers::disk::{parse_header, u64_at};
use crate::storage::fat::Medium;
use crate::util::checksum::Checksum;
use crate::util::sync::SpinLock;

const REAL: u64 = 40;
const SECTORS: u64 = 4 << 21;

struct Disk<'a> {
    data: &'a mut [[u8; 512]; 2 * REAL as usize],
    writes_left: usize,
}

impl Disk<'_> {
    fn place(sector: u64) -> Option<usize> {
        match sector {
            0..REAL => Some(sector as usize),
            _ if sector >= SECTORS - REAL => Some((sector + 2 * REAL - SECTORS) as usize),
            _ => None,
        }
    }
}

impl Medium for Disk<'_> {
    fn sector_size(&self) -> usize {
        512
    }

    fn sectors(&self) -> u64 {
        SECTORS
    }

    fn read(&mut self, sector: u64, buffer: &mut [u8]) -> Result<(), Error> {
        for (part, sector) in buffer.as_chunks_mut().0.iter_mut().zip(sector..) {
            *part = Self::place(sector).map_or([0; 512], |place| self.data[place]);
        }
        Ok(())
    }

    fn write(&mut self, sector: u64, data: &[u8]) -> Result<(), Error> {
        for (part, sector) in data.as_chunks().0.iter().zip(sector..) {
            self.writes_left = self.writes_left.checked_sub(1).ok_or(Error::DeviceFailed)?;
            let place = Self::place(sector).expect("this belongs to the partitions");
            self.data[place] = *part;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), Error> {
        Ok(())
    }
}

/// How many partitions a table has, if everything about it is right. This is what
/// other systems look at before they use one.
fn count(disk: &mut Disk, own: u64) -> Option<usize> {
    let mut sector = [0; 512];
    disk.read(own, &mut sector).ok()?;
    let header = parse_header(&sector, own, SECTORS)?;
    let (mut sum, mut count) = (Checksum::new(), 0);
    for i in 0..32 {
        disk.read(header.entries + i, &mut sector).ok()?;
        sum = sum.add(&sector);
        let entries = sector.as_chunks::<128>().0;
        count += entries.iter().filter(|entry| entry[0] != 0).count();
    }
    (sum.finish() == header.entries_checksum).then_some(count)
}

pub fn self_test() {
    static DATA: SpinLock<[[u8; 512]; 2 * REAL as usize]> =
        SpinLock::new([[0; 512]; 2 * REAL as usize]);
    static OLD: SpinLock<[[u8; 512]; 2 * REAL as usize]> =
        SpinLock::new([[0; 512]; 2 * REAL as usize]);
    let (mut data, mut old) = (DATA.lock(), OLD.lock());
    let mut table = super::TABLE.lock();
    fn open(data: &mut [[u8; 512]; 2 * REAL as usize]) -> Disk<'_> {
        Disk {
            data,
            writes_left: usize::MAX,
        }
    }
    let range = |first, sectors| Range { first, sectors };

    // A new disk gets a table.
    let mut disk = open(&mut data);
    assert_eq!(table.read(&mut disk), Ok(State::Blank));
    let all = range(2048, SECTORS - 2 * 2048);
    assert_eq!(table.largest_gap(), all);
    assert!(table.add([1; 16], range(2048, 2048), "First").is_ok());
    let far = range(1 << 21, 1 << 20);
    assert!(table.add([2; 16], far, "Second").is_ok());
    assert_eq!(table.write(&mut disk), Ok(()));
    assert_eq!(table.read(&mut disk), Ok(State::Good));
    assert_eq!(count(&mut disk, 1), Some(2));
    assert_eq!(count(&mut disk, SECTORS - 1), Some(2));
    let gap = range(3 << 20, SECTORS - (3 << 20) - 2048);
    assert_eq!(table.largest_gap(), gap);

    // Nothing can be where something else is, or outside.
    for (first, sectors) in [
        (2048, 1),
        (4095, 10),
        (34, 1 << 22),
        (0, 1),
        (SECTORS - 33, 1),
        (SECTORS, 5),
        (u64::MAX - 5, 3),
        (3 << 20, SECTORS),
    ] {
        let result = table.add([3; 16], range(first, sectors), "Bad");
        assert!(result.is_err(), "{first} {sectors}");
    }
    assert_eq!(table.partitions("Second").filter(|p| p.is_named).count(), 1);

    // Whenever the power fails, the first two are there, in one of the tables.
    *old = *disk.data;
    for writes in 0..=66 {
        *data = *old;
        let mut disk = open(&mut data);
        assert_eq!(table.read(&mut disk), Ok(State::Good));
        assert!(table.add([3; 16], gap, "Third").is_ok());
        disk.writes_left = writes;
        assert_eq!(table.write(&mut disk).is_ok(), writes == 66);
        let found = count(&mut disk, 1).or_else(|| count(&mut disk, SECTORS - 1));
        assert!(found.is_some_and(|count| count >= 2), "{writes} writes");
        assert!(disk.data[2][..256] == old[2][..256]);
    }

    // With any damage, it stays away from the disk.
    *data = *old;
    let last = 2 * REAL as usize;
    for (sector, offsets) in [
        (1, 0..92),
        (last - 1, 0..92),
        (2, 0..256),
        (last - 33, 0..256),
    ] {
        for offset in offsets {
            data[sector][offset] ^= 0x20;
            let state = table.read(&mut open(&mut data));
            assert_eq!(state, Ok(State::Damaged), "{sector} {offset}");
            data[sector][offset] ^= 0x20;
        }
    }
    assert_eq!(table.read(&mut open(&mut data)), Ok(State::Good));
    assert_eq!(u64_at(&data[1], 24), 1);
    // The first partition of an old kind of table.
    data[0][446 + 16 + 4] = 7;
    assert_eq!(table.read(&mut open(&mut data)), Ok(State::Other));
    // No table, but something else.
    data.as_flattened_mut().fill(0);
    data[last - 5][9] = 1;
    assert_eq!(table.read(&mut open(&mut data)), Ok(State::Other));
}
