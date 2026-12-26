//! Tests with a small disk in memory. It is so small that it has the oldest kind
//! of FAT, whose table is the hardest to get right.

use super::folder::{read_time, write_time};
use super::shape::{Kind, Medium, Shape};
use super::volume::{Chain, Volume};
use crate::abi::Error;
use crate::storage::unofs::{Path, from_slice};
use crate::util::sync::SpinLock;

const SECTORS: usize = 320;
/// 2 for the start, two tables with 1 each, 2 for the top folder.
const DATA_START: usize = 6;

/// A disk that stops working after some writes, like one that gets pulled out.
struct Disk<'a> {
    data: &'a mut [[u8; 512]; SECTORS],
    writes_left: usize,
}

impl Medium for Disk<'_> {
    fn sector_size(&self) -> usize {
        512
    }

    fn sectors(&self) -> u64 {
        SECTORS as u64
    }

    fn read(&mut self, sector: u64, buffer: &mut [u8]) -> Result<(), Error> {
        for (i, part) in buffer.as_chunks_mut().0.iter_mut().enumerate() {
            *part = self.data[sector as usize + i];
        }
        Ok(())
    }

    fn write(&mut self, sector: u64, data: &[u8]) -> Result<(), Error> {
        for (i, part) in data.as_chunks().0.iter().enumerate() {
            self.writes_left = self.writes_left.checked_sub(1).ok_or(Error::DeviceFailed)?;
            self.data[sector as usize + i] = *part;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), Error> {
        Ok(())
    }
}

fn format(data: &mut [[u8; 512]; SECTORS]) {
    data.as_flattened_mut().fill(0);
    let first = &mut data[0];
    first[..3].copy_from_slice(&[0xEB, 0x3C, 0x90]);
    first[11..13].copy_from_slice(&512u16.to_le_bytes());
    first[13] = 1;
    first[14] = 2;
    first[16] = 2;
    first[17] = 32;
    first[19..21].copy_from_slice(&(SECTORS as u16).to_le_bytes());
    first[22] = 1;
    first[510..512].copy_from_slice(&[0x55, 0xAA]);
    for table in [2, 3] {
        data[table][..3].copy_from_slice(&[0xF8, 0xFF, 0xFF]);
    }
}

type TestVolume<'a> = Volume<Disk<'a>>;

fn open(data: &mut [[u8; 512]; SECTORS], writes_left: usize) -> TestVolume<'_> {
    let volume = Volume::open(Disk { data, writes_left });
    volume.expect("it can be read").expect("this is FAT")
}

fn path(path: &str) -> Path {
    Path::TOP.join(path).expect("the path is fine")
}

fn put(volume: &mut TestVolume, at: &str, data: &[u8]) -> Result<(), Error> {
    let folder = volume.find(&path(at).parent())?;
    let length = data.len() as u64;
    let source = &mut from_slice(data);
    volume.replace(folder.chain, path(at).name(), length, source, 1_798_113_600)
}

fn has(volume: &mut TestVolume, at: &str, expected: &[u8]) -> bool {
    let mut buffer = [0; 2048];
    let item = volume.find(&path(at));
    let count = item.and_then(|item| volume.read(&item, 0, &mut buffer));
    count == Ok(expected.len()) && &buffer[..expected.len()] == expected
}

fn remove(volume: &mut TestVolume, at: &str) -> Result<(), Error> {
    let folder = volume.find(&path(at).parent())?;
    let item = volume.look_up(folder.chain, path(at).name())?;
    volume.remove(folder.chain, &item.ok_or(Error::NotFound)?)
}

