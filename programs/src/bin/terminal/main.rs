//! A window for programs that only know text. Without an argument, that is a
//! command prompt.
//!
//! Dragging with the mouse marks lines, Control, Shift and C copies them, and
//! Control, Shift and V types what was copied.

#![no_std]
#![no_main]

extern crate alloc;

mod lines;
mod view;

use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};
use core::ops::RangeInclusive;
use lines::{Lines, REST};
use uno::channels::Channel;
use uno::drawing::{Area, Canvas};
use uno::screen::{KeyEvent, Wait};
use uno::widgets::Ui;
use uno::windows::{CopiedText, Event, Window};
use uno::{Ending, Error, FOREVER, Program, keys};
use view::Shown;

uno::program!(main);

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

struct Terminal {
    window: Window,
    ui: Ui,
    lines: Lines,
    /// The first and last marked row, counted from the top of the window, in the
    /// order that they were marked.
    marked: Option<(usize, usize)>,
    is_marking: bool,
    has_ended: bool,
    shown: Shown,
    /// What gets drawn goes here first, so that the window never shows half of
    /// it. It keeps the rows that stay as they are.
    back: Vec<u32>,
}

fn main(argument: &str) {
    if let Err(error) = run(argument) {
        uno::println!("this did not work: {error}");
        uno::exit(1);
    }
}

fn run(argument: &str) -> Result<(), Error> {
    let line = if argument.is_empty() {
        "prompt"
    } else {
        argument
    };
    // A path can have spaces if it is in quotes.
    let quoted = line.strip_prefix('"').and_then(|line| line.split_once('"'));
    let (name, rest) = match quoted {
        Some((name, rest)) => (name, rest.trim_start()),
        None => line.split_once(' ').unwrap_or((line, "")),
    };
    let is_prompt = name == "prompt";
    let window = Window::new(
        if is_prompt {
            "Terminal"
        } else {
            line.trim_matches('"')
        },
        (80 * view::cell().0 + 2 * view::PADDING) as u32,
        (25 * view::cell().1 + 2 * view::PADDING) as u32,
    )?;
    let mut terminal = Terminal {
        window,
        ui: Ui::default(),
        lines: Lines::new(),
        marked: None,
        is_marking: false,
        has_ended: false,
        shown: Shown::default(),
        back: Vec::new(),
    };
    let (channel, other) = Channel::pair()?;
    let mut program = match Program::start_in(name, rest, other) {
        Ok(program) => Some(program),
        Err(error) => {
            terminal.write(format!("cannot start {name}: {error}\n").as_bytes());
            None
        }
    };
    let mut buffer = vec![0; 8192];
    loop {
        terminal.draw()?;
        let output = if terminal.has_ended {
            Wait::nothing()
        } else {
            channel.input()
        };
        let _ = Wait::any(&[terminal.window.input(), output], FOREVER);
        loop {
            match terminal.window.next_event(0) {
                Ok(event) => {
                    if !terminal.react(event, &channel, is_prompt)? {
                        return Ok(());
                    }
                }
                Err(Error::TimedOut) => break,
                Err(error) => return Err(error),
            }
        }
        // Everything that is there, but not forever: someone wants to see it.
        for _ in 0..16 {
            if terminal.has_ended {
                break;
            }
            match channel.receive(&mut buffer, 0) {
                Ok(count) if count > 0 => terminal.write(&buffer[..count]),
                Err(Error::TimedOut) => break,
                _ => {
                    terminal.has_ended = true;
                    let ending = program.take().map(Program::wait);
                    match ending {
                        Some(Ok(Ending::Exited(0))) if is_prompt => return Ok(()),
                        Some(Ok(Ending::Crashed)) => terminal.write(b"\n[the program crashed]"),
                        Some(Ok(Ending::Exited(code))) if code != 0 => {
                            terminal.write(format!("\n[ended with code {code}]").as_bytes());
                        }
                        _ => terminal.write(b"\n[ended]"),
                    }
                }
            }
        }
    }
}

impl Terminal {
    fn marked_rows(&self) -> Option<RangeInclusive<usize>> {
        self.marked.map(|(a, b)| a.min(b)..=a.max(b))
    }

    fn write(&mut self, data: &[u8]) {
        self.marked = None;
        self.lines.write(data);
    }

