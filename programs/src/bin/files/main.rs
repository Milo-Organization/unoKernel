//! Shows folders in a window. Files open in the editor, and programs start in a
//! terminal.

#![no_std]
#![no_main]

extern crate alloc;

mod jobs;
mod view;
mod work;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use uno::drawing::Canvas;
use uno::files;
use uno::screen::KeyEvent;
use uno::widgets::{Clicks, Dialog, TextField, Ui};
use uno::windows::{Event, Window};
use uno::{Error, Program, keys, users};
use view::{Action, Asking, Entry, Target, View, size_text};
use work::Work;

uno::program!(main);

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

/// How long a frame lasts while something moves.
const FRAME: u64 = 16;
/// How many folders "back" can return to.
const HISTORY: usize = 100;
/// Has a folder for each USB stick and SD card.
const DRIVES: &str = "/drives/";
/// Only root can put programs there.
const PROGRAMS: &str = "/programs/";
/// How often to look whether a stick came or went.
const LOOK_AGAIN: u64 = 1000;

struct Browser {
    window: Window,
    ui: Ui,
    view: View,
    history: Vec<String>,
    clicks: Clicks,
    programs: Vec<Program>,
    /// What takes longer, and goes on between events.
    work: Option<Work>,
    /// The status should also say how much is free.
    needs_space: bool,
    is_dirty: bool,
}

fn main(argument: &str) {
    if let Err(error) = run(argument) {
        uno::println!("this did not work: {error}");
        uno::exit(1);
    }
}

fn run(argument: &str) -> Result<(), Error> {
    let mut browser = Browser {
        window: Window::new("Files", 860, 560)?,
        ui: Ui::default(),
        view: View::default(),
        history: Vec::new(),
        clicks: Clicks::default(),
        programs: Vec::new(),
        work: None,
        needs_space: false,
        is_dirty: true,
    };
    browser.view.folder = match argument.trim_matches('/') {
        "" if argument.is_empty() => home(),
        "" => String::from("/"),
        folder => format!("/{folder}/"),
    };
    browser.view.drives = drives();
    browser.load("");
    // What gets drawn goes here first, so that the window never shows half of it.
    let mut back = Vec::new();
    let mut last = uno::uptime();
    let mut moves = false;
    let mut looked = last;
    loop {
        if browser.is_dirty {
            browser.draw(&mut back)?;
        }
        if browser.needs_space {
            browser.show_space();
            continue;
        }
        let wait = match () {
            () if browser.work.is_some() => 0,
            () if moves => FRAME,
            () => LOOK_AGAIN,
        };
        let mut next = browser.window.next_event(wait);
        // Drawing once for many events is enough.
        loop {
            match next {
                Ok(Event::Close) => return Ok(()),
                Ok(event) => browser.react(event)?,
                Err(Error::TimedOut) => break,
                Err(error) => return Err(error),
            }
            next = browser.window.next_event(0);
        }
        browser.end_programs();
        browser.go_on_working();
        if uno::uptime() - looked >= LOOK_AGAIN {
            looked = uno::uptime();
            browser.look_for_drives();
        }
        let now = uno::uptime();
        let passed = if moves { now - last } else { FRAME };
        last = now;
        let dialog = browser.view.asking.as_mut();
        let still = dialog.is_some_and(|asking| asking.dialog.step(passed.min(100) as u32));
        browser.is_dirty |= still || moves;
        moves = still;
    }
}

/// The folder of the user, where everything starts.
fn home() -> String {
    let home = users::home();
    match files::describe(home.as_str()) {
        Ok(_) => format!("{}/", home.as_str()),
        // Without a disk there is none.
        Err(_) => String::from("/"),
    }
}

/// The names of all USB sticks and SD cards.
fn drives() -> Vec<String> {
    let drives = files::list(DRIVES).flatten();
    drives.map(|info| info.name().to_string()).collect()
}

impl Browser {
    /// Reads the folder again, and chooses the entry with a name.
    fn load(&mut self, name: &str) {
        self.is_dirty = true;
        self.view.entries.clear();
        self.view.hover.clear();
        self.view.can_go_back = !self.history.is_empty();
        self.view.chosen = 0;
        self.view.first = 0;
        let _ = self
            .window
            .set_title(&format!("Files {}", self.view.folder));
        for info in files::list(&self.view.folder) {
            match info {
                Ok(info) => self.view.entries.push(Entry {
                    name: info.name().to_string(),
                    is_folder: info.folder != 0,
                    is_drive: self.view.folder == DRIVES
                        || self.view.folder == "/" && info.name() == DRIVES.trim_matches('/'),
                    size: info.size,
                    changed: info.changed,
                }),
                Err(error) => {
                    self.complain(error.to_string());
                    return;
                }
            }
        }
        self.view
            .entries
            .sort_by(|a, b| (b.is_folder, &a.name).cmp(&(a.is_folder, &b.name)));
        let found = self
            .view
            .entries
            .iter()
            .position(|entry| entry.name == name);
        self.view.chosen = found.unwrap_or(0);
        self.show_chosen();
        self.view.is_problem = false;
        self.view.status = if self.view.folder == DRIVES {
            "Sticks can be pulled out whenever nothing is copying".to_string()
        } else {
            self.count_text()
        };
        self.needs_space = self.view.folder != DRIVES;
    }

