//! Edits text in a window. Control and S saves, and X, C, V and A are for cutting,
//! copying, inserting, and choosing everything.

#![no_std]
#![no_main]

extern crate alloc;

mod buffer;
mod view;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use buffer::Buffer;
use uno::drawing::{Area, Canvas};
use uno::screen::KeyEvent;
use uno::widgets::{Dialog, Hover, TextField, Ui};
use uno::windows::{CopiedText, Event, Window};
use uno::{Error, FOREVER, files, keys};
use view::{Asking, Target, View};

uno::program!(main);

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

const MOST: u64 = 16 << 20;
/// How long a frame lasts while something moves.
const FRAME: u64 = 16;

struct Editor {
    window: Window,
    ui: Ui,
    view: View,
    /// The button went down in the text, which marks until it goes up.
    is_marking: bool,
    is_down: bool,
    is_done: bool,
    is_dirty: bool,
}

fn main(argument: &str) {
    if let Err(error) = run(argument) {
        uno::println!("this did not work: {error}");
        uno::exit(1);
    }
}

fn run(path: &str) -> Result<(), Error> {
    let mut editor = Editor {
        window: Window::new("Editor", 760, 540)?,
        ui: Ui::default(),
        view: View {
            buffer: Buffer::new(""),
            path: path.to_string(),
            message: String::new(),
            hover: Hover::default(),
            asking: None,
        },
        is_marking: false,
        is_down: false,
        is_done: false,
        is_dirty: true,
    };
    if !path.is_empty() {
        match load(path) {
            Ok(text) => editor.view.buffer = Buffer::new(&text),
            Err(Error::NotFound) => editor.view.message = "This is a new file".into(),
            Err(error) => {
                // Saving something else there would destroy the file.
                editor.view.path = String::new();
                editor.view.message = format!("Cannot open {path}: {error}");
            }
        }
    }
    editor.name_window();
    // What gets drawn goes here first, so that the window never shows half of it.
    let mut back = Vec::new();
    let mut last = uno::uptime();
    let mut moves = false;
    while !editor.is_done {
        if editor.is_dirty {
            editor.draw(&mut back)?;
        }
        let wait = if moves { FRAME } else { FOREVER };
        let mut next = editor.window.next_event(wait);
        loop {
            match next {
                Ok(event) => editor.react(event)?,
                Err(Error::TimedOut) => break,
                Err(error) => return Err(error),
            }
            next = editor.window.next_event(0);
        }
        let now = uno::uptime();
        let passed = if moves { now - last } else { FRAME };
        last = now;
        let still = match &mut editor.view.asking {
            Some(asking) => asking.parts().0.step(passed.min(100) as u32),
            None => false,
        };
        editor.is_dirty |= still || moves;
        moves = still;
    }
    Ok(())
}

fn load(path: &str) -> Result<String, Error> {
    let info = files::describe(path)?;
    if info.size > MOST {
        return Err(Error::OutOfMemory);
    }
    let mut data = vec![0; info.size as usize];
    let count = files::read(path, 0, &mut data)?;
    data.truncate(count);
    // Anything else would not be the same any more after saving it.
    String::from_utf8(data).map_err(|_| Error::BadArgument)
}

impl Editor {
    fn name_window(&self) {
        let mark = if self.view.buffer.is_changed { "*" } else { "" };
        let title = format!("{mark}{} - Editor", self.view.name());
        let _ = self.window.set_title(&title);
    }

    /// After something that may have changed the text.
    fn changed(&mut self, was_changed: bool) {
        self.view.message.clear();
        if !was_changed && self.view.buffer.is_changed {
            self.name_window();
        }
    }

    fn show_cursor(&mut self) {
        let area = self.window.area();
        let (rows, columns) = (self.view.rows(area), self.view.columns(area));
        self.view.buffer.show_cursor(rows, columns);
    }

    fn save(&mut self, closes: bool) {
        if self.view.path.is_empty() {
            let dialog = Dialog::typing(TextField::new("/"));
            self.view.asking = Some(Asking::Path(dialog, closes));
            return;
        }
        let path = &self.view.path;
        match files::write(path, self.view.buffer.text().as_bytes()) {
            Ok(()) => {
                self.view.message = format!("Saved {path}");
                self.view.buffer.is_changed = false;
                self.is_done = closes;
            }
            Err(error) => self.view.message = format!("Cannot save {path}: {error}"),
        }
        self.name_window();
    }

    /// A button of the dialog. The first one changes nothing.
    fn answer(&mut self, button: usize) {
        let Some(asking) = self.view.asking.take() else {
            return;
        };
        match (asking, button) {
            (Asking::Path(dialog, closes), 1) => {
                let path: String = dialog.text().collect();
                if files::describe(&path).is_ok() {
                    self.view.message = format!("{path} exists already");
                } else if !path.is_empty() {
                    self.view.path = path;
                    self.save(closes);
                    if self.view.buffer.is_changed {
                        // The next try should ask again.
                        self.view.path = String::new();
                        self.name_window();
                    }
                }
            }
            (Asking::Close(_), 1) => self.is_done = true,
            (Asking::Close(_), 2) => self.save(true),
            _ => {}
        }
    }

    fn copy(&mut self) -> Result<(), Error> {
        self.window.copy(&self.view.buffer.marked_text())
    }

