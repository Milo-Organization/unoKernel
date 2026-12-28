//! The window that all screens of an app are in, for `uno.Screen`, and pictures from
//! files.

use super::resources::int_array;
use super::{flag, nothing, object};
use crate::machine::object::NULL;
use crate::machine::threads::{Args, Thread};
use crate::machine::{Native, Outcome, machine, text};
use alloc::boxed::Box;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{OnceCell, RefCell};
use core::sync::atomic::{AtomicBool, Ordering};
use uno::Program;
use uno::channels::Channel;
use uno::drawing::Area;
use uno::png;
use uno::screen::{Wait, screen_size};
use uno::windows::{CopiedText, Event, Window};

#[derive(Default)]
pub struct Screen {
    /// Only the main thread uses it.
    window: RefCell<Option<Window>>,
    /// Other threads wake the main one through these.
    wake: OnceCell<(Channel, Channel)>,
    is_woken: AtomicBool,
    /// What came from the clipboard.
    copied: RefCell<String>,
    /// What happened before the app was ready for it.
    early: RefCell<VecDeque<Event>>,
}

fn screen() -> &'static Screen {
    &machine().screen
}

pub fn find(class: &str, name: &str) -> Option<Native> {
    let native: Native = match (class, name) {
        ("uno/Screen", "open") => |_, args| {
            let title = text::read(args.object(0));
            let window = Window::new(&title, args.int(1) as u32, args.int(2) as u32).ok();
            if let Ok(pair) = Channel::pair() {
                let _ = screen().wake.set(pair);
            }
            if let Some(window) = &window {
                wait_for_look(window);
            }
            let is_open = window.is_some();
            *screen().window.borrow_mut() = window;
            flag(is_open)
        },
        ("uno/Screen", "look") => |thread, _| {
            let window = screen().window.borrow();
            let Some(window) = &*window else {
                return object(NULL);
            };
            let look = window.look();
            let size = [window.width() as u32, window.height() as u32];
            let numbers = [look.seed, look.is_dark.into(), size[0], size[1]];
            object(int_array(thread, &numbers)?)
        },
        ("uno/Screen", "room") => |thread, _| {
            // The bars of the desktop and the title of the window.
            const BESIDES: [u32; 2] = [32, 150];
            let (width, height) = screen_size();
            let numbers = [width, height].map(|size| size.max(480));
            let numbers = [numbers[0] - BESIDES[0], numbers[1] - BESIDES[1]];
            object(int_array(thread, &numbers)?)
        },
        ("uno/Outside", "start") => |_, args| {
            let [name, argument] = [0, 1].map(|place| text::read(args.object(place)));
            let is_link = argument.starts_with("https://") || argument.starts_with("http://");
            let is_fine = !super::files::is_confined() || name == "web" && is_link;
            flag(is_fine && Program::start(&name, &argument).is_ok())
        },
        ("uno/Screen", "title") => |_, args| {
            if let Some(window) = &*screen().window.borrow() {
                let _ = window.set_title(&text::read(args.object(0)));
            }
            nothing()
        },
        ("uno/Screen", "resize") => |_, args| {
            if let Some(window) = &mut *screen().window.borrow_mut() {
                let _ = window.resize(args.int(0) as u32, args.int(1) as u32);
            }
            nothing()
        },
        ("uno/Screen", "show") => show,
        ("uno/Screen", "next") => next,
        ("uno/Screen", "wake") => |_, _| {
            let screen = screen();
            if !screen.is_woken.swap(true, Ordering::AcqRel)
                && let Some((from, _)) = screen.wake.get()
            {
                let _ = from.send_now(&[1]);
            }
            nothing()
        },
        ("uno/Screen", "copy") => |_, args| {
            if let Some(window) = &mut *screen().window.borrow_mut() {
                let _ = window.copy(&text::read(args.object(0)));
            }
            nothing()
        },
        ("uno/Screen", "paste") => |_, _| {
            if let Some(window) = &*screen().window.borrow() {
                let _ = window.paste();
            }
            nothing()
        },
        ("uno/Screen", "copied") => |thread, _| object(thread.new_text(&screen().copied.borrow())?),
        ("uno/Picture", "read") => read_picture,
        _ => return None,
    };
    Some(native)
}

