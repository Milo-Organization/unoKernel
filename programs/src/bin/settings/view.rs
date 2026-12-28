//! What the window of the settings looks like. This only draws, from what
//! `main.rs` has found out, so that it can be tried without the system.

use super::asking::Asking;
use super::programs::SWITCHES;
use super::{accounts, battery, clock, device, keyboard, pages, programs};
use alloc::string::String;
use alloc::vec::Vec;
use uno::abi::{PowerInfo, WifiInfo};
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::motion::Spring;
use uno::system::{BatteryInfo, ChosenLayouts, PowerSample, PowerSaver};
use uno::text::Style;
use uno::widgets::{Hover, NavItem, Scroll, Ui};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Network,
    Sound,
    Battery,
    Keyboard,
    Clock,
    Accounts,
    Programs,
    Device,
    Tasks,
}

pub const PAGES: [(&str, Page, Icon); 9] = [
    ("Network", Page::Network, Icon::WIFI),
    ("Sound", Page::Sound, Icon::VOLUME_UP),
    ("Battery", Page::Battery, Icon::BATTERY),
    ("Keyboard", Page::Keyboard, Icon::KEYBOARD),
    ("Clock", Page::Clock, Icon::SCHEDULE),
    ("Accounts", Page::Accounts, Icon::PERSON),
    ("Programs", Page::Programs, Icon::APPS),
    ("Device", Page::Device, Icon::MEMORY),
    ("Tasks", Page::Tasks, Icon::BAR_CHART),
];

#[derive(Clone, PartialEq, Debug)]
pub struct Network {
    pub name: String,
    pub security: u32,
    /// In dBm.
    pub signal: i32,
}

/// Someone who can use the device.
#[derive(Clone, PartialEq, Debug)]
pub struct Person {
    pub number: u16,
    pub name: String,
    /// There is a password.
    pub is_safe: bool,
    pub is_me: bool,
}

/// A program, and what it may not do.
#[derive(Clone, PartialEq, Debug)]
pub struct Allowed {
    /// What the kernel calls it: a name, or a path for those that did not come with
    /// the system.
    pub path: String,
    pub name: String,
    pub is_added: bool,
    pub limits: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Task {
    pub id: u64,
    pub name: String,
    pub is_program: bool,
    pub threads: u32,
    pub is_running: bool,
}

/// A program that keeps the processors busy.
#[derive(Clone, PartialEq, Debug)]
pub struct Eater {
    pub name: String,
    /// How long it has used a processor.
    pub seconds: u64,
    /// The part of what all of them have used.
    pub percent: u8,
}

/// What the window shows. Only the part for the page that is open is filled in.
#[derive(Clone, PartialEq, Debug)]
pub struct Model {
    /// The address of this device, or why there is none.
    pub address: Option<Result<[u8; 4], String>>,
    /// What Wi-Fi is doing and the name of the network, if there is a card.
    pub wifi: Option<(u32, String)>,
    pub networks: Vec<Network>,
    pub volume: Option<Result<u8, String>>,
    /// All memory, and what is free of it, in bytes.
    pub memory: (u64, u64),
    pub files: Option<Result<(u64, u64), String>>,
    pub screen: (u32, u32),
    /// The names of all keyboard layouts, and the number of the one in use.
    pub layouts: Vec<String>,
    pub layout: usize,
    pub chosen_layouts: ChosenLayouts,
    pub clock: Option<Result<u64, String>>,
    /// How far the clock is moved, in minutes.
    pub shift: i32,
    /// How long the device has been running, in minutes.
    pub running: u64,
    pub power: (u32, u32, u32),
    pub batteries: Vec<BatteryInfo>,
    /// How full the batteries were in the last day.
    pub history: Vec<PowerSample>,
    pub saver: PowerSaver,
    pub eaters: Vec<Eater>,
    pub tasks: Vec<Task>,
    /// Root is the first one.
    pub accounts: Vec<Person>,
    pub programs: Vec<Allowed>,
    pub device_name: String,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            address: None,
            wifi: None,
            networks: Vec::new(),
            volume: None,
            memory: (0, 0),
            files: None,
            screen: (0, 0),
            layouts: Vec::new(),
            layout: 0,
            chosen_layouts: ChosenLayouts::default(),
            clock: None,
            shift: 0,
            running: 0,
            power: (0, 0, 0),
            batteries: Vec::new(),
            history: Vec::new(),
            saver: PowerSaver::DEFAULT,
            eaters: Vec::new(),
            tasks: Vec::new(),
            accounts: Vec::new(),
            programs: Vec::new(),
            device_name: String::new(),
        }
    }
}