pub fn self_test() {
    static DISK: SpinLock<[[u8; 512]; SECTORS]> = SpinLock::new([[0; 512]; SECTORS]);

    let (date, time) = write_time(1_798_113_607);
    assert_eq!(read_time(date, time), 1_798_113_606);
    assert_eq!(read_time(0, 0), 0);

    let mut data = DISK.lock();
    format(&mut data);
    let long: [u8; 1500] = core::array::from_fn(|i| (i * 7 / 3) as u8);
    let mut volume = open(&mut data, usize::MAX);
    assert_eq!(volume.shape.kind, Kind::Fat12);
    assert_eq!(volume.shape.data_start, DATA_START as u64);
    let empty = volume.space();
    assert_eq!(empty, Ok((314 * 512, 314 * 512)));

    let top = volume.top().chain;
    assert_eq!(volume.make_folder(top, "My pictures", 0), Ok(()));
    let exists = Err(Error::AlreadyExists);
    assert_eq!(volume.make_folder(top, "MY PICTURES", 0), exists);
    assert_eq!(
        put(&mut volume, "/My pictures/a long name.jpeg", &long),
        Ok(())
    );
    assert_eq!(put(&mut volume, "/README.TXT", b"short"), Ok(()));
    assert_eq!(put(&mut volume, "/what?", b""), Err(Error::BadName));
    assert_eq!(put(&mut volume, "/My pictures", b""), Err(Error::IsAFolder));
    assert!(has(&mut volume, "/my PICTURES/A long name.jpeg", &long));
    assert!(has(&mut volume, "/readme.txt", b"short"));

    // Adding to the end, and with a gap.
    let mut write = |name, offset, data: &[u8]| {
        let length = data.len() as u64;
        volume.write(top, name, offset, length, &mut from_slice(data), 0)
    };
    assert_eq!(write("README.TXT", None, b" text"), Ok(()));
    assert_eq!(write("README.TXT", Some(1), b"H"), Ok(()));
    assert_eq!(write("gap", Some(3), b"x"), Ok(()));
    assert_eq!(write("README.TXT", Some(600), b"end"), Ok(()));
    let mut expected = [0; 603];
    expected[..10].copy_from_slice(b"sHort text");
    expected[600..].copy_from_slice(b"end");
    assert!(has(&mut volume, "/README.TXT", &expected));
    assert!(has(&mut volume, "/gap", b"\0\0\0x"));

    // Moving, and a new way to write the same name.
    let pictures = volume.find(&path("/My pictures")).expect("it is there");
    let item = volume.find(&path("/README.TXT")).expect("it is there");
    assert_eq!(
        volume.move_to(top, &item, pictures.chain, "Read me"),
        Ok(())
    );
    assert!(has(&mut volume, "/My pictures/Read me", &expected));
    assert_eq!(put(&mut volume, "/README.TXT/x", b""), Err(Error::NotFound));
    let item = volume.find(&path("/My pictures/Read me"));
    let item = item.expect("it is there");
    let result = volume.move_to(pictures.chain, &item, pictures.chain, "READ ME");
    assert_eq!(result, Ok(()));
    let item = volume.find(&path("/My pictures/Read me"));
    assert_eq!(item.map(|item| item.entry().name() == "READ ME"), Ok(true));

    // Many files with nearly the same name make the folder grow.
    for i in 0..40u8 {
        let mut name = *b"/My pictures/one of many 00";
        name[25] += i / 10;
        name[26] += i % 10;
        let name = str::from_utf8(&name).expect("this is ASCII");
        assert_eq!(put(&mut volume, name, &[i]), Ok(()));
    }
    assert!(has(&mut volume, "/My pictures/one of many 39", &[39]));
    assert_eq!(remove(&mut volume, "/My pictures"), Err(Error::NotEmpty));
    let folder = volume.find(&path("/My pictures")).expect("it is there");
    while let Ok(Some(item)) = volume.next_item(folder.chain, 0) {
        assert_eq!(volume.remove(folder.chain, &item), Ok(()));
    }
    assert_eq!(remove(&mut volume, "/My pictures"), Ok(()));
    assert_eq!(remove(&mut volume, "/gap"), Ok(()));
    volume.free = None;
    assert_eq!(volume.space(), empty, "clusters were lost");

    // More than there is room for changes nothing.
    let mut much = |_: u64, buffer: &mut [u8]| {
        buffer.fill(1);
        Ok(())
    };
    let size = 315 * 512;
    assert_eq!(
        volume.replace(top, "big", size, &mut much, 0),
        Err(Error::Full)
    );
    assert_eq!(volume.replace(top, "big", size - 512, &mut much, 0), Ok(()));
    assert_eq!(put(&mut volume, "/small", b"x"), Err(Error::Full));
    assert_eq!(remove(&mut volume, "/big"), Ok(()));
    volume.free = None;
    assert_eq!(volume.space(), empty, "clusters were lost");

    // Whenever someone pulls it out, the file is the old or the new one.
    let mut was_new = false;
    for writes in 0..40 {
        format(&mut data);
        assert_eq!(
            put(&mut open(&mut data, usize::MAX), "/file.txt", b"old"),
            Ok(())
        );
        let result = put(&mut open(&mut data, writes), "/file.txt", &long);
        let mut volume = open(&mut data, 0);
        let is_new = has(&mut volume, "/file.txt", &long);
        assert!(is_new || has(&mut volume, "/file.txt", b"old"));
        assert!(is_new || result.is_err());
        was_new |= is_new;
    }
    assert!(was_new);

    // Damage must never lead out of the partition, or in circles forever.
    format(&mut data);
    let mut volume = open(&mut data, usize::MAX);
    assert_eq!(volume.make_folder(top, "folder", 0), Ok(()));
    assert_eq!(put(&mut volume, "/folder/some file.txt", &long), Ok(()));
    for sector in [0, 2, DATA_START - 2, DATA_START] {
        for offset in 0..512 {
            for value in [0, 3, 0x41, 0xFF] {
                let old = core::mem::replace(&mut data[sector][offset], value);
                look_around(&mut data);
                data[sector][offset] = old;
            }
        }
    }
    assert!(Shape::new(&[0; 512], 1000).is_none());
}

/// Reads everything there is, whatever it is.
fn look_around(data: &mut [[u8; 512]; SECTORS]) {
    let disk = Disk {
        data,
        writes_left: 0,
    };
    let Ok(Some(mut volume)) = Volume::open(disk) else {
        return;
    };
    let _ = volume.label();
    let _ = volume.space();
    let mut look = |folder: Chain| {
        let (mut place, mut inner) = (0, None);
        for _ in 0..20 {
            let Ok(Some(item)) = volume.next_item(folder, place) else {
                break;
            };
            let _ = item.entry();
            if item.is_folder {
                inner = Some(item.chain);
            } else {
                let _ = volume.read(&item, 1000, &mut [0; 600]);
            }
            place = item.last + 1;
        }
        inner
    };
    let top = Chain::from(0);
    if let Some(inner) = look(top) {
        look(inner);
    }
}