/// The desktop tells new windows its colors. Waiting for that is better than drawing
/// everything twice.
fn wait_for_look(window: &Window) {
    const LONGEST: u64 = 300;
    let end = uno::uptime() + LONGEST;
    let mut early = screen().early.borrow_mut();
    while let Some(rest) = end.checked_sub(uno::uptime()) {
        match window.next_event(rest) {
            Ok(Event::Look(_)) | Err(_) => return,
            Ok(event) => early.push_back(event),
        }
    }
}

/// Copies a part of a picture to the window.
fn show(_: &Thread, args: Args) -> Outcome {
    let (pixels, width) = (args.object(0), args.int(1));
    let (x, y) = (args.int(2), args.int(3));
    let area = Area::new(x, y, args.int(4) - x, args.int(5) - y);
    if let Some(window) = &mut *screen().window.borrow_mut() {
        let area = area.overlap(&window.area());
        let start = (area.y * width + area.x) as usize;
        pixels.with_items::<u32, _>(|pixels| {
            if let Some(pixels) = pixels.get(start..) {
                window.canvas().copy(area, pixels, width as usize);
            }
        });
        let _ = window.show(area);
    }
    nothing()
}

/// Waits for something to happen. The answer starts with a number for what it was:
/// 0 if another thread has something to do, and nothing after the timeout.
fn next(thread: &Thread, args: Args) -> Outcome {
    let timeout = args.long(0) as u64;
    let screen = screen();
    let window = screen.window.borrow();
    let (Some(window), Some((_, wake))) = (&*window, screen.wake.get()) else {
        return object(NULL);
    };
    let early = screen.early.borrow_mut().pop_front();
    let event = thread.waiting(|| {
        if let Some(event) = early {
            return Some(Some(event));
        }
        let all: [Wait; 2] = [wake.input(), window.input()];
        match Wait::any(&all, timeout) {
            Ok(0) => {
                screen.is_woken.store(false, Ordering::Release);
                let mut bytes = [0; 16];
                let _ = wake.receive(&mut bytes, 0);
                Some(None)
            }
            Ok(_) => Some(Some(window.next_event(0).unwrap_or(Event::Close))),
            Err(_) => None,
        }
    });
    let numbers = match event {
        None => return object(NULL),
        Some(None) => [0; 5],
        Some(Some(event)) => match event {
            Event::Key(key) => [
                1,
                key.code.into(),
                key.is_pressed.into(),
                key.held.into(),
                key.character.into(),
            ],
            Event::Mouse { x, y, buttons } => [2, x as u32, y as u32, buttons.into(), 0],
            Event::Wheel(lines) => [3, lines as u32, 0, 0, 0],
            Event::Resize { width, height } => [4, width, height, 0, 0],
            Event::Focus(is_focused) => [5, is_focused.into(), 0, 0, 0],
            Event::Close => [6, 0, 0, 0, 0],
            Event::Copied { length, secret } => {
                if let Ok(copied) = CopiedText::new(length, secret) {
                    let mut bytes = alloc::vec![0; copied.len()];
                    let count = copied.read(&mut bytes);
                    let text = String::from_utf8_lossy(&bytes[..count]).into_owned();
                    *screen.copied.borrow_mut() = text;
                }
                [7, 0, 0, 0, 0]
            }
            Event::Look(look) => [8, look.seed, look.is_dark.into(), 0, 0],
        },
    };
    object(int_array(thread, &numbers)?)
}

/// The width and the height of a picture, then its pixels. Nothing if it is none.
fn read_picture(thread: &Thread, args: Args) -> Outcome {
    let bytes = args.object(0).with_items::<u8, _>(|items| items.to_vec());
    let only_size = args.flag(1);
    let picture = thread.waiting(|| read_png(&bytes, only_size));
    match picture {
        Some(numbers) => object(int_array(thread, &numbers)?),
        None => object(NULL),
    }
}

fn read_png(bytes: &[u8], only_size: bool) -> Option<Vec<u32>> {
    let picture = png::Picture::new(bytes).ok()?;
    let mut numbers = alloc::vec![picture.width as u32, picture.height as u32];
    if only_size {
        return Some(numbers);
    }
    let mut workspace = Box::new(png::Workspace::new());
    let result = picture.read(&mut workspace, |row| {
        numbers.extend(row.iter().map(|&[red, green, blue, alpha]| {
            super::drawing::multiplied(u32::from_be_bytes([alpha, red, green, blue]))
        }));
    });
    result.ok()?;
    Some(numbers)
}