impl Model {
    pub fn has_battery(&self) -> bool {
        self.power.0 & PowerInfo::HAS_BATTERY != 0
    }

    pub fn name_of(&self, user: u16) -> &str {
        let mut all = self.accounts.iter();
        all.find(|person| person.number == user)
            .map_or("", |person| &person.name)
    }

    /// Whether there is anything to leave.
    pub fn can_leave(&self) -> bool {
        matches!(&self.wifi, Some((state, _)) if *state != WifiInfo::NOT_CONNECTED)
    }
}

/// The things that the pointer can be over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Page(usize),
    Leave,
    Network(usize),
    Slider,
    Mute,
    Saver,
    /// One of the choices for when saving power starts by itself.
    SaverBelow(usize),
    /// The first or the second keyboard layout, which the list then changes.
    Slot(bool),
    /// A row in the list of layouts.
    Layout(usize),
    /// Minus or plus for the clock, with the minutes that it adds.
    Step(i32),
    Reset,
    AddUser,
    /// How to change someone, one of the numbers in `account`, and who that is.
    Account(u64, u16),
    Program(usize),
    /// One of the switches for the program that is open.
    Limit(usize),
    Back,
    DeviceName,
    ScrollBar,
}

pub struct View {
    pub page: Page,
    pub model: Model,
    /// The first row of the list on the page.
    pub first: usize,
    pub hover: Hover<Target>,
    pub asking: Option<Asking>,
    /// What happened last, at the bottom.
    pub message: String,
    /// Where the pill behind the chosen page is.
    pub pill: Spring,
    /// Where the slider is, from 0 to 1000.
    pub slider: Spring,
    /// How far on the switch for no sound is, from 0 to 256.
    pub mute: Spring,
    /// The same for saving power.
    pub saver: Spring,
    /// The last change of the clock or the keyboard could not be kept.
    pub is_unsaved: bool,
    /// The list on the page for the keyboard changes the second layout.
    pub is_second: bool,
    /// What someone typed to try the keyboard.
    pub tried: String,
    /// The path of the program that is open on its page.
    pub open_program: Option<String>,
    /// How far on its switches are, from 0 to 256.
    pub switches: [Spring; SWITCHES.len()],
}

pub const NAV_ROW: i32 = 48;
const TOP: i32 = 68;

impl View {
    pub fn new(page: Page) -> Self {
        let mut view = Self {
            page,
            model: Model::default(),
            first: 0,
            hover: Hover::default(),
            asking: None,
            message: String::new(),
            pill: Spring::new(0, 60, 360),
            slider: Spring::new(0, 90, 500),
            mute: Spring::new(0, 75, 420),
            saver: Spring::new(0, 75, 420),
            is_unsaved: false,
            is_second: false,
            tried: String::new(),
            open_program: None,
            switches: [Spring::new(0, 75, 420); SWITCHES.len()],
        };
        view.pill.jump_to(view.place() as i32 * (NAV_ROW + 4));
        view
    }

    pub fn place(&self) -> usize {
        PAGES
            .iter()
            .position(|&(_, page, _)| page == self.page)
            .unwrap_or(0)
    }

    pub fn open(&mut self, page: Page) {
        self.page = page;
        self.first = 0;
        self.is_unsaved = false;
        self.tried.clear();
        self.is_second = false;
        self.open_program = None;
        self.asking = None;
        self.message.clear();
        self.hover.clear();
        self.pill.go_to(self.place() as i32 * (NAV_ROW + 4));
    }

