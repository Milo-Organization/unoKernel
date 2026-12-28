//! Texts, colors, sizes, styles and files of the app and of the system, for `uno.Packed`.
//!
//! Values go to the Java side as groups of numbers: the kind, the value itself, which
//! table a text is from, the last resource that it went through, and the density.
//! Themes are arrays with four numbers for each attribute, in order: the attribute,
//! the kind, the value and the table.

use super::{int, nothing, object};
use crate::machine::object::{NULL, Object};
use crate::machine::threads::{Args, Thread};
use crate::machine::{Native, Outcome, machine, text};
use crate::package::Result as Reading;
use crate::package::dex::Dex;
use crate::package::resources::{Device, Entry, Table, Value, is_reference};
use crate::package::xml::{Document, Event, kind};
use crate::package::zip::Archive;
use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use uno::color::{Look, Scheme, tone};

/// The system or the app, with everything that is in its file.
pub struct Package {
    /// The whole file.
    pub data: &'static [u8],
    pub archive: Archive<'static>,
    table: Option<Table<'static>>,
}

impl Package {
    pub fn new(data: &'static [u8]) -> Reading<Self> {
        let archive = Archive::new(data)?;
        let table = if archive.has("resources.arsc") {
            let data: &'static [u8] = match archive.read("resources.arsc")? {
                Cow::Borrowed(data) => data,
                Cow::Owned(data) => data.leak(),
            };
            Some(Table::new(data)?)
        } else {
            None
        };
        Ok(Self {
            data,
            archive,
            table,
        })
    }

    /// The code of an app, which can be in several parts.
    pub fn code(&self) -> impl Iterator<Item = Reading<Dex>> {
        let names = (1..).map(|number| match number {
            1 => "classes.dex".into(),
            _ => alloc::format!("classes{number}.dex"),
        });
        let names = names.take_while(|name: &String| self.archive.has(name));
        names.map(|name| Dex::new(self.archive.read(&name)?.into_owned()))
    }
}

pub struct Packages {
    pub all: RefCell<Vec<&'static Package>>,
    device: Cell<Device>,
    /// Colors that come from the desktop, by their resource.
    colors: RefCell<BTreeMap<u32, u32>>,
}

impl Default for Packages {
    fn default() -> Self {
        Self {
            all: RefCell::default(),
            device: Cell::new(Device {
                language: *b"en",
                country: *b"US",
                width: 800,
                height: 600,
                density: 160,
                is_dark: false,
                version: 35,
            }),
            colors: RefCell::default(),
        }
    }
}

/// Texts that are in an XML file itself come from this table.
const OWN_TEXTS: u32 = 2;
/// How many resources can stand for each other in a row.
const MOST_STEPS: usize = 24;
const NOTHING: Value = Value {
    kind: kind::NOTHING,
    data: 0,
};

/// A value that no longer stands for another one.
#[derive(Clone, Copy)]
struct Found {
    value: Value,
    source: u32,
    resource: u32,
    density: u32,
}

impl Found {
    const NONE: Self = Self {
        value: NOTHING,
        source: 0,
        resource: 0,
        density: 0,
    };

    fn numbers(self) -> [u32; 5] {
        let Value { kind, data } = self.value;
        [kind.into(), data, self.source, self.resource, self.density]
    }
}

/// Attributes with what a theme or a style says about them, and the table of that.
type Theme = BTreeMap<u32, (Value, u32)>;

