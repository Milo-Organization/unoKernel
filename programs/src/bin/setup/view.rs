//! What the window of the installer looks like. This only draws, so that it can
//! be tried without the system.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use uno::abi::InstallPlace;
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::text::{self, Style};
use uno::widgets::{
    BUTTON_HEIGHT, Button, Dialog, Hover, Kind, Question, Row, SWITCH_HEIGHT, SWITCH_WIDTH, Ui,
    group_corners, wrapped,
};

const SIDE: i32 = 28;
const LIST: i32 = 112;
const ROW: i32 = 76;
const GAP: i32 = 4;
const OPTION: i32 = 64;

/// The things that the pointer can be over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Disk(usize),
    First,
    Install,
}

pub enum Stage {
    Choosing,
    Working,
    /// What came out, and whether it worked.
    Done(bool, String),
}

pub struct View {
    pub disks: Vec<InstallPlace>,
    pub chosen: usize,
    /// The firmware should start it without being asked.
    pub is_first: bool,
    pub hover: Hover<Target>,
    pub asking: Option<(Dialog, String)>,
    pub stage: Stage,
}

pub fn size_text(size: u64) -> String {
    match size >> 30 {
        0 => format!("{} MiB", size >> 20),
        size => format!("{size} GiB"),
    }
}

pub fn can_use(place: &InstallPlace) -> bool {
    matches!(place.state, InstallPlace::READY | InstallPlace::UPDATE)
}

fn description(place: &InstallPlace) -> String {
    let size = size_text(place.size);
    match place.state {
        InstallPlace::READY => {
            let room = size_text(place.room);
            format!("{size}. Uses the {room} that are free, and changes nothing else.")
        }
        InstallPlace::UPDATE => format!("{size}. It is on here already. This replaces it."),
        InstallPlace::NO_ROOM => {
            format!("{size}. Needs 1 GiB that belongs to no partition.")
        }
        InstallPlace::OTHER_TABLE => format!("{size}. Something else uses all of this disk."),
        _ => format!("{size}. Its partition table is damaged or unusual."),
    }
}

impl View {
    pub fn question(title: &str) -> Question<'_> {
        Question {
            icon: Some(Icon::SAVE),
            title,
            text: "Partitions that are there stay as they are. Still, have a copy of everything \
                   that matters to you before you go on.",
            buttons: &[("Cancel", Kind::Text), ("Install", Kind::Filled)],
        }
    }

    pub fn place(&self) -> Option<&InstallPlace> {
        self.disks.get(self.chosen).filter(|place| can_use(place))
    }

    fn row(window: Area, place: usize) -> Area {
        let y = LIST + place as i32 * (ROW + GAP);
        Area::new(SIDE, y, window.width - 2 * SIDE, ROW)
    }

    fn option(window: Area) -> Area {
        let y = window.height - 24 - BUTTON_HEIGHT - 16 - OPTION;
        Area::new(SIDE, y, window.width - 2 * SIDE, OPTION)
    }

    fn button(window: Area) -> Area {
        let width = Button::new("Install", Kind::Filled).width();
        let y = window.height - 24 - BUTTON_HEIGHT;
        Area::new(window.width - SIDE - width, y, width, BUTTON_HEIGHT)
    }

    /// What is under the pointer.
    pub fn target(&self, window: Area, x: i32, y: i32) -> Option<Target> {
        if !matches!(self.stage, Stage::Choosing) || self.disks.is_empty() {
            return None;
        }
        if Self::button(window).contains(x, y) {
            return self.place().map(|_| Target::Install);
        }
        if Self::option(window).contains(x, y) {
            return Some(Target::First);
        }
        let places = 0..self.disks.len();
        let mut rows = places.filter(|&place| Self::row(window, place).contains(x, y));
        rows.find(|&place| can_use(&self.disks[place]))
            .map(Target::Disk)
    }

    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui) {
        let window = canvas.area();
        canvas.fill(window, ui.scheme.surface);
        match &self.stage {
            Stage::Choosing if self.disks.is_empty() => {
                let text = "Only disks inside of the device count, not USB sticks.";
                ui.empty(canvas, window, Icon::SAVE, "There is no disk", text);
            }
            Stage::Choosing => self.draw_choice(canvas, ui, window),
            Stage::Working => {
                let text = "This takes up to a minute. Do not turn the device off.";
                ui.empty(canvas, window, Icon::SAVE, "Installing…", text);
            }
            Stage::Done(has_worked, text) => {
                let (icon, title) = if *has_worked {
                    (Icon::CHECK, "It is installed")
                } else {
                    (Icon::INFO, "This did not work")
                };
                ui.empty(canvas, window, icon, title, text);
            }
        }
        if let Some((dialog, title)) = &self.asking {
            dialog.draw(canvas, ui, window, &Self::question(title));
        }
    }

    fn draw_choice(&self, canvas: &mut Canvas, ui: &Ui, window: Area) {
        let scheme = &ui.scheme;
        let title = "Install on this device";
        canvas.write(SIDE, 24, Style::TITLE, title, scheme.on_surface);
        let quiet = scheme.on_surface_quiet;
        let intro = "Choose the disk. All programs that it started with come along, but not \
                     your files and settings.";
        let line = Style::SMALL.line_height();
        for (i, part) in wrapped(Style::SMALL, intro, window.width - 2 * SIDE)
            .take(2)
            .enumerate()
        {
            canvas.write(SIDE, 62 + i as i32 * line, Style::SMALL, part, quiet);
        }

        for (place, disk) in self.disks.iter().enumerate() {
            let is_usable = can_use(disk);
            let subtitle = description(disk);
            let name = disk.model();
            let mut row = Row::new(if name.is_empty() { "A disk" } else { name });
            row.subtitle = &subtitle;
            row.is_chosen = is_usable && place == self.chosen;
            row.touch = self.hover.touch(Target::Disk(place));
            row.icon = Some(if is_usable {
                (Icon::SAVE, scheme.primary, scheme.on_primary)
            } else {
                (Icon::SAVE, scheme.container_highest, quiet)
            });
            let corners = group_corners(place, self.disks.len());
            row.draw(canvas, ui, Self::row(window, place), corners);
        }

        let mut row = Row::new("Start it when the device turns on");
        row.subtitle = if self.is_first {
            "Other systems are in the boot menu of the firmware."
        } else {
            "The other system starts. This one is in the firmware's boot menu."
        };
        row.touch = self.hover.touch(Target::First);
        row.end = SWITCH_WIDTH;
        let end = row.draw(canvas, ui, Self::option(window), group_corners(0, 1));
        let y = end.y + (end.height - SWITCH_HEIGHT) / 2;
        let place = Area::new(end.x, y, SWITCH_WIDTH, SWITCH_HEIGHT);
        let part = if self.is_first { 256 } else { 0 };
        ui.switch(canvas, place, part, self.hover.touch(Target::First));

        let mut button = Button::new("Install", Kind::Filled);
        button.is_off = self.place().is_none();
        button.touch = self.hover.touch(Target::Install);
        button.draw(canvas, ui, Self::button(window));
        let hint = "Tab changes the switch, Enter goes on";
        let area = Self::button(window);
        let width = text::width(Style::SMALL, hint);
        if area.x - SIDE > width {
            let place = Area::new(SIDE, area.y, width + 8, area.height);
            canvas.write_left(place, Style::SMALL, hint, scheme.outline);
        }
    }
}
