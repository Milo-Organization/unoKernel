//! Puts the system onto a disk of the device, next to what is there already.

#![no_std]
#![no_main]

extern crate alloc;

mod view;

use alloc::format;
use alloc::string::ToString;
use alloc::vec;
use alloc::vec::Vec;
use uno::drawing::Canvas;
use uno::screen::KeyEvent;
use uno::widgets::{Dialog, Hover, Ui};
use uno::windows::{Event, Window};
use uno::{Error, FOREVER, keys, system, users};
use view::{Stage, Target, View, can_use};

uno::program!(main);

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

/// How long a frame lasts while something moves.
const FRAME: u64 = 16;

struct Setup {
    window: Window,
    ui: Ui,
    view: View,
    is_dirty: bool,
}

fn main(_: &str) {
    if let Err(error) = run() {
        uno::println!("this did not work: {error}");
        uno::exit(1);
    }
}

fn run() -> Result<(), Error> {
    let disks: Vec<_> = system::install_places().collect();
    let mut setup = Setup {
        window: Window::new("Install", 640, 480)?,
        ui: Ui::default(),
        view: View {
            chosen: disks.iter().position(can_use).unwrap_or(0),
            disks,
            is_first: true,
            hover: Hover::default(),
            asking: None,
            stage: Stage::Choosing,
        },
        is_dirty: true,
    };
    // What gets drawn goes here first, so that the window never shows half of it.
    let mut back = Vec::new();
    let mut last = uno::uptime();
    let mut moves = false;
    loop {
        if setup.is_dirty {
            setup.draw(&mut back)?;
        }
        if matches!(setup.view.stage, Stage::Working) {
            setup.install();
            continue;
        }
        let mut next = setup.window.next_event(if moves { FRAME } else { FOREVER });
        loop {
            match next {
                Ok(Event::Close) => return Ok(()),
                Ok(event) => setup.react(event)?,
                Err(Error::TimedOut) => break,
                Err(error) => return Err(error),
            }
            next = setup.window.next_event(0);
        }
        let now = uno::uptime();
        let passed = if moves { now - last } else { FRAME };
        last = now;
        let asking = setup.view.asking.as_mut();
        let still = asking.is_some_and(|(dialog, _)| dialog.step(passed.min(100) as u32));
        setup.is_dirty |= still || moves;
        moves = still;
    }
}

impl Setup {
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
            Event::Mouse { x, y, buttons } => self.point(x, y, buttons),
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
        if let Some((dialog, title)) = &mut self.view.asking {
            let question = View::question(title);
            let (changed, clicked) = dialog.point(area, &question, (x, y), buttons);
            self.is_dirty |= changed;
            if let Some(button) = clicked {
                self.answer(button);
            }
            return;
        }
        let under = self.view.target(area, x, y);
        let (changed, clicked) = self.view.hover.update(under, buttons);
        self.is_dirty |= changed;
        match clicked {
            Some(Target::Disk(place)) => self.view.chosen = place,
            Some(Target::First) => self.view.is_first = !self.view.is_first,
            Some(Target::Install) => self.ask(),
            None => return,
        }
        self.is_dirty = true;
    }

    fn press(&mut self, key: KeyEvent) {
        if let Some((dialog, title)) = &mut self.view.asking {
            if let Some(button) = dialog.press(key, &View::question(title)) {
                self.answer(button);
            }
            return;
        }
        if !matches!(self.view.stage, Stage::Choosing) {
            return;
        }
        let chosen = self.view.chosen;
        let mut usable = (0..self.view.disks.len()).filter(|&i| can_use(&self.view.disks[i]));
        match key.code {
            keys::UP => self.view.chosen = usable.rfind(|&i| i < chosen).unwrap_or(chosen),
            keys::DOWN => self.view.chosen = usable.find(|&i| i > chosen).unwrap_or(chosen),
            keys::TAB => self.view.is_first = !self.view.is_first,
            keys::ENTER => self.ask(),
            _ => {}
        }
    }

    fn ask(&mut self) {
        let Some(place) = self.view.place() else {
            return;
        };
        let title = match place.model() {
            "" => "Install on this disk?".to_string(),
            name => format!("Install on {name}?"),
        };
        // "Cancel" is chosen, so that Enter alone does nothing.
        self.view.asking = Some((Dialog::asking(0), title));
        self.view.hover.clear();
    }

    fn answer(&mut self, button: usize) {
        self.view.asking = None;
        self.is_dirty = true;
        if button == 1 {
            self.view.stage = Stage::Working;
        }
    }

    fn install(&mut self) {
        let result = match self.view.place() {
            Some(place) => users::sudo("put the system onto a disk")
                .and_then(|()| system::install(place.id, self.view.is_first)),
            None => Err(Error::NotFound),
        };
        self.view.stage = match result {
            // Someone said no, and can still choose something else.
            Err(Error::NotAllowed) => Stage::Choosing,
            Ok(()) => {
                let text = "Turn the device off, take the USB stick out, and turn it on again.";
                Stage::Done(true, text.to_string())
            }
            // This comes last, so all the rest is there.
            Err(Error::Refused) => {
                let text = "It is on the disk, but the firmware did not add it to its boot menu.";
                Stage::Done(false, text.to_string())
            }
            Err(error) => Stage::Done(false, format!("Installing stopped: {error}.")),
        };
        self.is_dirty = true;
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