impl Packages {
    /// The table that has a resource, and its place in the list.
    fn table(&self, resource: u32) -> Option<(&'static Table<'static>, u32)> {
        let all = self.all.borrow();
        let number = resource >> 24;
        // An app calls itself 0 while it is built.
        let is_right = |package: &&'static Package| {
            let table = package.table.as_ref();
            table.is_some_and(|table| table.number() == number || number == 0)
        };
        let place = all.iter().rposition(is_right)?;
        Some((all[place].table.as_ref()?, place as u32))
    }

    fn entry(&self, resource: u32) -> Option<(Entry, u16, u32)> {
        let (table, source) = self.table(resource)?;
        let (entry, density) = table.find(resource, &self.device.get())?;
        Some((entry, density, source))
    }

    /// Goes on until there is a real value.
    fn resolve(&self, value: Value, source: u32, theme: &Theme) -> Found {
        let mut found = Found {
            value,
            source,
            ..Found::NONE
        };
        for _ in 0..MOST_STEPS {
            let Value { kind, data } = found.value;
            if matches!(kind, kind::THEME | kind::THEME_LATER) {
                let Some(&(value, source)) = theme.get(&data) else {
                    return Found::NONE;
                };
                (found.value, found.source) = (value, source);
            } else if is_reference(found.value) {
                if data == 0 {
                    return Found {
                        value: NOTHING,
                        ..found
                    };
                }
                found.resource = data;
                if let Some(&color) = self.colors.borrow().get(&data) {
                    const COLOR: u8 = 0x1C;
                    found.value = Value {
                        kind: COLOR,
                        data: color | 0xFF << 24,
                    };
                    return found;
                }
                match self.entry(data) {
                    Some((Entry::Value(value), density, source)) => {
                        found.value = value;
                        found.source = source;
                        found.density = density.into();
                    }
                    // A style or a list stays what it is.
                    Some((Entry::Group { .. }, ..)) => {
                        found.value.kind = kind::RESOURCE;
                        return found;
                    }
                    None => return Found::NONE,
                }
            } else {
                return found;
            }
        }
        Found::NONE
    }

    /// Adds what a style says, on top of the ones that it is based on.
    fn add_style(&self, theme: &mut Theme, style: u32, is_strong: bool) {
        let mut styles = Vec::new();
        let mut next = style;
        while next != 0 && styles.len() < 64 {
            let Some((Entry::Group { parent, values }, _, source)) = self.entry(next) else {
                break;
            };
            styles.push((values, source));
            next = parent;
        }
        let mut all = Theme::new();
        for (values, source) in styles.into_iter().rev() {
            let values = values.into_iter();
            all.extend(values.map(|(name, value)| (name, (value, source))));
        }
        for (name, value) in all {
            if is_strong {
                theme.insert(name, value);
            } else {
                theme.entry(name).or_insert(value);
            }
        }
    }

    fn style(&self, value: Value, source: u32, theme: &Theme) -> Theme {
        let found = self.resolve(value, source, theme);
        let mut style = Theme::new();
        if found.resource != 0 {
            self.add_style(&mut style, found.resource, true);
        }
        style
    }

    /// Finds the colors of the desktop by the names that Android and we have for them.
    fn take_look(&self, look: Look) {
        let gray = |amount| uno::drawing::mix(look.seed, 0x80_8080, amount);
        let [light, dark] = [false, true].map(|is_dark| Scheme::new(Look { is_dark, ..look }));
        let seeds = [
            ("accent1", look.seed),
            ("accent2", gray(150)),
            ("accent3", light.tertiary),
            ("neutral1", gray(230)),
            ("neutral2", gray(210)),
            ("error", light.error),
        ];
        let mut colors: Vec<(String, u32)> = Vec::new();
        for (name, seed) in seeds {
            for (shade, light) in TONES {
                let name = alloc::format!("system_{name}_{shade}");
                colors.push((name, tone(seed, light)));
            }
        }
        for (shade, scheme) in [("light", &light), ("dark", &dark)] {
            for (ours, public, color) in roles(scheme) {
                colors.push((alloc::format!("{shade}_{ours}"), color));
                colors.push((alloc::format!("system_{public}_{shade}"), color));
            }
        }
        let all = self.all.borrow();
        if let Some(Some(table)) = all.first().map(|system| &system.table) {
            let numbers = table.numbers_of("color");
            let found = colors
                .into_iter()
                .filter_map(|(name, color)| Some((*numbers.get(&name)?, color)));
            *self.colors.borrow_mut() = found.collect();
        }
    }
}

/// The shades of a color by their public names, and how light each one is.
const TONES: [(u32, u8); 13] = [
    (0, 100),
    (10, 99),
    (50, 95),
    (100, 90),
    (200, 80),
    (300, 70),
    (400, 60),
    (500, 50),
    (600, 40),
    (700, 30),
    (800, 20),
    (900, 10),
    (1000, 0),
];

/// What the colors of a scheme are for: our name, the public name and the color.
fn roles(scheme: &Scheme) -> [(&'static str, &'static str, u32); 15] {
    let same = |name, color| (name, name, color);
    [
        same("primary", scheme.primary),
        same("on_primary", scheme.on_primary),
        same("primary_container", scheme.primary_container),
        same("on_primary_container", scheme.on_primary_container),
        same("secondary_container", scheme.secondary_container),
        same("on_secondary_container", scheme.on_secondary_container),
        same("error", scheme.error),
        same("surface", scheme.surface),
        (
            "container_low",
            "surface_container_low",
            scheme.container_low,
        ),
        ("container", "surface_container", scheme.container),
        (
            "container_high",
            "surface_container_high",
            scheme.container_high,
        ),
        (
            "container_highest",
            "surface_container_highest",
            scheme.container_highest,
        ),
        same("on_surface", scheme.on_surface),
        (
            "on_surface_quiet",
            "on_surface_variant",
            scheme.on_surface_quiet,
        ),
        same("outline", scheme.outline),
    ]
}

