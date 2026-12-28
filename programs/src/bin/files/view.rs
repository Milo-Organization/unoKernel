//! What the window of the file browser looks like. This only draws, so that it
//! can be tried without the system.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use uno::calendar::Date;
use uno::drawing::{Area, Canvas};
use uno::icons::Icon;
use uno::text::{self, Style};
use uno::widgets::{Dialog, Hover, IconButton, Kind, Question, Scroll, Touch, Ui};

pub const TOP: i32 = 56;
/// Where the rows start, below the names of the columns.
pub const LIST: i32 = TOP + 28;
pub const ROW: i32 = 40;
const STATUS: i32 = 30;
/// The room at the right of the list for the scroll bar.
const BAR: i32 = 16;
/// The room that dates and sizes need.
const DATE: i32 = 150;
const SIZE: i32 = 90;

pub struct Entry {
    pub name: String,
    pub is_folder: bool,
    /// A USB stick or SD card, or the folder that has them.
    pub is_drive: bool,
    pub size: u64,
    /// Zero if it is not known.
    pub changed: u64,
}

/// The things that the pointer can be over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Back,
    Up,
    /// To the USB sticks and SD cards.
    Drives,
    /// A part of the path: so many folders from the top.
    Crumb(usize),
    NewFolder,
    NewFile,
    Copy,
    Paste,
    Rename,
    Delete,
    Row(usize),
    ScrollBar,
}

/// What someone is being asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    NewFile,
    NewFolder,
    Rename,
    Delete,
    DeleteFolder,
    /// Starts a program that did not come with the system.
    Run,
}

pub struct Asking {
    pub action: Action,
    pub dialog: Dialog,
    pub title: String,
}

impl Asking {
    pub fn question(action: Action, title: &str) -> Question<'_> {
        let (icon, text, buttons): (_, _, &[(&str, Kind)]) = match action {
            Action::NewFile => (
                Icon::FILE,
                "Choose a name for the new file.",
                &[("Cancel", Kind::Text), ("Create", Kind::Filled)],
            ),
            Action::NewFolder => (
                Icon::FOLDER,
                "Choose a name for the new folder.",
                &[("Cancel", Kind::Text), ("Create", Kind::Filled)],
            ),
            Action::Rename => (
                Icon::EDIT,
                "Choose another name.",
                &[("Cancel", Kind::Text), ("Rename", Kind::Filled)],
            ),
            Action::Delete => (
                Icon::DELETE,
                "This cannot be undone.",
                &[("Cancel", Kind::Text), ("Delete", Kind::Danger)],
            ),
            Action::DeleteFolder => (
                Icon::DELETE,
                "Everything in this folder goes too, and this cannot be undone.",
                &[("Cancel", Kind::Text), ("Delete all", Kind::Danger)],
            ),
            Action::Run => (
                Icon::TERMINAL,
                "It can read and change all of your files. Only run programs from people \
                 that you trust.",
                &[("Cancel", Kind::Text), ("Run", Kind::Filled)],
            ),
        };
        Question {
            icon: Some(icon),
            title,
            text,
            buttons,
        }
    }
}

#[derive(Default)]
pub struct View {
    /// Starts and ends with a slash.
    pub folder: String,
    pub entries: Vec<Entry>,
    pub chosen: usize,
    /// The first entry in the window.
    pub first: usize,
    pub hover: Hover<Target>,
    pub asking: Option<Asking>,
    pub status: String,
    /// The status says that something did not work.
    pub is_problem: bool,
    pub can_go_back: bool,
    /// The names of the USB sticks and SD cards.
    pub drives: Vec<String>,
}

