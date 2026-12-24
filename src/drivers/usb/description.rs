//! What USB devices say about themselves: a list of parts, which each start with
//! their length and kind.

const INTERFACE: u8 = 4;
const ENDPOINT: u8 = 5;
/// Follows an endpoint of a USB 3 device.
const COMPANION: u8 = 0x30;

// Kinds of endpoints.
pub const BULK: u8 = 2;
pub const INTERRUPT: u8 = 3;

/// One of the things that a device can do, or one way of doing it.
#[derive(Clone, Copy, Debug)]
pub struct Interface<'a> {
    pub number: u8,
    /// Which of several ways this is.
    pub setting: u8,
    /// Class, subclass and protocol, which say what kind of device it is.
    pub class: [u8; 3],
    /// Everything that belongs to it.
    details: &'a [u8],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Endpoint {
    /// Its number and direction.
    pub address: u8,
    pub kind: u8,
    pub packet_size: u16,
    /// How many more packets it takes at once.
    pub burst: u8,
    /// How often to ask, as the device writes it.
    pub interval: u8,
}

/// Goes through a list. Ends early if it is damaged.
fn parts(mut list: &[u8]) -> impl Iterator<Item = &[u8]> {
    core::iter::from_fn(move || {
        let length = usize::from(*list.first()?);
        let (part, rest) = list.split_at_checked(length)?;
        list = rest;
        (length >= 2).then_some(part)
    })
}

/// All interfaces in the description of a configuration.
pub fn interfaces(mut list: &[u8]) -> impl Iterator<Item = Interface<'_>> {
    core::iter::from_fn(move || {
        loop {
            let length = usize::from(*list.first()?);
            let (part, rest) = list.split_at_checked(length)?;
            if length < 2 {
                return None;
            }
            list = rest;
            if let [_, INTERFACE, number, setting, _, class @ .., _] = part
                && let Ok(class) = class.try_into()
            {
                let details = parts(rest).take_while(|part| part[1] != INTERFACE);
                let size = details.map(<[u8]>::len).sum();
                return Some(Interface {
                    number: *number,
                    setting: *setting,
                    class,
                    details: &rest[..size],
                });
            }
        }
    })
}

impl<'a> Interface<'a> {
    /// The details of one kind.
    pub fn details(&self, kind: u8) -> impl Iterator<Item = &'a [u8]> {
        parts(self.details).filter(move |part| part[1] == kind)
    }

    /// How long the description of an input device's reports is.
    pub fn report_description_size(&self) -> Option<usize> {
        const DETAILS: u8 = 0x21;
        let details = self.details(DETAILS).next()?;
        let size = u16::from_le_bytes([*details.get(7)?, *details.get(8)?]);
        Some(size.into())
    }

    /// The first endpoint of a kind and direction.
    pub fn endpoint(&self, kind: u8, is_input: bool) -> Option<Endpoint> {
        let mut details = parts(self.details);
        while let Some(part) = details.next() {
            if let &[
                _,
                ENDPOINT,
                address,
                attributes,
                size_low,
                size_high,
                interval,
                ..,
            ] = part
                && attributes & 0b11 == kind
                && (address & 0x80 != 0) == is_input
                && address & 0xF != 0
            {
                let burst = match details.next() {
                    Some(&[_, COMPANION, burst, ..]) => burst.min(15),
                    _ => 0,
                };
                return Some(Endpoint {
                    address,
                    kind,
                    packet_size: u16::from_le_bytes([size_low, size_high]) & 0x7FF,
                    burst,
                    interval,
                });
            }
        }
        None
    }
}

pub fn self_test() {
    // A gaming keyboard: a mouse first, then the keyboard.
    let description = [
        9, 2, 59, 0, 2, 1, 0, 0xA0, 50, // configuration
        9, 4, 0, 0, 1, 3, 1, 2, 0, // mouse
        9, 0x21, 0x11, 1, 0, 1, 0x22, 52, 0, // more about it
        7, 5, 0x81, 3, 4, 0, 10, // its endpoint
        9, 4, 1, 0, 1, 3, 1, 1, 0, // keyboard
        9, 0x21, 0x11, 1, 0, 1, 0x22, 63, 0, //
        7, 5, 0x82, 3, 8, 0, 4,
    ];
    let find = |description: &[u8]| {
        let keyboard = interfaces(description).find(|i| i.class == [3, 1, 1])?;
        assert_eq!((keyboard.number, keyboard.setting), (1, 0));
        keyboard.endpoint(INTERRUPT, true)
    };
    let expected = Endpoint {
        address: 0x82,
        kind: INTERRUPT,
        packet_size: 8,
        burst: 0,
        interval: 4,
    };
    assert_eq!(find(&description), Some(expected));
    let mouse = interfaces(&description).next().expect("it comes first");
    assert_eq!(mouse.details(0x21).next().map(|part| part[7]), Some(52));
    assert_eq!(mouse.endpoint(INTERRUPT, false), None);
    for length in 0..description.len() {
        assert_eq!(find(&description[..length]), None);
    }
    let mut damaged = description;
    for (offset, &byte) in description.iter().enumerate() {
        for value in [0, 1, 0xFF] {
            damaged[offset] = value;
            for interface in interfaces(&damaged) {
                let _ = interface.endpoint(INTERRUPT, true);
            }
        }
        damaged[offset] = byte;
    }

    // Both directions of a USB 3 drive.
    let drive = [
        9, 4, 0, 0, 2, 8, 6, 0x50, 0, 7, 5, 0x81, 2, 0, 4, 0, 6, 0x30, 15, 0, 0, 0, //
        7, 5, 2, 2, 0, 4, 0, 6, 0x30, 3, 0, 0, 0,
    ];
    let drive = interfaces(&drive).next().expect("there is one");
    let input = drive.endpoint(BULK, true).expect("there is one");
    assert_eq!((input.packet_size, input.burst), (1024, 15));
    let output = drive.endpoint(BULK, false).expect("there is one");
    assert_eq!((output.address, output.burst), (2, 3));
}
