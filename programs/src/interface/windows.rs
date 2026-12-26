//! Windows on the desktop, for programs that draw something.
//!
//! The pixels are in memory that the program shares with the desktop. Both send
//! each other short messages through a channel. The program `desktop` has the
//! other end of this.

use super::screen::{KeyEvent, Wait};
use crate::device::channels::{Channel, SharedMemory};
use crate::graphics::color::Look;
use crate::graphics::drawing::{Area, Canvas};
use crate::{Error, PAGE_SIZE};
use core::cell::Cell;

/// What the desktop offers its channels as.
pub const NAME: &str = "uno.desktop";
/// The longest side that a window can have.
pub const MAX_SIDE: u32 = 8192;
pub const TITLE_SIZE: usize = 64;

/// What programs tell the desktop. All numbers have 32 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// The window has this size from now on, and these pixels. The first one of
    /// these opens it.
    Pixels {
        width: u32,
        height: u32,
        secret: u64,
    },
    /// Something in this area is new.
    Show(Area),
    Title([u8; TITLE_SIZE]),
    /// Text for other windows. This many bytes are in shared memory.
    Copy {
        length: u32,
        secret: u64,
    },
    /// Asks for an `Event::Copied`.
    Paste,
}

pub const REQUEST_SIZE: usize = 72;

impl Request {
    pub fn to_bytes(self) -> [u8; REQUEST_SIZE] {
        let mut bytes = [0; REQUEST_SIZE];
        let numbers = match self {
            Self::Pixels {
                width,
                height,
                secret,
            } => [1, width, height, secret as u32, (secret >> 32) as u32],
            Self::Show(area) => [
                2,
                area.x as u32,
                area.y as u32,
                area.width as u32,
                area.height as u32,
            ],
            Self::Copy { length, secret } => [4, length, 0, secret as u32, (secret >> 32) as u32],
            Self::Paste => [5, 0, 0, 0, 0],
            Self::Title(title) => {
                bytes[8..].copy_from_slice(&title);
                bytes[0] = 3;
                return bytes;
            }
        };
        for (bytes, number) in bytes.as_chunks_mut().0.iter_mut().zip(numbers) {
            *bytes = number.to_le_bytes();
        }
        bytes
    }

    pub fn from_bytes(bytes: &[u8; REQUEST_SIZE]) -> Option<Self> {
        let number = |i: usize| {
            let place = i * 4;
            u32::from_le_bytes([
                bytes[place],
                bytes[place + 1],
                bytes[place + 2],
                bytes[place + 3],
            ])
        };
        Some(match number(0) {
            1 => Self::Pixels {
                width: number(1),
                height: number(2),
                secret: u64::from(number(3)) | u64::from(number(4)) << 32,
            },
            2 => Self::Show(Area {
                x: number(1) as i32,
                y: number(2) as i32,
                width: number(3) as i32,
                height: number(4) as i32,
            }),
            3 => {
                let mut title = [0; TITLE_SIZE];
                title.copy_from_slice(&bytes[8..]);
                Self::Title(title)
            }
            4 => Self::Copy {
                length: number(1),
                secret: u64::from(number(3)) | u64::from(number(4)) << 32,
            },
            5 => Self::Paste,
            _ => return None,
        })
    }
}

/// What happens to a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Key(KeyEvent),
    /// The mouse moved, or a button changed. The place is in the window, but while
    /// a button is held down, it can also be outside.
    Mouse {
        x: i32,
        y: i32,
        /// A bit for each button that is held down: left, right, middle.
        buttons: u8,
    },
    /// Lines to go down. It is negative for up.
    Wheel(i32),
    /// Someone wants another size. `Window::resize` does that.
    Resize {
        width: u32,
        height: u32,
    },
    /// Whether the window gets what is typed.
    Focus(bool),
    /// Someone wants to close the window. That is up to the program.
    Close,
    /// The answer to `Window::paste`. `CopiedText` has the text.
    Copied {
        length: u32,
        secret: u64,
    },
    /// The colors that windows should have. The desktop says it right after a
    /// window opens, and whenever someone picks others.
    Look(Look),
}