/// The icon for a file, by the ending of its name.
fn icon_of(entry: &Entry) -> Icon {
    if entry.is_drive {
        return Icon::USB_FILL;
    }
    if entry.is_folder {
        return Icon::FOLDER_FILL;
    }
    let ending = entry.name.rsplit_once('.').map_or("", |(_, ending)| ending);
    let is = |all: &[&str]| all.iter().any(|one| one.eq_ignore_ascii_case(ending));
    if is(&["jpg", "jpeg", "png", "bmp", "ppm", "gif"]) {
        Icon::IMAGE
    } else if is(&[
        "txt", "md", "log", "csv", "rs", "c", "h", "py", "sh", "html",
    ]) {
        Icon::NOTES
    } else if is(&["wav", "mp3", "ogg", "mid"]) {
        Icon::MUSIC_NOTE
    } else if is(&["toml", "json", "ini", "cfg", "conf"]) {
        Icon::SETTINGS
    } else if is(&["apk"]) {
        Icon::APPS
    } else if is(&["elf", "efi"]) {
        Icon::TERMINAL
    } else {
        Icon::FILE
    }
}

pub fn size_text(size: u64) -> String {
    match size {
        0..10_240 => format!("{size} B"),
        10_240..10_485_760 => format!("{} KiB", size >> 10),
        10_485_760..10_737_418_240 => format!("{} MiB", size >> 20),
        _ => format!("{} GiB", size >> 30),
    }
}

fn date_text(seconds: u64) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let date = Date::from_seconds(seconds);
    let month = MONTHS[usize::from(date.month.clamp(1, 12) - 1)];
    format!(
        "{} {month} {}, {:02}:{:02}",
        date.day, date.year, date.hour, date.minute
    )
}

impl View {
    pub fn list_area(window: Area) -> Area {
        Area::new(
            8,
            LIST,
            window.width - 8 - BAR,
            window.height - LIST - STATUS,
        )
    }

    pub fn bar_area(window: Area) -> Area {
        Area::new(window.width - 14, LIST, 12, window.height - LIST - STATUS)
    }

    pub fn scroll(&self, window: Area) -> Scroll {
        let shown = (Self::list_area(window).height / ROW).max(1) as usize;
        Scroll {
            total: self.entries.len(),
            shown,
            first: self.first.min(self.entries.len().saturating_sub(shown)),
        }
    }

    fn button_area(window: Area, target: Target) -> Area {
        let from_right = |place: i32| Area::new(window.width - 12 - 36 - 40 * place, 10, 36, 36);
        match target {
            Target::Back => Area::new(10, 10, 36, 36),
            Target::Up => Area::new(48, 10, 36, 36),
            Target::Drives => Area::new(86, 10, 36, 36),
            Target::Delete => from_right(0),
            Target::Rename => from_right(1),
            Target::Paste => from_right(2),
            Target::Copy => from_right(3),
            Target::NewFile => from_right(4),
            Target::NewFolder => from_right(5),
            _ => Area::default(),
        }
    }

    const BUTTONS: [Target; 9] = [
        Target::Back,
        Target::Up,
        Target::Drives,
        Target::NewFolder,
        Target::NewFile,
        Target::Copy,
        Target::Paste,
        Target::Rename,
        Target::Delete,
    ];

    /// The one for sticks is only there with them.
    fn buttons(&self) -> impl Iterator<Item = Target> + use<> {
        let has_drives = !self.drives.is_empty();
        let all = Self::BUTTONS.into_iter();
        all.filter(move |&target| has_drives || target != Target::Drives)
    }

    fn is_off(&self, target: Target) -> bool {
        match target {
            Target::Back => !self.can_go_back,
            Target::Up => self.folder.len() <= 1,
            Target::Copy | Target::Rename | Target::Delete => self.entries.is_empty(),
            _ => false,
        }
    }

    /// The pill that the path is in.
    fn path_area(&self, window: Area) -> Area {
        let left = if self.drives.is_empty() { 96 } else { 134 };
        Area::new(left, 10, window.width - left - 12 - 6 * 40 - 8, 36)
    }

