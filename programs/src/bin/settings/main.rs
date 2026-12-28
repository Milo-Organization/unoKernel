//! Shows and changes how the device works: network, sound, the people who use it,
//! what programs may do, the device itself, and what is running.

#![no_std]
#![no_main]

extern crate alloc;

mod accounts;
mod adjust;
mod asking;
mod battery;
mod clock;
mod device;
mod keyboard;
mod look;
mod pages;
mod programs;
mod view;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use asking::About;
use look::{look_around, name_of};
use uno::drawing::Canvas;
use uno::motion::Spring;
use uno::screen::KeyEvent;
use uno::system::{PowerSaver, WifiInfo, wifi};
use uno::widgets::{Ui, slider_value};
use uno::windows::{Event, Window};
use uno::{Error, keys, sound};
use view::{Network, PAGES, Page, Target, View};

uno::program!(main);

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

/// How often to look for news, in milliseconds.
const REFRESH: u64 = 1000;
/// The page for the keyboard shows which layout counts, so it follows sooner.
const REFRESH_KEYBOARD: u64 = 200;
/// How long a frame lasts while something moves.
const FRAME: u64 = 16;

struct Settings {
    window: Window,
    ui: Ui,
    view: View,
    /// It should be saved as soon as it works.
    is_joining: bool,
    /// Something looks different now.
    is_dirty: bool,
    /// The volume to go back to when the sound is on again.
    before_mute: u8,
    /// When a held button for the clock does its thing again.
    repeat_at: Option<u64>,
}

fn main(argument: &str) {
    if let Err(error) = run(argument) {
        uno::println!("this did not work: {error}");
        uno::exit(1);
    }
}

fn run(argument: &str) -> Result<(), Error> {
    let page = PAGES
        .iter()
        .find(|(name, ..)| name.eq_ignore_ascii_case(argument))
        .map_or(Page::Network, |&(_, page, _)| page);
    let mut settings = Settings {
        window: Window::new("Settings", 860, 580)?,
        ui: Ui::default(),
        view: View::new(page),
        is_joining: false,
        is_dirty: true,
        before_mute: 60,
        repeat_at: None,
    };
    settings.refresh();
    settings.view.follow_volume(true);
    settings.view.follow_saver(true);
    if page == Page::Keyboard {
        settings.open_slot(false);
    }
    // What gets drawn goes here first, so that the window never shows half of it.
    let mut back = Vec::new();
    let mut refreshed = uno::uptime();
    let mut last = refreshed;
    let mut moves = false;
    loop {
        if settings.is_dirty {
            settings.draw(&mut back)?;
        }
        let now = uno::uptime();
        let mut wait = if moves {
            FRAME
        } else {
            (refreshed + settings.pause()).saturating_sub(now)
        };
        if let Some(at) = settings.repeat(now) {
            wait = wait.min(at.saturating_sub(now));
        }
        let mut next = settings.window.next_event(wait);
        loop {
            match next {
                Ok(Event::Close) => return Ok(()),
                Ok(event) => settings.react(event)?,
                Err(Error::TimedOut) => break,
                Err(error) => return Err(error),
            }
            next = settings.window.next_event(0);
        }
        let now = uno::uptime();
        if now >= refreshed + settings.pause() {
            settings.refresh();
            refreshed = now;
        }
        // After resting, the first frame should not jump far.
        let passed = if moves { now - last } else { FRAME };
        last = now;
        let still = settings.view.step(passed.min(100) as u32);
        settings.is_dirty |= still || moves;
        moves = still;
    }
}

impl Settings {
    /// How long to wait before looking around again.
    fn pause(&self) -> u64 {
        match self.view.page {
            Page::Keyboard => REFRESH_KEYBOARD,
            _ => REFRESH,
        }
    }

    fn refresh(&mut self) {
        let model = look_around(self.view.page);
        if model != self.view.model {
            self.view.model = model;
            self.view.follow_saver(false);
            if self.view.hover.held() != Some(Target::Slider) {
                self.view.follow_volume(false);
            }
            self.is_dirty = true;
        }
        if self.is_joining
            && let Ok(current) = wifi::current()
        {
            let problem = match current.problem {
                WifiInfo::WRONG_PASSWORD => "The password is wrong",
                WifiInfo::OTHER_SECURITY => "This kind of security is not supported",
                WifiInfo::REFUSED => "The network does not let this device in, still trying",
                WifiInfo::NOT_FOUND => "The network is not in reach, still trying",
                WifiInfo::NO_ANSWER => "The network does not answer, still trying",
                _ => "",
            };
            if current.state == WifiInfo::CONNECTED {
                self.is_joining = false;
                let message = match wifi::remember() {
                    Ok(()) => "Connected".into(),
                    Err(error) => format!("Connected, but this is not saved: {error}"),
                };
                self.say(message);
            } else if !problem.is_empty() {
                self.say(problem.into());
            }
        }
    }