    fn draw(&mut self) -> Result<(), Error> {
        let (width, height) = (self.window.width() as u32, self.window.height() as u32);
        let count = width as usize * height as usize;
        if self.back.len() != count {
            self.back = vec![0; count];
            self.shown.forget();
        }
        let marked = self.marked_rows();
        let changed = self.shown.draw(
            &mut Canvas::new(&mut self.back, width, height),
            &self.ui,
            &mut self.lines,
            marked,
            !self.has_ended,
        );
        if changed.is_empty() {
            return Ok(());
        }
        let area: Area = self.window.area();
        let mut canvas = self.window.canvas();
        canvas.clip = changed;
        canvas.copy(area, &self.back, width as usize);
        self.window.show(changed)
    }

    /// Returns whether to go on.
    fn react(&mut self, event: Event, channel: &Channel, is_prompt: bool) -> Result<bool, Error> {
        match event {
            Event::Key(key) if key.is_pressed => self.press(key, channel, is_prompt)?,
            Event::Resize { width, height } => {
                self.marked = None;
                self.window.resize(width, height)?;
                self.shown.forget();
            }
            Event::Look(look) => {
                if self.ui.follow(look) {
                    self.shown.forget();
                }
            }
            Event::Wheel(lines) => self.scroll(-lines),
            Event::Mouse { y, buttons, .. } => {
                let row = view::row_at(self.window.area(), y);
                if buttons & 1 == 0 {
                    self.is_marking = false;
                } else if self.is_marking {
                    let first = self.marked.map_or(row, |(first, _)| first);
                    self.marked = Some((first, row));
                } else {
                    self.is_marking = true;
                    // A click alone does not mark anything.
                    self.marked = None;
                }
            }
            Event::Copied { length, secret } => {
                let text = CopiedText::new(length, secret)?;
                let mut bytes = vec![0; text.len().min(32 * 1024)];
                let length = text.read(&mut bytes);
                let text = String::from_utf8_lossy(&bytes[..length]);
                type_text(channel, &text.replace("\r\n", "\n"));
            }
            Event::Close => return Ok(false),
            _ => {}
        }
        Ok(true)
    }

    fn scroll(&mut self, up: i32) {
        self.marked = None;
        let scrolled = &mut self.lines.scrolled;
        *scrolled = scrolled.saturating_add_signed(up as isize);
    }

    fn press(&mut self, key: KeyEvent, channel: &Channel, is_prompt: bool) -> Result<(), Error> {
        let holds = |held: u8| key.held & held != 0;
        let (control, shift) = (holds(KeyEvent::CONTROL), holds(KeyEvent::SHIFT));
        let page = view::rows(self.window.area()) as i32 - 1;
        let letter = if control { key.letter() } else { '\0' };
        match key.code {
            _ if letter == 'c' && shift => {
                if let Some(marked) = self.marked_rows() {
                    let area = self.window.area();
                    let rows = self.lines.visible(view::columns(area), view::rows(area));
                    let rows = rows.get(*marked.start()..rows.len().min(marked.end() + 1));
                    let mut text = String::new();
                    for row in rows.unwrap_or(&[]) {
                        text.extend(row.iter().filter(|&&character| character != REST));
                        text.push('\n');
                    }
                    self.window.copy(&text)?;
                    self.marked = None;
                }
                return Ok(());
            }
            _ if letter == 'v' && shift => return self.window.paste(),
            _ if letter == 'c' => {
                let result = if is_prompt {
                    channel.stop_inner_program()
                } else {
                    channel.stop_program()
                };
                if result.is_err() {
                    type_text(channel, "\u{3}");
                }
                return Ok(());
            }
            keys::PAGE_UP if shift => self.scroll(page),
            keys::PAGE_DOWN if shift => self.scroll(-page),
            _ => {}
        }
        let character = match key.code {
            keys::UP => keys::TYPED_UP,
            keys::DOWN => keys::TYPED_DOWN,
            keys::LEFT => keys::TYPED_LEFT,
            keys::RIGHT => keys::TYPED_RIGHT,
            keys::DELETE => keys::TYPED_DELETE,
            keys::HOME => keys::TYPED_HOME,
            keys::END => keys::TYPED_END,
            _ => key.character,
        };
        if character != '\0' && !control && !holds(KeyEvent::ALT) {
            self.lines.scrolled = 0;
            type_text(channel, character.encode_utf8(&mut [0; 4]));
        }
        Ok(())
    }
}

/// The program may not read what is typed right now. Then it gets lost, because
/// waiting for that would stop the window.
fn type_text(channel: &Channel, text: &str) {
    for part in text.as_bytes().chunks(4096) {
        if channel.send_now(part).is_err() {
            break;
        }
    }
}