    /// The parts of the path and where they are: the top folder first, which
    /// only has an icon. Parts that do not fit are left out from the start.
    pub fn crumbs(&self, window: Area) -> Vec<(Area, usize, &str)> {
        const GAP: i32 = 18;
        let path = self.path_area(window);
        let names = self.folder.split('/').filter(|name| !name.is_empty());
        let widths: Vec<(&str, i32)> = names
            .map(|name| (name, (text::width(Style::LABEL, name) + 24).min(180)))
            .collect();
        let room = path.width - 40;
        let mut used = 0;
        let mut first = widths.len();
        while first > 0 && used + widths[first - 1].1 + GAP <= room {
            used += widths[first - 1].1 + GAP;
            first -= 1;
        }
        let mut crumbs = Vec::new();
        let mut x = path.x + 4;
        crumbs.push((Area::new(x, path.y + 4, 28, 28), 0, ""));
        x += 28 + GAP;
        for (level, &(name, width)) in widths.iter().enumerate().skip(first) {
            crumbs.push((Area::new(x, path.y + 4, width, 28), level + 1, name));
            x += width + GAP;
        }
        crumbs
    }

    /// What is under the pointer.
    pub fn target(&self, window: Area, x: i32, y: i32) -> Option<Target> {
        for target in self.buttons() {
            if Self::button_area(window, target).contains(x, y) {
                return (!self.is_off(target)).then_some(target);
            }
        }
        if let Some(&(_, level, _)) = self
            .crumbs(window)
            .iter()
            .find(|(area, ..)| area.contains(x, y))
        {
            return Some(Target::Crumb(level));
        }
        let scroll = self.scroll(window);
        if scroll.total > scroll.shown && Self::bar_area(window).contains(x, y) {
            return Some(Target::ScrollBar);
        }
        let list = Self::list_area(window);
        if list.contains(x, y) {
            let place = scroll.first + ((y - list.y) / ROW) as usize;
            return (place < self.entries.len()).then_some(Target::Row(place));
        }
        None
    }

    pub fn draw(&self, canvas: &mut Canvas, ui: &Ui) {
        let scheme = &ui.scheme;
        let window = canvas.area();
        canvas.fill(window, scheme.surface);
        for target in self.buttons() {
            let icon = match target {
                Target::Back => Icon::ARROW_BACK,
                Target::Up => Icon::ARROW_UP,
                Target::Drives => Icon::USB,
                Target::Copy => Icon::COPY,
                Target::Paste => Icon::CONTENT_PASTE,
                Target::NewFolder => Icon::FOLDER,
                Target::NewFile => Icon::FILE,
                Target::Rename => Icon::EDIT,
                _ => Icon::DELETE,
            };
            let mut button = IconButton::new(icon);
            button.is_off = self.is_off(target);
            button.touch = self.hover.touch(target);
            let area = Self::button_area(window, target);
            button.draw(canvas, ui, area);
            // A small plus says that these two make something new.
            if matches!(target, Target::NewFolder | Target::NewFile) {
                let (x, y) = (area.x + 26, area.y + 25);
                canvas.circle(x, y, 7, scheme.surface, 256);
                let place = Area::new(x - 7, y - 7, 14, 14);
                canvas.icon(place, 14, Icon::ADD, scheme.primary);
            }
        }
        self.draw_path(canvas, ui, window);
        self.draw_list(canvas, ui, window);
        let style = Style::SMALL;
        let place = Area::new(20, window.height - STATUS, window.width - 40, STATUS - 4);
        let color = if self.is_problem {
            scheme.error
        } else {
            scheme.on_surface_quiet
        };
        canvas.write_left(place, style, &self.status, color);
        if let Some(asking) = &self.asking {
            let question = Asking::question(asking.action, &asking.title);
            asking.dialog.draw(canvas, ui, window, &question);
        }
    }