    pub(crate) fn say(&mut self, message: String) {
        if message != self.view.message {
            self.view.message = message;
            self.is_dirty = true;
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
                let area = self.window.area();
                let (_, scroll) = self.view.list(area);
                let last = scroll.total.saturating_sub(scroll.shown);
                let first = scroll.first.saturating_add_signed(lines as isize).min(last);
                self.is_dirty |= first != self.view.first;
                self.view.first = first;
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
        if let Some(asking) = &mut self.view.asking {
            let (words, dialog) = (&asking.words, &mut asking.dialog);
            let (changed, clicked) =
                words.with(|question| dialog.point(area, question, (x, y), buttons));
            self.is_dirty |= changed;
            if let Some(button) = clicked {
                self.answer(button);
            }
            return;
        }
        let under = self.view.target(area, x, y);
        let was_held = self.view.hover.held();
        let (changed, clicked) = self.view.hover.update(under, buttons);
        self.is_dirty |= changed;
        match self.view.hover.held() {
            // These act when the button goes down, and again while it stays.
            Some(Target::Step(minutes)) if was_held.is_none() => self.start_repeating(minutes),
            Some(Target::Slider) => self.drag_volume(x),
            Some(Target::ScrollBar) => {
                let bar = self.view.bar(area);
                let (_, scroll) = self.view.list(area);
                let half = scroll.thumb(bar).height / 2;
                let first = scroll.first_at(bar, y - half);
                self.is_dirty |= first != self.view.first;
                self.view.first = first;
            }
            _ => {}
        }
        match clicked {
            Some(Target::Page(place)) => self.open(PAGES[place.min(PAGES.len() - 1)].1),
            Some(Target::Leave) => self.leave(),
            Some(Target::Network(place)) => {
                if let Some(network) = self.view.model.networks.get(place) {
                    self.choose_network(network.clone());
                }
            }
            Some(Target::Mute) => self.toggle_mute(),
            Some(Target::Saver) => {
                let saver = self.view.model.saver;
                let is_on = !saver.is_on;
                self.save_power(PowerSaver { is_on, ..saver });
            }
            Some(Target::SaverBelow(place)) => {
                let saver = self.view.model.saver;
                let below = battery::BELOW[place];
                self.save_power(PowerSaver { below, ..saver });
            }
            Some(Target::Slot(is_second)) => self.open_slot(is_second),
            Some(Target::Layout(row)) => self.choose_layout(row),
            Some(Target::Reset) => self.set_shift(0),
            Some(Target::AddUser) => self.ask(About::NewUser, ""),
            Some(Target::Account(how, user)) => self.change_account(how, user),
            Some(Target::DeviceName) => {
                let name = self.view.model.device_name.clone();
                self.ask(About::DeviceName, &name);
            }
            Some(Target::Program(place)) => {
                let program = self.view.model.programs.get(place);
                self.open_program(program.map(|program| program.path.clone()));
            }
            Some(Target::Back) => self.open_program(None),
            Some(Target::Limit(place)) => self.toggle_limit(programs::SWITCHES[place].0),
            _ => {}
        }
        // The sound comes when the slider is let go of, wherever that is.
        if buttons & 1 == 0 && was_held == Some(Target::Slider) {
            beep();
            self.view.follow_volume(false);
        }
    }

    fn drag_volume(&mut self, x: i32) {
        let area = pages::slider_area(self.window.area());
        let volume = ((slider_value(area, x) + 5) / 10) as u8;
        if self.view.model.volume != Some(Ok(volume)) {
            self.set_volume(volume);
        }
        self.view.slider.jump_to(i32::from(volume) * 10);
    }

    fn set_volume(&mut self, volume: u8) {
        match sound::set_volume(volume) {
            Ok(()) => self.view.model.volume = Some(Ok(volume)),
            Err(error) => self.say(error.to_string()),
        }
        self.is_dirty = true;
    }

    fn toggle_mute(&mut self) {
        let Some(Ok(volume)) = self.view.model.volume else {
            return;
        };
        if volume > 0 {
            self.before_mute = volume;
            self.set_volume(0);
        } else {
            self.set_volume(self.before_mute);
            beep();
        }
        self.view.follow_volume(false);
    }

    fn open(&mut self, page: Page) {
        if page == self.view.page {
            return;
        }
        self.view.open(page);
        self.view.model = look_around(page);
        self.view.slider = Spring::new(0, 90, 500);
        self.view.follow_volume(true);
        self.view.follow_saver(true);
        if page == Page::Keyboard {
            self.open_slot(false);
        }
        self.is_dirty = true;
    }

    /// Opens a program on its page, or goes back to the list of all.
    fn open_program(&mut self, path: Option<String>) {
        self.view.open_program = path;
        self.view.message.clear();
        self.view.hover.clear();
        self.view.follow_limits(true);
        self.is_dirty = true;
    }

    fn press(&mut self, key: KeyEvent) {
        if let Some(asking) = &mut self.view.asking {
            let (words, dialog) = (&asking.words, &mut asking.dialog);
            let button = words.with(|question| dialog.press(key, question));
            if let Some(button) = button {
                self.answer(button);
            }
            return;
        }
        let place = self.view.place();
        let volume = match self.view.model.volume {
            Some(Ok(volume)) => Some(volume),
            _ => None,
        };
        match key.code {
            keys::UP => self.open(PAGES[place.saturating_sub(1)].1),
            keys::DOWN => self.open(PAGES[(place + 1).min(PAGES.len() - 1)].1),
            keys::LEFT | keys::RIGHT if volume.is_some() => {
                let volume = volume.unwrap_or(0);
                let volume = if key.code == keys::LEFT {
                    volume.saturating_sub(5)
                } else {
                    (volume + 5).min(100)
                };
                self.set_volume(volume);
                self.view.follow_volume(false);
                beep();
            }
            keys::LEFT | keys::RIGHT if self.view.page == Page::Clock => {
                // Hours, or minutes with Shift.
                let is_fine = key.held & KeyEvent::SHIFT != 0;
                let step = if is_fine { 1 } else { 60 };
                let sign = if key.code == keys::LEFT { -1 } else { 1 };
                self.move_clock(sign * step);
            }
            keys::ESCAPE if self.view.open_program.is_some() => self.open_program(None),
            _ if self.view.page == Page::Keyboard => self.try_key(key),
            _ => {}
        }
    }

    fn leave(&mut self) {
        self.is_joining = false;
        let message = match wifi::leave() {
            Ok(()) => "Not in a Wi-Fi network any more".into(),
            Err(error) => error.to_string(),
        };
        self.say(message);
        self.refresh();
    }

    fn choose_network(&mut self, network: Network) {
        match network.security {
            WifiInfo::UNSUPPORTED => {
                self.say("This kind of security is not supported".into());
            }
            WifiInfo::PASSWORD => {
                // A saved password is good enough.
                if wifi::join(&name_bytes(&network.name), "").is_ok() {
                    self.is_joining = true;
                    self.say(format!("Joining {}", network.name));
                    return;
                }
                let name = network.name.clone();
                self.ask(About::Join(network), &name);
            }
            _ => self.join(&network.name, ""),
        }
    }

    pub(crate) fn join(&mut self, name: &str, password: &str) {
        let message = match wifi::join(&name_bytes(name), password) {
            Ok(()) => {
                self.is_joining = true;
                format!("Joining {name}")
            }
            Err(Error::BadArgument) => "Passwords have from 8 to 63 characters".into(),
            Err(error) => error.to_string(),
        };
        self.say(message);
    }
}

/// The bytes that the network with a shown name has. Names are almost always
/// text, but those that are not have to be looked up again.
fn name_bytes(name: &str) -> Vec<u8> {
    let found = wifi::networks().find(|network| name_of(network) == name);
    found.map_or_else(
        || name.as_bytes().to_vec(),
        |network| network.name_bytes().to_vec(),
    )
}

/// A short tone, to hear how loud it is.
fn beep() {
    const LENGTH: usize = 4800;
    let samples: Vec<sound::Sample> = (0..LENGTH)
        .map(|i| {
            // It gets quiet at both ends, which would click otherwise.
            let loudness = i.min(LENGTH - i).min(400) as i32 * 20;
            let value = if i / 55 % 2 == 0 { loudness } else { -loudness };
            [value as i16; 2]
        })
        .collect();
    let _ = sound::play(&samples);
}