    fn react(&mut self, event: Event) -> Result<(), Error> {
        match event {
            Event::Key(key) if key.is_pressed => {
                self.press(key)?;
                self.is_dirty = true;
            }
            Event::Resize { width, height } => {
                self.window.resize(width, height)?;
                self.show_cursor();
                self.is_dirty = true;
            }
            Event::Look(look) => self.is_dirty |= self.ui.follow(look),
            Event::Wheel(lines) => {
                let last = self.view.buffer.lines.len() - 1;
                let first = &mut self.view.buffer.first.0;
                *first = first.saturating_add_signed(lines as isize).min(last);
                self.is_dirty = true;
            }
            Event::Mouse { x, y, buttons } => self.point(x, y, buttons)?,
            Event::Copied { length, secret } => {
                let text = CopiedText::new(length, secret)?;
                let mut bytes = vec![0; text.len().min(MOST as usize)];
                let length = text.read(&mut bytes);
                let text = String::from_utf8_lossy(&bytes[..length]).replace('\r', "");
                let was_changed = self.view.buffer.is_changed;
                self.view.buffer.insert(&text);
                self.changed(was_changed);
                self.show_cursor();
                self.is_dirty = true;
            }
            Event::Focus(false) => {
                self.view.hover.clear();
                self.is_dirty = true;
            }
            Event::Close if self.view.buffer.is_changed => {
                if !matches!(self.view.asking, Some(Asking::Close(_))) {
                    self.view.asking = Some(Asking::Close(Dialog::asking(2)));
                }
                self.is_dirty = true;
            }
            Event::Close => self.is_done = true,
            _ => {}
        }
        Ok(())
    }

    fn point(&mut self, x: i32, y: i32, buttons: u8) -> Result<(), Error> {
        let area = self.window.area();
        let was_down = self.is_down;
        self.is_down = buttons & 1 != 0;
        if let Some(asking) = &mut self.view.asking {
            self.is_marking = false;
            let (dialog, question) = asking.parts();
            let (changed, clicked) = dialog.point(area, &question, (x, y), buttons);
            self.is_dirty |= changed;
            if let Some(button) = clicked {
                self.answer(button);
                self.is_dirty = true;
            }
            return Ok(());
        }
        let under = self.view.target(area, x, y);
        let in_text = under.is_none() && View::card(area).contains(x, y);
        if !self.is_down {
            self.is_marking = false;
        } else if self.is_marking || (!was_down && in_text) {
            let place = self.view.place_at(area, x, y);
            if !self.is_marking {
                self.view.buffer.anchor = Some(place);
                self.is_marking = true;
            }
            self.view.buffer.cursor = place;
            self.view.message.clear();
            self.show_cursor();
            self.is_dirty = true;
        }
        if self.is_marking {
            return Ok(());
        }
        let (changed, clicked) = self.view.hover.update(under, buttons);
        self.is_dirty |= changed;
        if self.view.hover.held() == Some(Target::ScrollBar) {
            let bar = View::bar_area(area);
            let scroll = self.view.scroll(area);
            let half = scroll.thumb(bar).height / 2;
            let first = scroll.first_at(bar, y.saturating_sub(half));
            self.is_dirty |= first != self.view.buffer.first.0;
            self.view.buffer.first.0 = first;
        }
        match clicked {
            Some(Target::Save) => self.save(false),
            Some(Target::Copy) => self.copy()?,
            Some(Target::Paste) => self.window.paste()?,
            _ => {}
        }
        Ok(())
    }

    fn press(&mut self, key: KeyEvent) -> Result<(), Error> {
        if let Some(asking) = &mut self.view.asking {
            // Delete throws the changes away, as it always has.
            if matches!(asking, Asking::Close(_)) && key.code == keys::DELETE {
                self.answer(1);
                return Ok(());
            }
            let (dialog, question) = asking.parts();
            if let Some(button) = dialog.press(key, &question) {
                self.answer(button);
            }
            return Ok(());
        }
        let holds = |held: u8| key.held & held != 0;
        let was_changed = self.view.buffer.is_changed;
        if holds(KeyEvent::CONTROL) {
            match key.letter() {
                's' => self.save(false),
                'a' => self.view.buffer.mark_all(),
                'c' => self.copy()?,
                'x' => {
                    self.copy()?;
                    if self.view.buffer.remove_marked() {
                        self.changed(was_changed);
                    }
                    self.show_cursor();
                }
                'v' => self.window.paste()?,
                _ => {}
            }
            return Ok(());
        }
        let page = self.view.rows(self.window.area());
        let buffer = &mut self.view.buffer;
        if buffer.go(key.code, page, holds(KeyEvent::SHIFT)) {
            self.view.message.clear();
            self.show_cursor();
            return Ok(());
        }
        match key.code {
            keys::BACKSPACE | keys::DELETE => {
                if !buffer.remove_marked() {
                    buffer.remove_next_to_cursor(key.code == keys::BACKSPACE);
                }
            }
            keys::ENTER => buffer.insert("\n"),
            keys::TAB => buffer.insert("    "),
            _ => {
                if key.character.is_control() || holds(KeyEvent::ALT) {
                    return Ok(());
                }
                buffer.insert(key.character.encode_utf8(&mut [0; 4]));
            }
        }
        self.changed(was_changed);
        self.show_cursor();
        Ok(())
    }

    fn draw(&mut self, back: &mut Vec<u32>) -> Result<(), Error> {
        let (width, height) = (self.window.width() as u32, self.window.height() as u32);
        let count = width as usize * height as usize;
        if back.len() != count {
            *back = vec![0; count];
        }
        self.view
            .draw(&mut Canvas::new(back, width, height), &self.ui);
        let area: Area = self.window.area();
        self.window.canvas().copy(area, back, width as usize);
        self.is_dirty = false;
        self.window.show_all()
    }
}
