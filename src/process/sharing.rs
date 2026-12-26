//! Memory that several programs use at once. Whoever knows its secret number can
//! add it, so a program only has to pass that on.

use crate::FRAMES;
use crate::abi::Error;
use crate::cpu::paging::{Access, MapError};
use crate::memory::frames::{FRAME_SIZE, Frame};
use crate::process::{program, task};
use crate::util::random;
use crate::util::sync::SpinLock;

/// How many pieces of shared memory there can be.
const MAX_PIECES: usize = 256;
/// How often they can be in a program, all together.
const MAX_USES: usize = 1024;

const ENTRIES: u64 = FRAME_SIZE / size_of::<u64>() as u64;
/// 1 GiB, which is what a list of lists has room for.
const MAX_PAGES: u64 = ENTRIES * ENTRIES;

#[derive(Clone, Copy)]
struct Piece {
    secret: u64,
    pages: u64,
    /// A page with the addresses of other pages, which have the addresses of the
    /// memory itself.
    list: u64,
}

#[derive(Clone, Copy)]
struct Use {
    owner: u64,
    piece: usize,
    address: u64,
}

struct Shared {
    pieces: [Option<Piece>; MAX_PIECES],
    uses: [Option<Use>; MAX_USES],
}

static SHARED: SpinLock<Shared> = SpinLock::new(Shared {
    pieces: [None; MAX_PIECES],
    uses: [None; MAX_USES],
});

fn new_page() -> Result<u64, Error> {
    let mut frames = FRAMES.lock();
    if (frames.free_frames() as u64) < program::RESERVED_FRAMES {
        return Err(Error::OutOfMemory);
    }
    let address = frames.allocate().ok_or(Error::OutOfMemory)?.address();
    // SAFETY: the page is ours, and the kernel can reach all memory.
    unsafe { core::ptr::write_bytes(address as *mut u8, 0, FRAME_SIZE as usize) };
    Ok(address)
}

/// # Safety
/// `list` must be a page of addresses.
unsafe fn entry(list: u64, index: u64) -> *mut u64 {
    unsafe { (list as *mut u64).add((index % ENTRIES) as usize) }
}

impl Piece {
    fn new(pages: u64) -> Result<Self, Error> {
        let mut piece = Self {
            secret: random::number() | 1,
            pages: 0,
            list: new_page()?,
        };
        let mut fill = || {
            // SAFETY: the lists are ours, and have room for `MAX_PAGES`.
            unsafe {
                while piece.pages < pages {
                    let list = entry(piece.list, piece.pages / ENTRIES);
                    if piece.pages.is_multiple_of(ENTRIES) {
                        list.write(new_page()?);
                        // Others want to run as well.
                        task::give_way();
                        if task::is_stopping() {
                            return Err(Error::Stopping);
                        }
                    }
                    entry(list.read(), piece.pages).write(new_page()?);
                    piece.pages += 1;
                }
            }
            Ok(())
        };
        let result = fill();
        if let Err(error) = result {
            piece.free();
            return Err(error);
        }
        Ok(piece)
    }

    /// Where a page is in physical memory.
    fn page(&self, index: u64) -> u64 {
        assert!(index < self.pages);
        // SAFETY: both lists have an entry for every page of this.
        unsafe { entry(entry(self.list, index / ENTRIES).read(), index).read() }
    }

    /// Gives all of its memory back. Nothing may use it any more.
    fn free(self) {
        let mut frames = FRAMES.lock();
        // SAFETY: all of these pages came from `new_page`, and are only in this
        // piece.
        unsafe {
            for index in 0..self.pages {
                frames.free(Frame::from_address(self.page(index)));
            }
            for index in 0..ENTRIES {
                // The last one can be there without any page in it.
                match entry(self.list, index).read() {
                    0 => break,
                    list => frames.free(Frame::from_address(list)),
                }
            }
            frames.free(Frame::from_address(self.list));
        }
    }
}

