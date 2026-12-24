//! The lists in the ACPI tables of what a device uses.

/// The parts that the kernel needs to know.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resource<'a> {
    /// Its first port.
    Ports(u16),
    /// The address and size of its registers.
    Memory(u32, u32),
    /// It sits on an I2C bus: its number there, the speed in steps per second, and
    /// the name of the controller.
    I2c {
        address: u16,
        speed: u32,
        controller: &'a str,
    },
    /// It pulls this pin of another device to get attention.
    Pin {
        number: u16,
        active_low: bool,
        controller: &'a str,
    },
}

fn word(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn double(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

/// Text that ends with a zero.
fn name(data: &[u8], at: usize) -> Option<&str> {
    let text = data.get(at..)?.split(|&byte| byte == 0).next()?;
    str::from_utf8(text).ok()
}

fn parse<'a>(kind: u8, data: &'a [u8]) -> Option<Resource<'a>> {
    const PORTS: u8 = 0x47;
    const FIXED_PORTS: u8 = 0x4B;
    const MEMORY: u8 = 0x85;
    const FIXED_MEMORY: u8 = 0x86;
    const PIN: u8 = 0x8C;
    const BUS: u8 = 0x8E;

    // The offsets here start behind the kind, and the length if it has one.
    match kind {
        PORTS => Some(Resource::Ports(word(data, 1)?)),
        FIXED_PORTS => Some(Resource::Ports(word(data, 0)?)),
        FIXED_MEMORY => Some(Resource::Memory(double(data, 1)?, double(data, 5)?)),
        MEMORY => Some(Resource::Memory(double(data, 1)?, double(data, 13)?)),
        PIN => {
            const FOR_INTERRUPTS: u8 = 0;
            // The specification counts from the kind, which is three bytes more.
            let place = |at: usize| usize::from(word(data, at - 3)?).checked_sub(3);
            (*data.get(1)? == FOR_INTERRUPTS).then_some(())?;
            Some(Resource::Pin {
                number: word(data, place(14)?)?,
                active_low: word(data, 4)? >> 1 & 0b11 == 1,
                controller: name(data, place(17)?)?,
            })
        }
        BUS => {
            const I2C: u8 = 1;
            (*data.get(2)? == I2C).then_some(())?;
            let own = usize::from(word(data, 7)?);
            Some(Resource::I2c {
                speed: double(data, 9)?,
                address: word(data, 13)?,
                controller: name(data, 9 + own)?,
            })
        }
        _ => None,
    }
}

pub fn list(mut data: &[u8]) -> impl Iterator<Item = Resource<'_>> {
    const END: u8 = 0x79;
    const IS_LONG: u8 = 1 << 7;
    core::iter::from_fn(move || {
        loop {
            let (&kind, rest) = data.split_first()?;
            if kind & !0b111 == END & !0b111 {
                return None;
            }
            let (length, rest) = if kind & IS_LONG != 0 {
                (word(rest, 0)?.into(), rest.get(2..)?)
            } else {
                (usize::from(kind & 0b111), rest)
            };
            let (own, next) = rest.split_at_checked(length)?;
            data = next;
            if let Some(resource) = parse(kind, own) {
                return Some(resource);
            }
        }
    })
}

pub fn self_test() {
    // A touchpad, with the bus that it is on and the pin that it pulls.
    let touchpad = [
        0x8E, 0x19, 0, 1, 0, 1, 2, 0, 0, 1, 6, 0, 0x80, 0x1A, 6, 0, 0x2C, 0, 0x5C, 0x5F, 0x53,
        0x42, 0x2E, 0x49, 0x32, 0x43, 0x41, 0, 0x8C, 0x20, 0, 1, 0, 1, 0, 0x12, 0, 3, 0, 0, 0, 0,
        0x17, 0, 0, 0x19, 0, 0x23, 0, 0, 0, 0x12, 0, 0x5C, 0x5F, 0x53, 0x42, 0x2E, 0x47, 0x50,
        0x49, 0x4F, 0, 0x79, 0,
    ];
    let expected = [
        Resource::I2c {
            address: 0x2C,
            speed: 400_000,
            controller: "\\_SB.I2CA",
        },
        Resource::Pin {
            number: 18,
            active_low: true,
            controller: "\\_SB.GPIO",
        },
    ];
    assert!(list(&touchpad).eq(expected));
    // Its controller: an interrupt, which is not needed, and registers.
    let controller = [
        0x23, 0, 4, 1, 0x86, 9, 0, 1, 0, 0x20, 0xDC, 0xFE, 0, 0x10, 0, 0, 0x79, 0,
    ];
    assert!(list(&controller).eq([Resource::Memory(0xFEDC_2000, 0x1000)]));
    for end in 0..touchpad.len() {
        list(&touchpad[..end]).for_each(drop);
        let mut damaged = touchpad;
        damaged[end] ^= 0xFF;
        list(&damaged).for_each(drop);
    }
}