    fn count_text(&self) -> String {
        match self.view.entries.len() {
            1 => "1 entry".to_string(),
            count => format!("{count} entries"),
        }
    }

    /// Counting what is free can take seconds on a large stick, so the folder is
    /// already on the screen when this starts.
    fn show_space(&mut self) {
        self.needs_space = false;
        if self.view.is_problem || self.work.is_some() {
            return;
        }
        match files::space_at(&self.view.folder) {
            Ok((total, free)) => {
                let (free, total) = (size_text(free), size_text(total));
                self.view.status = format!("{}, {free} of {total} free", self.count_text());
                self.is_dirty = true;
            }
            Err(error) => self.complain(error.to_string()),
        }
    }

    fn complain(&mut self, problem: String) {
        self.view.status = problem;
        self.view.is_problem = true;
        self.is_dirty = true;
    }

    /// Goes to another folder, and remembers this one for "back".
    fn go_to(&mut self, folder: String, name: &str) {
        if folder == self.view.folder {
            return;
        }
        let old = core::mem::replace(&mut self.view.folder, folder);
        self.history.push(old);
        if self.history.len() > HISTORY {
            self.history.remove(0);
        }
        self.load(name);
    }

    fn go_back(&mut self) {
        if let Some(folder) = self.history.pop() {
            // Where this came from stays chosen.
            let inside = self.view.folder.strip_prefix(folder.as_str());
            let name = inside.and_then(|rest| rest.split('/').next());
            let name = name.unwrap_or("").to_string();
            self.view.folder = folder;
            self.load(&name);
        }
    }

    /// Goes to the folder that is this many parts from the top.
    fn go_to_level(&mut self, level: usize) {
        let mut names = self.view.folder.split('/').filter(|name| !name.is_empty());
        let mut folder = String::from("/");
        for name in names.by_ref().take(level) {
            folder.push_str(name);
            folder.push('/');
        }
        let came_from = names.next().unwrap_or("").to_string();
        self.go_to(folder, &came_from);
    }

    fn go_up(&mut self) {
        let parts = self.view.folder.split('/').filter(|name| !name.is_empty());
        let count = parts.count();
        if count > 0 {
            self.go_to_level(count - 1);
        }
    }

    fn rows(&self) -> usize {
        self.view.scroll(self.window.area()).shown
    }

    /// Scrolls so that the chosen entry is in the window.
    fn show_chosen(&mut self) {
        let page = self.rows();
        let chosen = self.view.chosen;
        self.view.first = self
            .view
            .first
            .min(chosen)
            .max((chosen + 1).saturating_sub(page));
    }

    fn react(&mut self, event: Event) -> Result<(), Error> {
        match event {
            Event::Resize { width, height } => {
                self.window.resize(width, height)?;
                self.is_dirty = true;
            }
            Event::Look(look) => self.is_dirty |= self.ui.follow(look),
            Event::Key(key) if key.is_pressed => {
                self.press(key);
                self.is_dirty = true;
            }
            Event::Wheel(lines) => {
                let scroll = self.view.scroll(self.window.area());
                let last = scroll.total.saturating_sub(scroll.shown);
                let first = scroll.first.saturating_add_signed(lines as isize).min(last);
                self.is_dirty |= first != self.view.first;
                self.view.first = first;
            }
            Event::Mouse { x, y, buttons } => self.point(x, y, buttons),
            Event::Copied { length, secret } => {
                if let Err(error) = self.paste(length, secret) {
                    self.complain(error.to_string());
                }
            }
            Event::Focus(true) => self.look_again(),
            Event::Focus(false) => {
                self.view.hover.clear();
                self.is_dirty = true;
            }
            _ => {}
        }
        Ok(())
    }