fn packages() -> &'static Packages {
    &machine().packages
}

fn theme_from(array: Object) -> Theme {
    let Some(array) = array.some() else {
        return Theme::new();
    };
    let items = array.with_items::<u32, _>(|items| items.to_vec());
    let entries = items.as_chunks::<4>().0.iter();
    entries
        .map(|&[name, kind, data, source]| {
            let kind = kind as u8;
            (name, (Value { kind, data }, source))
        })
        .collect()
}

pub fn int_array(thread: &Thread, numbers: &[u32]) -> Outcome<Object> {
    let array = thread.new_array("[I", numbers.len())?;
    array.with_items::<u32, _>(|items| items.copy_from_slice(numbers));
    Ok(array)
}

pub fn find(class: &str, name: &str) -> Option<Native> {
    if class != "uno/Packed" {
        return None;
    }
    let native: Native = match name {
        "device" => |_, args| {
            let letters = |place| {
                let text = text::read(args.object(place));
                let bytes = text.as_bytes();
                [0, 1].map(|place| bytes.get(place).copied().unwrap_or(0))
            };
            let is_dark = args.flag(3);
            packages().device.set(Device {
                width: args.int(0) as u16,
                height: args.int(1) as u16,
                density: args.int(2) as u16,
                is_dark,
                language: letters(5),
                country: letters(6),
                version: args.int(7) as u16,
            });
            let seed = args.int(4) as u32;
            packages().take_look(Look { seed, is_dark });
            nothing()
        },
        "value" => |thread, args| {
            let value = Value {
                kind: kind::RESOURCE,
                data: args.int(0) as u32,
            };
            let theme = theme_from(args.object(1));
            let found = packages().resolve(value, 0, &theme);
            object(int_array(thread, &found.numbers())?)
        },
        "attribute" => |thread, args| {
            let value = Value {
                kind: kind::THEME,
                data: args.int(1) as u32,
            };
            let theme = theme_from(args.object(0));
            if !theme.contains_key(&value.data) {
                return object(NULL);
            }
            let found = packages().resolve(value, 0, &theme);
            object(int_array(thread, &found.numbers())?)
        },
        "group" => group,
        "text" => |thread, args| {
            let all = packages().all.borrow();
            let table = all
                .get(args.int(0) as usize)
                .and_then(|package| package.table.as_ref());
            match table.map(|table| table.units(args.int(1) as u32)) {
                Some(Ok(units)) => object(thread.new_units(&units)?),
                _ => object(NULL),
            }
        },
        "name" => |thread, args| {
            let resource = args.int(0) as u32;
            let found = packages().table(resource);
            let found = found.and_then(|(table, _)| Some((table, table.names(resource)?)));
            match found {
                Some((table, (kind, name))) => {
                    let name = alloc::format!("{}:{kind}/{name}", table.package());
                    object(thread.new_text(&name)?)
                }
                None => object(NULL),
            }
        },
        "find" => |_, args| {
            let [package, kind, name] = [0, 1, 2].map(|place| text::read(args.object(place)));
            let all = packages().all.borrow();
            let tables = all.iter().filter_map(|package| package.table.as_ref());
            let mut tables = tables.filter(|table| table.package() == package);
            let found = tables.find_map(|table| table.number_of(&kind, &name));
            int(found.unwrap_or(0) as i32)
        },
        "file" => |thread, args| {
            let all = packages().all.borrow();
            let name = text::read(args.object(1));
            let package = all.get(args.int(0) as usize);
            match package.map(|package| package.archive.read(&name)) {
                Some(Ok(bytes)) => object(super::byte_array(thread, &bytes)?),
                _ => object(NULL),
            }
        },
        "files" => |thread, args| {
            let all = packages().all.borrow();
            let start = text::read(args.object(1));
            let names: Vec<&str> = all
                .get(args.int(0) as usize)
                .map(|package| package.archive.names())
                .into_iter()
                .flatten()
                .filter(|name| name.starts_with(&start))
                .collect();
            object(text_array(thread, names.len(), |place| {
                thread.new_text(names[place])
            })?)
        },
        "xml" => open_xml,
        "addStyle" => |thread, args| {
            let mut theme = theme_from(args.object(0));
            packages().add_style(&mut theme, args.int(1) as u32, args.flag(2));
            let numbers: Vec<u32> = theme
                .into_iter()
                .flat_map(|(name, (value, source))| [name, value.kind.into(), value.data, source])
                .collect();
            object(int_array(thread, &numbers)?)
        },
        "styled" => styled,
        _ => return None,
    };
    Some(native)
}