    /// Moves the slider to where the volume is now.
    pub fn follow_volume(&mut self, is_at_once: bool) {
        if let Some(Ok(volume)) = self.model.volume {
            let value = i32::from(volume) * 10;
            let mute = if volume == 0 { 256 } else { 0 };
            if is_at_once {
                self.slider.jump_to(value);
                self.mute.jump_to(mute);
            } else {
                self.slider.go_to(value);
                self.mute.go_to(mute);
            }
        }
    }

    /// Moves the switch for saving power to what is chosen.
    pub fn follow_saver(&mut self, is_at_once: bool) {
        let value = if self.model.saver.is_on { 256 } else { 0 };
        if is_at_once {
            self.saver.jump_to(value);
        } else {
            self.saver.go_to(value);
        }
    }

    /// The program that is open on its page.
    pub fn program(&self) -> Option<&Allowed> {
        let path = self.open_program.as_ref()?;
        let mut all = self.model.programs.iter();
        all.find(|program| program.path == *path)
    }

    /// Moves the switches to what the open program may do.
    pub fn follow_limits(&mut self, is_at_once: bool) {
        let limits = self.program().map_or(0, |program| program.limits);
        for (switch, (what, ..)) in self.switches.iter_mut().zip(SWITCHES) {
            let value = if limits & what == 0 { 256 } else { 0 };
            if is_at_once {
                switch.jump_to(value);
            } else {
                switch.go_to(value);
            }
        }
    }

    pub fn step(&mut self, milliseconds: u32) -> bool {
        let mut moves = self.pill.step(milliseconds);
        moves |= self.slider.step(milliseconds);
        moves |= self.mute.step(milliseconds);
        moves |= self.saver.step(milliseconds);
        for switch in &mut self.switches {
            moves |= switch.step(milliseconds);
        }
        if let Some(asking) = &mut self.asking {
            moves |= asking.dialog.step(milliseconds);
        }
        moves
    }

    /// A small window only has room for the icons of the navigation.
    pub fn side(window: Area) -> i32 {
        if window.width < 620 { 76 } else { 224 }
    }

    pub fn nav_area(window: Area, place: usize) -> Area {
        Area::new(
            12,
            16 + place as i32 * (NAV_ROW + 4),
            Self::side(window) - 24 + 12,
            NAV_ROW,
        )
    }

    /// Below the title, where the page is.
    pub fn body(window: Area) -> Area {
        let x = Self::side(window) + 12;
        Area::new(x, TOP, window.width - x - 20, window.height - TOP - 12)
    }

    /// The part of the page that a list scrolls in, and how many rows fit.
    pub fn list(&self, window: Area) -> (Area, Scroll) {
        let body = Self::body(window);
        if self.page == Page::Battery {
            return (body, battery::scroll(self, body));
        }
        let (top, row, total) = match self.page {
            Page::Network => (
                pages::NETWORK_LIST,
                pages::NETWORK_ROW,
                self.model.networks.len(),
            ),
            Page::Keyboard => (keyboard::LIST, keyboard::ROW, keyboard::rows(self)),
            Page::Tasks => (pages::TASK_LIST, pages::TASK_ROW, self.model.tasks.len()),
            Page::Accounts => {
                let users = self.model.accounts.len().saturating_sub(1);
                (accounts::LIST, accounts::ROW, users)
            }
            Page::Programs if self.program().is_none() => {
                (programs::LIST, programs::ROW, self.model.programs.len())
            }
            _ => (0, 1, 0),
        };
        let bottom = if self.message.is_empty() { 0 } else { 48 };
        let area = Area::new(body.x, body.y + top, body.width, body.height - top - bottom);
        let shown = ((area.height + 2) / (row + 2)).max(1) as usize;
        let scroll = Scroll {
            total,
            shown,
            first: self.first.min(total.saturating_sub(shown)),
        };
        (area, scroll)
    }

    /// Where the bar of the list is.
    pub fn bar(&self, window: Area) -> Area {
        let (area, _) = self.list(window);
        Area::new(area.right() + 4, area.y, 12, area.height)
    }