    fn point(&mut self, x: i32, y: i32, buttons: u8) {
        let area = self.window.area();
        let click = self.clicks.update(x, y, buttons);
        if let Some(asking) = &mut self.view.asking {
            let question = Asking::question(asking.action, &asking.title);
            let (changed, clicked) = asking.dialog.point(area, &question, (x, y), buttons);
            self.is_dirty |= changed;
            if let Some(button) = clicked {
                self.answer(button);
            }
            return;
        }
        let under = self.view.target(area, x, y);
        // Rows answer at once, as buttons do when they are let go of.
        if let (Some(click), Some(Target::Row(place))) = (click, under) {
            self.view.chosen = place;
            self.is_dirty = true;
            if click.is_double {
                self.open();
                return;
            }
        }
        let (changed, clicked) = self.view.hover.update(under, buttons);
        self.is_dirty |= changed;
        if self.view.hover.held() == Some(Target::ScrollBar) {
            let bar = View::bar_area(area);
            let scroll = self.view.scroll(area);
            let half = scroll.thumb(bar).height / 2;
            let first = scroll.first_at(bar, y.saturating_sub(half));
            self.is_dirty |= first != self.view.first;
            self.view.first = first;
        }
        match clicked {
            Some(Target::Back) => self.go_back(),
            Some(Target::Up) => self.go_up(),
            Some(Target::Crumb(level)) => self.go_to_level(level),
            Some(Target::Drives) => self.go_to_drives(),
            Some(Target::Copy) => self.remember(false),
            Some(Target::Paste) => self.ask_for_copied(),
            Some(Target::NewFolder) => self.ask(Action::NewFolder),
            Some(Target::NewFile) => self.ask(Action::NewFile),
            Some(Target::Rename) => self.ask(Action::Rename),
            Some(Target::Delete) => self.ask(Action::Delete),
            _ => {}
        }
    }

    fn press(&mut self, key: KeyEvent) {
        if let Some(asking) = &mut self.view.asking {
            let question = Asking::question(asking.action, &asking.title);
            if let Some(button) = asking.dialog.press(key, &question) {
                self.answer(button);
            }
            return;
        }
        let last = self.view.entries.len().saturating_sub(1);
        let page = self.rows();
        let chosen = self.view.chosen;
        match key.code {
            keys::UP => self.view.chosen = chosen.saturating_sub(1),
            keys::DOWN => self.view.chosen = (chosen + 1).min(last),
            keys::PAGE_UP => self.view.chosen = chosen.saturating_sub(page),
            keys::PAGE_DOWN => self.view.chosen = (chosen + page).min(last),
            keys::HOME => self.view.chosen = 0,
            keys::END => self.view.chosen = last,
            keys::ENTER => return self.open(),
            keys::BACKSPACE => return self.go_up(),
            keys::DELETE => return self.ask(Action::Delete),
            keys::F5 => return self.load(&self.chosen_name()),
            keys::ESCAPE => return self.stop_working(),
            _ if key.held & KeyEvent::CONTROL != 0 => match key.letter() {
                'c' => return self.remember(false),
                'x' => return self.remember(true),
                'v' => return self.ask_for_copied(),
                _ => return,
            },
            _ => return,
        }
        self.show_chosen();
    }

    fn chosen_name(&self) -> String {
        let entry = self.view.entries.get(self.view.chosen);
        entry.map_or(String::new(), |entry| entry.name.clone())
    }

    /// Asks for what something needs to know first.
    fn ask(&mut self, mut action: Action) {
        // Both would change the folder at once.
        if self.work.is_some() {
            return;
        }
        let name = self.chosen_name();
        let (dialog, title) = match action {
            Action::NewFile => (Dialog::typing(TextField::default()), "New file".to_string()),
            Action::NewFolder => (
                Dialog::typing(TextField::default()),
                "New folder".to_string(),
            ),
            Action::Rename if !name.is_empty() => {
                (Dialog::typing(TextField::new(&name)), "Rename".to_string())
            }
            // "Cancel" is chosen, so that Enter alone deletes nothing.
            Action::Delete if !name.is_empty() => {
                let entry = &self.view.entries[self.view.chosen];
                if entry.is_drive {
                    self.complain("a stick cannot be deleted".to_string());
                    return;
                }
                if entry.is_folder {
                    action = Action::DeleteFolder;
                }
                (Dialog::asking(0), format!("Delete “{name}”?"))
            }
            Action::Run => (Dialog::asking(0), format!("Run “{name}”?")),
            _ => return,
        };
        self.view.asking = Some(Asking {
            action,
            dialog,
            title,
        });
        self.view.hover.clear();
        self.is_dirty = true;
    }

    /// A button of the dialog. The first one is "Cancel".
    fn answer(&mut self, button: usize) {
        let Some(asking) = self.view.asking.take() else {
            return;
        };
        self.is_dirty = true;
        if button == 1 {
            let name: String = asking.dialog.text().collect();
            self.finish(asking.action, &name);
        }
    }

