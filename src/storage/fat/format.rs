//! Makes a new FAT32 file system.

use super::shape::{MOST_SECTOR, Medium};
use crate::abi::Error;

/// How large the clusters are. FAT32 needs so many of them that a partition for
/// it cannot be smaller than 260 MiB with these.
const CLUSTER_SIZE: usize = 4096;
/// The sectors before the first table.
const RESERVED: u64 = 32;
const TOP_CLUSTER: u32 = 2;

/// Deletes everything on a partition. `before` is how many sectors the disk has
/// in front of it, and the label has capital letters.
pub fn format(medium: &mut impl Medium, before: u64, label: &[u8; 11]) -> Result<(), Error> {
    let size = medium.sector_size();
    let sectors = u32::try_from(medium.sectors()).map_err(|_| Error::BadArgument)?;
    let per_cluster = (CLUSTER_SIZE / size) as u64;
    // A little more than needed, because the tables themselves take room.
    let most_clusters = (u64::from(sectors) - RESERVED) / per_cluster;
    let table_sectors = ((most_clusters + 2) * 4).div_ceil(size as u64);
    let clusters = most_clusters - (2 * table_sectors).div_ceil(per_cluster);
    if clusters < 65_525 + 16 {
        return Err(Error::Full);
    }

    let mut first = [0; MOST_SECTOR];
    let mut put = |at: usize, data: &[u8]| first[at..at + data.len()].copy_from_slice(data);
    put(0, &[0xEB, 0x58, 0x90]);
    put(3, b"MSWIN4.1");
    put(11, &(size as u16).to_le_bytes());
    put(13, &[per_cluster as u8]);
    put(14, &(RESERVED as u16).to_le_bytes());
    put(16, &[2]);
    put(21, &[0xF8]);
    // Nobody uses these two any more, but some check them.
    put(24, &63u16.to_le_bytes());
    put(26, &255u16.to_le_bytes());
    put(28, &(before as u32).to_le_bytes());
    put(32, &sectors.to_le_bytes());
    put(36, &(table_sectors as u32).to_le_bytes());
    put(44, &TOP_CLUSTER.to_le_bytes());
    // Where the number of free clusters is, and the copy of the first sector.
    put(48, &1u16.to_le_bytes());
    put(50, &6u16.to_le_bytes());
    put(64, &[0x80, 0, 0x29]);
    put(67, &(crate::util::random::number() as u32).to_le_bytes());
    put(71, label);
    put(82, b"FAT32   ");
    put(510, &[0x55, 0xAA]);

    let mut info = [0; MOST_SECTOR];
    info[..4].copy_from_slice(b"RRaA");
    info[484..488].copy_from_slice(b"rrAa");
    // Not known, so whoever wants to know has to count.
    info[488..496].fill(0xFF);
    info[510..512].copy_from_slice(&[0x55, 0xAA]);

    let zeros = [0; MOST_SECTOR];
    let data = RESERVED + 2 * table_sectors;
    let mut sector = 0;
    while sector < data + per_cluster {
        let count = (data + per_cluster - sector).min((MOST_SECTOR / size) as u64);
        medium.write(sector, &zeros[..count as usize * size])?;
        sector += count;
    }
    let mut table = zeros;
    for (entry, value) in table.as_chunks_mut().0.iter_mut().zip([
        0x0FFF_FFF8u32,
        0x0FFF_FFFF,
        // The top folder has one cluster.
        0x0FFF_FFFF,
    ]) {
        *entry = value.to_le_bytes();
    }
    for copy in 0..2 {
        medium.write(RESERVED + copy * table_sectors, &table[..size])?;
    }
    let mut entry = zeros;
    entry[..11].copy_from_slice(label);
    entry[11] = 1 << 3;
    medium.write(data, &entry[..size])?;
    for copy in [6, 0] {
        medium.write(copy + 1, &info[..size])?;
        medium.write(copy, &first[..size])?;
    }
    medium.flush()
}