    fn draw_path(&self, canvas: &mut Canvas, ui: &Ui, window: Area) {
        let scheme = &ui.scheme;
        let path = self.path_area(window);
        canvas.round(path, 18, scheme.container, 256);
        let crumbs = self.crumbs(window);
        let last = crumbs.last().map_or(0, |&(_, level, _)| level);
        for (place, &(area, level, name)) in crumbs.iter().enumerate() {
            let is_here = level == last;
            let color = if is_here {
                scheme.on_secondary_container
            } else {
                scheme.on_surface_quiet
            };
            let touch = self.hover.touch(Target::Crumb(level));
            if is_here {
                let fill = ui.touched(scheme.secondary_container, color, touch);
                canvas.round(area, 14, fill, 256);
            } else if touch != Touch::None {
                canvas.round(area, 14, scheme.on_surface, 24);
            }
            if level == 0 {
                canvas.icon(area, 18, Icon::HOME, color);
            } else {
                canvas.write_in(area.inside(6), Style::LABEL, name, color);
            }
            if place > 0 {
                let arrow = Area::new(area.x - 17, area.y, 16, area.height);
                canvas.icon(arrow, 16, Icon::CHEVRON_RIGHT, scheme.outline);
            }
        }
    }

    fn draw_list(&self, canvas: &mut Canvas, ui: &Ui, window: Area) {
        let scheme = &ui.scheme;
        let list = Self::list_area(window);
        let quiet = scheme.on_surface_quiet;
        if self.entries.is_empty() {
            let area = Area::new(0, TOP, window.width, window.height - TOP - STATUS);
            let text = "Make a new file or folder with the buttons above.";
            ui.empty(canvas, area, Icon::FOLDER, "This folder is empty", text);
            return;
        }
        let small = Style::SMALL;
        let date_at = list.right() - DATE;
        let size_end = date_at - 24;
        let is_wide = window.width >= 520;
        let header = TOP + 8;
        canvas.write(list.x + 52, header, small, "Name", quiet);
        if is_wide {
            let width = text::width(small, "Size");
            canvas.write(size_end - width, header, small, "Size", quiet);
            canvas.write(date_at, header, small, "Changed", quiet);
        }
        let scroll = self.scroll(window);
        let clip = canvas.clip;
        canvas.clip = clip.overlap(&list);
        let shown = self.entries.iter().enumerate().skip(scroll.first);
        for (place, entry) in shown.take(scroll.shown + 1) {
            let y = list.y + (place - scroll.first) as i32 * ROW;
            let row = Area::new(list.x, y, list.width, ROW);
            let is_chosen = place == self.chosen;
            let touch = self.hover.touch(Target::Row(place));
            let body = Area::new(row.x, row.y + 1, row.width, row.height - 2);
            let (on, soft) = if is_chosen {
                let on = scheme.on_secondary_container;
                let color = ui.touched(scheme.secondary_container, on, touch);
                canvas.round(body, 14, color, 256);
                (on, on)
            } else {
                if touch != Touch::None {
                    canvas.round(body, 14, scheme.on_surface, 18);
                }
                (scheme.on_surface, quiet)
            };
            let tint = if entry.is_folder {
                scheme.primary
            } else {
                soft
            };
            let icon = Area::new(row.x + 14, row.y, 24, ROW);
            canvas.icon(icon, 22, icon_of(entry), tint);
            let end = if is_wide {
                size_end - SIZE
            } else {
                list.right() - 12
            };
            let name = Area::new(row.x + 52, row.y, end - row.x - 52, ROW);
            canvas.write_left(name, Style::BODY, &entry.name, on);
            if !is_wide {
                continue;
            }
            let line = row.y + (ROW - small.line_height()) / 2;
            if !entry.is_folder {
                let size = size_text(entry.size);
                let width = text::width(small, &size);
                canvas.write(size_end - width, line, small, &size, soft);
            }
            if entry.changed != 0 {
                let date = date_text(entry.changed);
                canvas.write(date_at, line, small, &date, soft);
            }
        }
        canvas.clip = clip;
        let touch = self.hover.touch(Target::ScrollBar);
        scroll.draw(canvas, ui, Self::bar_area(window), touch);
    }
}