    /// What is under the pointer.
    pub fn target(&self, window: Area, x: i32, y: i32) -> Option<Target> {
        for place in 0..PAGES.len() {
            if Self::nav_area(window, place).contains(x, y) {
                return Some(Target::Page(place));
            }
        }
        let (list, scroll) = self.list(window);
        let has_bar = scroll.total > scroll.shown;
        if has_bar && self.bar(window).contains(x, y) {
            return Some(Target::ScrollBar);
        }
        match self.page {
            Page::Network => {
                if self.model.can_leave() && pages::leave_area(window).contains(x, y) {
                    return Some(Target::Leave);
                }
                let shown = scroll.shown.min(scroll.total - scroll.first);
                (0..shown)
                    .find(|&row| pages::network_row(list, row).contains(x, y))
                    .map(|row| Target::Network(scroll.first + row))
            }
            Page::Sound if pages::slider_area(window).contains(x, y) => Some(Target::Slider),
            Page::Sound => pages::mute_area(window)
                .contains(x, y)
                .then_some(Target::Mute),
            Page::Battery => battery::target(self, window, x, y),
            Page::Keyboard => {
                for is_second in [false, true] {
                    if keyboard::slot_area(window, is_second).contains(x, y) {
                        return Some(Target::Slot(is_second));
                    }
                }
                let shown = scroll.shown.min(scroll.total - scroll.first);
                (0..shown)
                    .find(|&row| keyboard::row_area(list, row).contains(x, y))
                    .map(|row| Target::Layout(scroll.first + row))
            }
            Page::Clock => clock::target(self, window, x, y),
            Page::Accounts => accounts::target(self, window, x, y),
            Page::Programs => programs::target(self, window, x, y),
            Page::Device => device::rename_area(window)
                .contains(x, y)
                .then_some(Target::DeviceName),
            _ => None,
        }
    }

    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui) {
        let scheme = &ui.scheme;
        let window = canvas.area();
        canvas.fill(window, scheme.surface);
        let is_narrow = Self::side(window) < 100;
        let first = Self::nav_area(window, 0);
        let pill = first.moved(0, self.pill.value());
        ui.nav_pill(canvas, pill);
        for (place, &(name, page, icon)) in PAGES.iter().enumerate() {
            let item = NavItem {
                icon,
                text: if is_narrow { "" } else { name },
                colors: scheme.accent(place),
                touch: self.hover.touch(Target::Page(place)),
            };
            item.draw(canvas, ui, Self::nav_area(window, place), page == self.page);
        }
        let body = Self::body(window);
        let title = PAGES[self.place()].0;
        let place = Area::new(body.x + 4, 14, body.width - 8, 42);
        canvas.write_left(place, Style::TITLE_LARGE, title, scheme.on_surface);
        match self.page {
            Page::Network => pages::network(canvas, ui, self),
            Page::Sound => pages::sound(canvas, ui, self),
            Page::Battery => battery::draw(canvas, ui, self),
            Page::Keyboard => keyboard::draw(canvas, ui, self),
            Page::Clock => clock::draw(canvas, ui, self),
            Page::Accounts => accounts::draw(canvas, ui, self),
            Page::Programs => programs::draw(canvas, ui, self),
            Page::Device => device::device(canvas, ui, self),
            Page::Tasks => device::tasks(canvas, ui, self),
        }
        let (list, scroll) = self.list(window);
        if !list.is_empty() {
            let touch = self.hover.touch(Target::ScrollBar);
            scroll.draw(canvas, ui, self.bar(window), touch);
        }
        if !self.message.is_empty() {
            let style = Style::LABEL;
            let width = (uno::text::width(style, &self.message) + 40).min(body.width);
            let pill = Area::new(body.x, window.height - 52, width, 38);
            canvas.shadow(pill, 19, 16, 4, 0, 60);
            canvas.round(pill, 19, scheme.container_highest, 256);
            canvas.write_in(pill.inside(8), style, &self.message, scheme.on_surface);
        }
        if let Some(asking) = &self.asking {
            let Asking { words, dialog, .. } = asking;
            words.with(|question| dialog.draw(canvas, ui, window, question));
        }
    }
}