pub const EVENT_SIZE: usize = 16;

impl Event {
    pub fn to_bytes(self) -> [u8; EVENT_SIZE] {
        let (kind, first, second): (u32, u32, u64) = match self {
            Self::Key(key) => (1, 0, key.to_code()),
            Self::Mouse { x, y, buttons } => {
                let place = u64::from(x as u32) | u64::from(y as u32) << 32;
                (2, buttons.into(), place)
            }
            Self::Wheel(lines) => (3, lines as u32, 0),
            Self::Resize { width, height } => (4, width, height.into()),
            Self::Focus(has_it) => (5, has_it.into(), 0),
            Self::Close => (6, 0, 0),
            Self::Copied { length, secret } => (7, length, secret),
            Self::Look(look) => (8, look.is_dark.into(), look.seed.into()),
        };
        let mut bytes = [0; EVENT_SIZE];
        bytes[..4].copy_from_slice(&kind.to_le_bytes());
        bytes[4..8].copy_from_slice(&first.to_le_bytes());
        bytes[8..].copy_from_slice(&second.to_le_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8; EVENT_SIZE]) -> Option<Self> {
        let all = u128::from_le_bytes(*bytes);
        let (kind, first, second) = (all as u32, (all >> 32) as u32, (all >> 64) as u64);
        Some(match kind {
            1 => Self::Key(KeyEvent::from_code(second)),
            2 => Self::Mouse {
                x: second as u32 as i32,
                y: (second >> 32) as i32,
                buttons: first as u8,
            },
            3 => Self::Wheel(first as i32),
            4 => Self::Resize {
                width: first,
                height: second as u32,
            },
            5 => Self::Focus(first != 0),
            6 => Self::Close,
            7 => Self::Copied {
                length: first,
                secret: second,
            },
            8 => Self::Look(Look {
                is_dark: first != 0,
                seed: second as u32 & 0x00FF_FFFF,
            }),
            _ => return None,
        })
    }
}

/// How many pages the pixels of a window need, if it can have this size.
pub fn pages_for(width: u32, height: u32) -> Option<usize> {
    let is_right = |side: u32| (1..=MAX_SIDE).contains(&side);
    let size = width as usize * height as usize * 4;
    (is_right(width) && is_right(height)).then(|| size.div_ceil(PAGE_SIZE))
}

/// The text of an `Event::Copied`.
pub struct CopiedText {
    memory: SharedMemory,
    length: usize,
}

impl CopiedText {
    pub fn new(length: u32, secret: u64) -> Result<Self, Error> {
        let memory = SharedMemory::attach(secret)?;
        let length = memory.len().min(length as usize);
        Ok(Self { memory, length })
    }

    /// The length in bytes.
    pub fn len(&self) -> usize {
        self.length
    }

    pub fn is_empty(&self) -> bool {
        self.length == 0
    }

    /// Fills the start of a buffer with the text. It should be UTF-8, but the
    /// program that it comes from can put anything there.
    pub fn read(&self, buffer: &mut [u8]) -> usize {
        let length = self.length.min(buffer.len());
        // SAFETY: that much is there, and there is room for it.
        unsafe {
            core::ptr::copy_nonoverlapping(self.memory.as_ptr(), buffer.as_mut_ptr(), length);
        }
        length
    }
}

/// A window. It closes when this gets dropped.
pub struct Window {
    channel: Channel,
    memory: SharedMemory,
    width: u32,
    height: u32,
    /// The text that was copied last, until the desktop has it.
    copied: Option<SharedMemory>,
    /// What `next_event` heard last about colors.
    look: Cell<Look>,
}

impl Window {
    /// Opens a window with a size for what is in it. This only works while the
    /// desktop runs.
    pub fn new(title: &str, width: u32, height: u32) -> Result<Self, Error> {
        let pages = pages_for(width, height).ok_or(Error::BadArgument)?;
        let window = Self {
            channel: Channel::join(NAME)?,
            memory: SharedMemory::new(pages)?,
            width,
            height,
            copied: None,
            look: Cell::default(),
        };
        window.set_title(title)?;
        window.send_pixels()?;
        Ok(window)
    }