/// Makes a new piece, and adds it to the running program. Returns its address
/// there, and the secret number.
pub fn share(pages: u64) -> Result<(u64, u64), Error> {
    if pages == 0 || pages > MAX_PAGES {
        return Err(Error::BadArgument);
    }
    if (FRAMES.lock().free_frames() as u64) < pages + program::RESERVED_FRAMES {
        return Err(Error::OutOfMemory);
    }
    let piece = Piece::new(pages)?;
    let place = {
        let mut shared = SHARED.lock();
        let place = shared.pieces.iter().position(Option::is_none);
        if let Some(place) = place {
            shared.pieces[place] = Some(piece);
        }
        place
    };
    let Some(place) = place else {
        piece.free();
        return Err(Error::TooManyTasks);
    };
    let result = attach_piece(place, piece);
    if result.is_err() {
        forget_if_unused(place);
    }
    Ok((result?, piece.secret))
}

/// Adds the piece with a secret number to the running program. Returns its
/// address there, and how many pages it has.
pub fn attach(secret: u64) -> Result<(u64, u64), Error> {
    let find = || {
        let shared = SHARED.lock();
        let mut pieces = shared.pieces.iter().enumerate();
        pieces.find_map(|(i, piece)| piece.filter(|p| p.secret == secret).map(|p| (i, p)))
    };
    let (place, piece) = find().ok_or(Error::NotFound)?;
    attach_piece(place, piece).map(|address| (address, piece.pages))
}

fn attach_piece(place: usize, piece: Piece) -> Result<u64, Error> {
    let owner = task::current_id();
    let growth = program::Growth::start(piece.pages)?;
    let address = growth.address;
    let mut shared = SHARED.lock();
    // It could be gone, because this may have waited for another thread.
    if shared.pieces[place].is_none_or(|other| other.secret != piece.secret) {
        return Err(Error::NotFound);
    }
    let free = shared.uses.iter_mut().find(|other| other.is_none());
    let free = free.ok_or(Error::TooManyTasks)?;
    task::with_program(|program| {
        for index in 0..piece.pages {
            let page = address + index * FRAME_SIZE;
            let (space, access) = (&mut program.space, Access::ReadWrite);
            let result = space.lend_page(page, piece.page(index), access, &mut FRAMES.lock());
            if let Err(error) = result {
                // No thread knows the address yet, so nobody has used these.
                for index in 0..index {
                    let page = address + index * FRAME_SIZE;
                    let _ = program.space.remove_program_page(page);
                }
                return Err(match error {
                    MapError::OutOfMemory => Error::OutOfMemory,
                    _ => Error::BadAddress,
                });
            }
        }
        Ok(())
    })??;
    *free = Some(Use {
        owner,
        piece: place,
        address,
    });
    drop(shared);
    growth.finish();
    Ok(address)
}

/// Frees a piece that is in no program any more.
fn forget_if_unused(place: usize) {
    let piece = {
        let mut shared = SHARED.lock();
        let mut uses = shared.uses.iter().flatten();
        if uses.any(|other| other.piece == place) {
            return;
        }
        shared.pieces[place].take()
    };
    if let Some(piece) = piece {
        piece.free();
    }
}

/// Takes a piece out of the running program, by its address there.
pub fn detach(address: u64) -> Result<(), Error> {
    let owner = task::current_id();
    let (place, pages) = {
        let mut shared = SHARED.lock();
        let is_it = |other: &Use| other.owner == owner && other.address == address;
        let found = shared
            .uses
            .iter_mut()
            .find_map(|other| other.take_if(|other| is_it(other)));
        let place = found.ok_or(Error::BadAddress)?.piece;
        (place, shared.pieces[place].map_or(0, |piece| piece.pages))
    };
    task::with_program(|program| {
        for index in 0..pages {
            let _ = program
                .space
                .remove_program_page(address + index * FRAME_SIZE);
        }
        program.first_free = program.first_free.min(address);
    })?;
    task::forget_pages();
    forget_if_unused(place);
    Ok(())
}

/// Takes out everything that a program has left. It must not run any more.
pub fn detach_all(owner: u64) {
    for index in 0..MAX_USES {
        let found = SHARED.lock().uses[index].take_if(|other| other.owner == owner);
        if let Some(found) = found {
            forget_if_unused(found.piece);
        }
    }
}