fn text_array(
    thread: &Thread,
    count: usize,
    make: impl Fn(usize) -> Outcome<Object>,
) -> Outcome<Object> {
    let array = thread.new_array("[Ljava/lang/String;", count)?;
    for (place, item) in array.items::<Object>().iter().enumerate() {
        item.set(make(place)?);
    }
    Ok(array)
}

/// A list, a style or the forms of a plural: what it is based on and its table, then
/// the name, the kind and the value of each.
fn group(thread: &Thread, args: Args) -> Outcome {
    let found = packages().entry(args.int(0) as u32);
    let Some((Entry::Group { parent, values }, _, source)) = found else {
        return object(NULL);
    };
    let mut numbers = alloc::vec![parent, source];
    for (name, value) in values {
        numbers.extend([name, value.kind.into(), value.data]);
    }
    object(int_array(thread, &numbers)?)
}

/// The parts of a packed XML file, as one array for what happens and one for the texts.
/// Elements start with 1, the line, their name and how many attributes follow. Each
/// has its space, its name, its resource, its text, its kind and its value. The end of
/// one is 2, the line and the name. Text is 3, the line and the text. Nothing is -1.
fn open_xml(thread: &Thread, args: Args) -> Outcome {
    let all = packages().all.borrow();
    let name = text::read(args.object(1));
    let package = all.get(args.int(0) as usize);
    let document = package
        .and_then(|package| package.archive.read(&name).ok())
        .and_then(|data| Document::new(&data).ok());
    let Some(document) = document else {
        return object(NULL);
    };
    let mut numbers = Vec::new();
    for (line, event) in &document.events {
        match event {
            Event::Start { name, attributes } => {
                numbers.extend([1, *line, *name, attributes.len() as u32]);
                for attribute in attributes {
                    numbers.extend([
                        attribute.space.unwrap_or(u32::MAX),
                        attribute.name,
                        attribute.resource,
                        attribute.text.unwrap_or(u32::MAX),
                        attribute.kind.into(),
                        attribute.data,
                    ]);
                }
            }
            Event::End { name } => numbers.extend([2, *line, *name]),
            Event::Text(text) => numbers.extend([3, *line, *text]),
        }
    }
    let result = thread.new_array("[Ljava/lang/Object;", 2)?;
    let items = result.items::<Object>();
    items[0].set(int_array(thread, &numbers)?);
    let texts = &document.texts;
    items[1].set(text_array(thread, texts.len(), |place| {
        thread.new_units(&texts[place])
    })?);
    object(result)
}

/// What an element, its style and the theme say about some attributes. What is closer
/// to the element counts more.
fn styled(thread: &Thread, args: Args) -> Outcome {
    let theme = theme_from(args.object(0));
    let mut own: Vec<(u32, Value)> = Vec::new();
    let mut own_style = Theme::new();
    if let Some(events) = args.object(1).some() {
        let events = events.items::<u32>();
        let place = args.int(2) as usize;
        for number in 0..events[place + 3].get() as usize {
            let get = |field: usize| events[place + 4 + 6 * number + field].get();
            let value = Value {
                kind: get(4) as u8,
                data: get(5),
            };
            if get(2) != 0 {
                own.push((get(2), value));
            }
        }
        let style = args.int(3);
        if style >= 0 {
            let get = |field: usize| events[place + 4 + 6 * style as usize + field].get();
            let value = Value {
                kind: get(4) as u8,
                data: get(5),
            };
            own_style = packages().style(value, OWN_TEXTS, &theme);
        }
    }
    let (from_theme, fallback) = (args.int(5) as u32, args.int(6) as u32);
    let of_theme = Value {
        kind: kind::THEME,
        data: from_theme,
    };
    let mut usual = if from_theme == 0 {
        Theme::new()
    } else {
        packages().style(of_theme, 0, &theme)
    };
    if usual.is_empty() && fallback != 0 {
        packages().add_style(&mut usual, fallback, true);
    }
    let wanted = args.object(4).with_items::<u32, _>(|items| items.to_vec());
    let mut numbers = Vec::with_capacity(wanted.len() * 5);
    for name in wanted {
        let in_element = own.iter().find(|(own, _)| *own == name);
        let choices = [
            in_element.map(|&(_, value)| (value, OWN_TEXTS)),
            own_style.get(&name).copied(),
            usual.get(&name).copied(),
            theme.get(&name).copied(),
        ];
        // The first one counts, even if it says that there is nothing.
        let mut choices = choices.into_iter().flatten();
        let found = choices.find(|(value, _)| value.kind != kind::NOTHING || value.data == 1);
        let found = found.map_or(Found::NONE, |(value, source)| {
            packages().resolve(value, source, &theme)
        });
        numbers.extend(found.numbers());
    }
    object(int_array(thread, &numbers)?)
}