    fn send_pixels(&self) -> Result<(), Error> {
        let request = Request::Pixels {
            width: self.width,
            height: self.height,
            secret: self.memory.secret(),
        };
        self.channel.send(&request.to_bytes())
    }

    pub fn set_title(&self, title: &str) -> Result<(), Error> {
        let mut bytes = [0; TITLE_SIZE];
        let end = title.floor_char_boundary(TITLE_SIZE);
        bytes[..end].copy_from_slice(&title.as_bytes()[..end]);
        self.channel.send(&Request::Title(bytes).to_bytes())
    }

    /// Gives the window another size. What was in it is gone.
    pub fn resize(&mut self, width: u32, height: u32) -> Result<(), Error> {
        let pages = pages_for(width, height).ok_or(Error::BadArgument)?;
        self.memory = SharedMemory::new(pages)?;
        (self.width, self.height) = (width, height);
        self.send_pixels()
    }

    pub fn width(&self) -> i32 {
        self.width as i32
    }

    pub fn height(&self) -> i32 {
        self.height as i32
    }

    pub fn area(&self) -> Area {
        Area::new(0, 0, self.width(), self.height())
    }

    /// Draws something. Others see it after `show`.
    pub fn canvas(&mut self) -> Canvas<'_> {
        let count = self.width as usize * self.height as usize;
        let pixels = self.memory.as_ptr().cast::<u32>();
        // SAFETY: there is enough memory for all of them, and this program only
        // uses it here. The desktop only reads it, at worst while it changes.
        let pixels = unsafe { core::slice::from_raw_parts_mut(pixels, count) };
        Canvas::new(pixels, self.width, self.height)
    }

    /// Shows a part of what was drawn.
    pub fn show(&self, area: Area) -> Result<(), Error> {
        self.channel.send(&Request::Show(area).to_bytes())
    }

    pub fn show_all(&self) -> Result<(), Error> {
        self.show(self.area())
    }

    /// Lets other windows have some text.
    pub fn copy(&mut self, text: &str) -> Result<(), Error> {
        if text.is_empty() {
            return Ok(());
        }
        let memory = SharedMemory::new(text.len().div_ceil(PAGE_SIZE))?;
        // SAFETY: there is enough room, and nobody else knows the memory.
        unsafe { core::ptr::copy_nonoverlapping(text.as_ptr(), memory.as_ptr(), text.len()) };
        let request = Request::Copy {
            length: u32::try_from(text.len()).map_err(|_| Error::BadArgument)?,
            secret: memory.secret(),
        };
        self.copied = Some(memory);
        self.channel.send(&request.to_bytes())
    }

    /// Asks for the text that was copied last, in any window. It comes as an
    /// `Event::Copied`, if there is some.
    pub fn paste(&self) -> Result<(), Error> {
        self.channel.send(&Request::Paste.to_bytes())
    }

    /// Waits until something happens, but not longer than a number of
    /// milliseconds. Fails with `Disconnected` if the desktop is gone.
    pub fn next_event(&self, timeout: u64) -> Result<Event, Error> {
        loop {
            let mut bytes = [0; EVENT_SIZE];
            let count = self.channel.receive(&mut bytes, timeout)?;
            if count == 0 {
                return Err(Error::Disconnected);
            }
            self.channel.receive_all(&mut bytes[count..])?;
            // There can be new kinds one day, which this does not know.
            if let Some(event) = Event::from_bytes(&bytes) {
                if let Event::Look(look) = event {
                    self.look.set(look);
                }
                return Ok(event);
            }
        }
    }

    /// The colors that windows should have, as `next_event` saw them last. Before
    /// the desktop said something, it is the default.
    pub fn look(&self) -> Look {
        self.look.get()
    }

    /// For `Wait::any`, to find out when there is an event.
    pub fn input(&self) -> Wait<'_> {
        self.channel.input()
    }
}