    fn open(&mut self) {
        let Some(entry) = self.view.entries.get(self.view.chosen) else {
            return;
        };
        let path = self.view.folder.clone() + &entry.name;
        if entry.is_folder {
            self.go_to(path + "/", "");
            return;
        }
        let mut start = [0; 4];
        let is_program = files::read(&path, 0, &mut start) == Ok(4) && &start == b"\x7FELF";
        let is_app = path.to_ascii_lowercase().ends_with(".apk");
        if is_app {
            // That offers to install it.
            self.start_program("android", &format!("manage {path}"));
        } else if !is_program {
            self.start_program("edit", &path);
        } else if path.starts_with(PROGRAMS) {
            self.run(&path);
        } else {
            self.ask(Action::Run);
        }
    }

    /// Runs a program in a terminal, which takes a line like the prompt.
    fn run(&mut self, path: &str) {
        if path.contains('"') {
            self.complain("programs with a quote in their name do not run".to_string());
        } else {
            self.start_program("terminal", &format!("\"{path}\""));
        }
    }

    fn start_program(&mut self, name: &str, argument: &str) {
        match Program::start(name, argument) {
            Ok(program) => self.programs.push(program),
            Err(error) => self.complain(format!("cannot start {name}: {error}")),
        }
    }

    fn finish(&mut self, action: Action, name: &str) {
        let old = self.chosen_name();
        let path = self.view.folder.clone() + name;
        let old_path = self.view.folder.clone() + &old;
        let result = match action {
            Action::Delete | Action::DeleteFolder => return self.start(Work::delete(&old_path)),
            Action::Run => return self.run(&old_path),
            // A name with slashes would end up in another folder.
            _ if name.contains('/') => Err(Error::BadName),
            Action::NewFile => match files::describe(&path) {
                Ok(_) => Err(Error::AlreadyExists),
                Err(_) => files::write(&path, &[]),
            },
            Action::NewFolder => files::make_folder(&path),
            Action::Rename => files::move_to(&old_path, &path),
        };
        self.load(name);
        if let Err(error) = result {
            self.complain(error.to_string());
        }
    }

    /// Reads the folder again, unless there is a question about what is in it.
    fn refresh(&mut self, name: &str) {
        if self.view.asking.is_none() {
            self.load(name);
        }
    }

    /// Another window could have changed something in the meantime.
    fn look_again(&mut self) {
        if self.view.asking.is_some() || self.work.is_some() || self.view.is_problem {
            return;
        }
        let infos = files::list(&self.view.folder).flatten();
        let mut count = 0;
        let is_same = infos.into_iter().all(|info| {
            count += 1;
            self.view.entries.iter().any(|entry| {
                (entry.name.as_str(), entry.size, entry.changed)
                    == (info.name(), info.size, info.changed)
            })
        });
        if !is_same || count != self.view.entries.len() {
            let (first, name) = (self.view.first, self.chosen_name());
            self.load(&name);
            self.view.first = first;
            self.show_chosen();
        }
    }

    /// With only one stick, there is nothing to choose.
    fn go_to_drives(&mut self) {
        let folder = match self.view.drives.as_slice() {
            [only] => format!("{DRIVES}{only}/"),
            _ => DRIVES.to_string(),
        };
        self.go_to(folder, "");
    }

    /// Notices when someone plugs a stick in or pulls it out.
    fn look_for_drives(&mut self) {
        // The question could be about something on it.
        if self.view.asking.is_some() || self.work.is_some() {
            return;
        }
        let drives = drives();
        if drives == self.view.drives {
            return;
        }
        self.view.drives = drives;
        self.is_dirty = true;
        let folder = &self.view.folder;
        if folder.starts_with(DRIVES) && files::describe(folder).is_err() {
            self.view.folder = home();
            self.load("");
        } else if folder == "/" || folder == DRIVES {
            self.load(&self.chosen_name());
        }
    }

    fn end_programs(&mut self) {
        let mut place = 0;
        while place < self.programs.len() {
            if uno::screen::Wait::any(&[self.programs[place].ended()], 0).is_ok() {
                let _ = self.programs.swap_remove(place).wait();
            } else {
                place += 1;
            }
        }
    }

    fn draw(&mut self, back: &mut Vec<u32>) -> Result<(), Error> {
        let (width, height) = (self.window.width() as u32, self.window.height() as u32);
        let count = width as usize * height as usize;
        if back.len() != count {
            *back = vec![0; count];
        }
        self.view
            .draw(&mut Canvas::new(back, width, height), &self.ui);
        let area = self.window.area();
        self.window.canvas().copy(area, back, width as usize);
        self.is_dirty = false;
        self.window.show_all()
    }
}
