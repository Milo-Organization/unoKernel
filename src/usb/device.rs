//! USB devices: finding out what they are, and using keyboards and hubs.

use super::controller::{
    ADDRESS_DEVICE, CONFIGURE, Controller, EVALUATE, Failure, MAX_DEVICES, Ring,
};
use super::keys::KeyState;
use crate::cpu::timer;
use crate::pci::SharedPage;
use crate::task;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Full = 1,
    Low = 2,
    High = 3,
}

/// How often to look for changes on hubs, in milliseconds. The tests need a lot
/// of traffic.
const HUB_INTERVAL: u64 = if cfg!(feature = "self-test") { 10 } else { 250 };

/// Where a device is connected.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// The port of the controller that leads there.
    pub root_port: u8,
    /// The hub that it is connected to, if it is not the controller itself.
    pub hub: Option<u8>,
    /// Its port on that hub.
    pub port: u8,
    /// How many hubs are on the way.
    pub depth: u8,
    /// The port to take at each hub, with 4 bits for each.
    pub route: u32,
    pub speed: Speed,
    /// The fast hub that talks to a slower device for the controller, and its
    /// port there.
    pub translator: Option<(u8, u8)>,
}

pub struct Device {
    pub place: Place,
    /// Describes the device to the controller.
    pub input: SharedPage,
    /// The controller's own description.
    output: SharedPage,
    /// For requests, which every device understands.
    pub control: Ring,
    pub control_result: Option<bool>,
    pub buffer: SharedPage,
    pub role: Role,
}

pub enum Role {
    Unknown,
    Keyboard(Keyboard),
    Hub(Hub),
}

pub struct Keyboard {
    pub endpoint: u8,
    pub ring: Ring,
    report: SharedPage,
    report_size: u16,
    pub has_failed: bool,
    failures: u32,
    keys: KeyState,
}

pub struct Hub {
    port_count: u8,
    ports: [PortState; 16],
    next_check: u64,
    was_checked: bool,
}

/// What the kernel knows about a port.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PortState {
    Empty,
    /// Something is there, and starting it did not work this many times.
    Trying(u8),
    /// Something is there, which is either in use or of no use.
    Done,
}

impl PortState {
    /// Returns the state after an attempt to start a device.
    pub fn after(self, result: Result<(), Failure>) -> Self {
        const ATTEMPTS: u8 = 3;
        match (result, self) {
            (Ok(()), _) | (_, Self::Trying(ATTEMPTS)) => Self::Done,
            (Err(_), Self::Trying(count)) => Self::Trying(count + 1),
            (Err(_), _) => Self::Trying(1),
        }
    }
}

impl Device {
    /// # Safety
    /// The controller must not use the device any more.
    pub unsafe fn free(self) {
        // SAFETY: the caller promises that this is over.
        unsafe {
            self.input.free();
            self.output.free();
            self.control.free();
            self.buffer.free();
            if let Role::Keyboard(mut keyboard) = self.role {
                keyboard.keys.release_all();
                keyboard.ring.free();
                keyboard.report.free();
            }
        }
    }
}

impl Keyboard {
    /// Asks for the next report.
    pub fn queue_report(&mut self) {
        const NORMAL: u32 = 1 << 10;
        const REPORT_WHEN_SHORT: u32 = 1 << 2;
        const REPORT_WHEN_DONE: u32 = 1 << 5;

        let address = self.report.address();
        self.ring.push([
            address as u32,
            (address >> 32) as u32,
            self.report_size.into(),
            NORMAL | REPORT_WHEN_SHORT | REPORT_WHEN_DONE,
        ]);
    }

    /// Handles a report, and asks for the next one.
    pub fn receive(&mut self) {
        self.failures = 0;
        self.keys.update(self.report.read(0));
        self.queue_report();
    }
}

/// The request to read a description of the device.
fn get_descriptor(kind: u8, length: u16) -> [u8; 8] {
    let [low, high] = length.to_le_bytes();
    [0x80, 6, 0, kind, 0, 0, low, high]
}

const DEVICE: u8 = 1;
const CONFIGURATION: u8 = 2;

/// How to use a keyboard, from its descriptions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyboardInfo {
    interface: u8,
    /// Its number and direction.
    endpoint: u8,
    report_size: u16,
    /// How often to ask, as the device writes it.
    interval: u8,
}

/// Looks for a keyboard in the description of a device, which consists of parts
/// that start with their length and kind. A device can have several functions.
fn find_keyboard(mut description: &[u8]) -> Option<KeyboardInfo> {
    const INTERFACE: u8 = 4;
    const ENDPOINT: u8 = 5;
    /// An input device, with the simple reports for firmware, for keyboards.
    const IS_KEYBOARD: [u8; 3] = [3, 1, 1];

    let mut interface = None;
    while let [length, kind, ..] = *description {
        let (part, rest) = description.split_at_checked(usize::from(length))?;
        match (kind, part) {
            (INTERFACE, [_, _, number, setting, _, class @ .., _]) if part.len() == 9 => {
                interface = (*setting == 0 && class == IS_KEYBOARD).then_some(*number);
            }
            // One that sends data by itself, from the device to us.
            (ENDPOINT, &[_, _, endpoint, 3, size_low, size_high, interval, ..])
                if endpoint & 0x80 != 0 && endpoint & 0xF != 0 =>
            {
                if let Some(interface) = interface {
                    return Some(KeyboardInfo {
                        interface,
                        endpoint,
                        report_size: u16::from_le_bytes([size_low, size_high]) & 0x7FF,
                        interval,
                    });
                }
            }
            _ => {}
        }
        if length < 2 {
            return None;
        }
        description = rest;
    }
    None
}

/// Turns the time between reports into the controller's unit: a power of two,
/// times an eighth of a millisecond.
fn encode_interval(interval: u8, speed: Speed) -> u32 {
    let interval = u32::from(interval.max(1));
    match speed {
        Speed::High => (interval - 1).min(15),
        Speed::Full | Speed::Low => (interval * 8).ilog2().clamp(3, 10),
    }
}

impl Controller {
    /// Starts a device that just got connected. A device that the kernel has no
    /// use for is not an error.
    pub fn attach(&mut self, place: Place) -> Result<(), Failure> {
        let number = self.enable_device()?;
        let result = self.set_up(number, place);
        let is_useful = result.is_ok()
            && self
                .device(number)
                .is_ok_and(|device| !matches!(device.role, Role::Unknown));
        if !is_useful {
            self.disable_device(number);
        }
        result
    }

    /// Forgets a device, and everything behind it.
    pub fn detach(&mut self, number: u8) {
        for other in 1..=MAX_DEVICES as u8 {
            let is_behind = self
                .device(other)
                .is_ok_and(|device| device.place.hub == Some(number));
            if is_behind {
                self.detach(other);
            }
        }
        self.disable_device(number);
    }

    /// Forgets what was connected to a port.
    pub fn detach_from(&mut self, root_port: u8, hub: Option<u8>, port: u8) {
        for number in 1..=MAX_DEVICES as u8 {
            let is_there = self.device(number).is_ok_and(|device| {
                let place = &device.place;
                (place.root_port, place.hub, place.port) == (root_port, hub, port)
            });
            if is_there {
                self.detach(number);
            }
        }
    }

    fn set_up(&mut self, number: u8, place: Place) -> Result<(), Failure> {
        let long_addresses = self.long_addresses;
        let device = Device {
            place,
            input: SharedPage::new(long_addresses)?,
            output: SharedPage::new(long_addresses)?,
            control: Ring::new(long_addresses)?,
            control_result: None,
            buffer: SharedPage::new(long_addresses)?,
            role: Role::Unknown,
        };
        self.contexts
            .write(usize::from(number) * 8, device.output.address());
        self.devices[usize::from(number) - 1] = Some(device);

        // Slow devices can only take little at a time, and some of them do not
        // say how much before the kernel has asked.
        let mut packet_size = match place.speed {
            Speed::High => 64,
            Speed::Full | Speed::Low => 8,
        };
        self.describe_control(number, packet_size)?;
        self.describe_device(ADDRESS_DEVICE, number)?;
        task::sleep(10); // devices may need this to get used to the address

        self.request(number, get_descriptor(DEVICE, 8))?;
        let real_size: u8 = self.device(number)?.buffer.read(7);
        if place.speed == Speed::Full && real_size != packet_size {
            if !matches!(real_size, 8 | 16 | 32 | 64) {
                return Err(Failure::Nonsense);
            }
            packet_size = real_size;
            self.describe_control(number, packet_size)?;
            self.describe_device(EVALUATE, number)?;
        }

        self.request(number, get_descriptor(DEVICE, 18))?;
        let class: u8 = self.device(number)?.buffer.read(4);
        self.request(number, get_descriptor(CONFIGURATION, 9))?;
        let size: [u8; 2] = self.device(number)?.buffer.read(2);
        let size = u16::from_le_bytes(size).clamp(9, 1024);
        self.request(number, get_descriptor(CONFIGURATION, size))?;
        let mut description = [0; 1024];
        let description = &mut description[..usize::from(size)];
        self.device(number)?.buffer.copy_to(description);
        let configuration = description[5];

        const HUB: u8 = 9;
        let keyboard = find_keyboard(description);
        if class != HUB && keyboard.is_none() {
            return Ok(());
        }
        self.request(number, [0, 9, configuration, 0, 0, 0, 0, 0])?;
        match keyboard {
            Some(info) => self.set_up_keyboard(number, info),
            None => self.set_up_hub(number),
        }
    }

    /// Describes the device itself, and the endpoint for requests.
    fn describe_control(&mut self, number: u8, packet_size: u8) -> Result<(), Failure> {
        const CONTROL: u32 = 4 << 3;
        const RETRIES: u32 = 3 << 1;

        let size = self.context_size;
        let Device {
            place,
            input,
            control,
            ..
        } = self.device(number)?;
        input.clear();
        input.write(4, 0b11u32); // both of these are here
        let translator = place.translator.unwrap_or((0, 0));
        input.write(
            size,
            [
                1 << 27 | (place.speed as u32) << 20 | place.route,
                u32::from(place.root_port) << 16,
                u32::from(translator.1) << 8 | u32::from(translator.0),
            ],
        );
        let position = control.position();
        input.write(
            size * 2,
            [
                0,
                u32::from(packet_size) << 16 | CONTROL | RETRIES,
                position as u32,
                (position >> 32) as u32,
                8,
            ],
        );
        Ok(())
    }

    /// Prepares changes to the description that the controller has. `changes`
    /// has a bit for each part, and `last` is the highest endpoint in use.
    fn begin_changes(&mut self, number: u8, changes: u32, last: u8) -> Result<(), Failure> {
        let size = self.context_size;
        let device = self.device(number)?;
        let [a, b, c]: [u32; 3] = device.output.read(0);
        device.input.clear();
        device.input.write(4, changes);
        let a = a & !(0x1F << 27) | u32::from(last) << 27;
        device.input.write(size, [a, b, c]);
        Ok(())
    }

    fn set_up_keyboard(&mut self, number: u8, info: KeyboardInfo) -> Result<(), Failure> {
        const INTERRUPT_IN: u32 = 7 << 3;
        const RETRIES: u32 = 3 << 1;

        if !(8..=1024).contains(&info.report_size) {
            return Err(Failure::Nonsense);
        }
        // Always the same simple reports, and only when something changes. Some
        // refuse the second one, which does no harm.
        self.request(number, [0x21, 0x0B, 0, 0, info.interface, 0, 0, 0])?;
        let _ = self.request(number, [0x21, 0x0A, 0, 0, info.interface, 0, 0, 0]);

        let ring = Ring::new(self.long_addresses)?;
        let report = SharedPage::new(self.long_addresses)?;
        let position = ring.position();
        // Every number has two endpoints, and this one is for input.
        let endpoint = (info.endpoint & 0xF) * 2 + 1;
        self.begin_changes(number, 1 | 1 << endpoint, endpoint)?;
        let offset = self.context_size * (usize::from(endpoint) + 1);
        let device = self.device(number)?;
        let interval = encode_interval(info.interval, device.place.speed);
        let size = u32::from(info.report_size);
        device.input.write(
            offset,
            [
                interval << 16,
                size << 16 | INTERRUPT_IN | RETRIES,
                position as u32,
                (position >> 32) as u32,
                size << 16 | 8,
            ],
        );
        device.role = Role::Keyboard(Keyboard {
            endpoint,
            ring,
            report,
            report_size: info.report_size,
            has_failed: false,
            failures: 0,
            keys: KeyState::new(),
        });
        self.describe_device(CONFIGURE, number)?;
        self.listen(number)
    }

    fn set_up_hub(&mut self, number: u8) -> Result<(), Failure> {
        const IS_HUB: u32 = 1 << 26;
        const MAX_DEPTH: u8 = 5;

        self.request(number, [0xA0, 6, 0, 0x29, 0, 0, 9, 0])?;
        let description: [u8; 9] = self.device(number)?.buffer.read(0);
        // The route to a device only has room for this many.
        let port_count = description[2].min(15);
        let think_time = u32::from(description[3] >> 5 & 0b11);
        let power_delay = u64::from(description[5]) * 2;

        self.begin_changes(number, 1, 1)?;
        let size = self.context_size;
        let device = self.device(number)?;
        if device.place.depth >= MAX_DEPTH {
            return Err(Failure::Nonsense);
        }
        let [a, b, c]: [u32; 3] = device.input.read(size);
        let think_time = match device.place.speed {
            Speed::High => think_time << 16,
            _ => 0,
        };
        device.input.write(
            size,
            [a | IS_HUB, b | u32::from(port_count) << 24, c | think_time],
        );
        self.describe_device(CONFIGURE, number)?;

        for port in 1..=port_count {
            self.set_port(number, port, PORT_POWER)?;
        }
        self.device(number)?.role = Role::Hub(Hub {
            port_count,
            ports: [PortState::Empty; 16],
            // The devices need some time after that.
            next_check: timer::milliseconds() + power_delay + 100,
            was_checked: false,
        });
        Ok(())
    }

    fn set_port(&mut self, hub: u8, port: u8, feature: u8) -> Result<(), Failure> {
        self.request(hub, [0x23, 3, feature, 0, port, 0, 0, 0])
    }

    fn clear_port(&mut self, hub: u8, port: u8, feature: u8) -> Result<(), Failure> {
        self.request(hub, [0x23, 1, feature, 0, port, 0, 0, 0])
    }

    /// Returns the state of a hub's port, and what has changed about it.
    fn read_hub_port(&mut self, hub: u8, port: u8) -> Result<(u16, u16), Failure> {
        self.request(hub, [0xA3, 0, 0, 0, port, 0, 4, 0])?;
        let [a, b, c, d]: [u8; 4] = self.device(hub)?.buffer.read(0);
        Ok((u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d])))
    }

    /// Looks for new devices on all hubs, and for ones that are gone. Returns
    /// whether that is still going on.
    pub fn check_hubs(&mut self) -> bool {
        let mut is_busy = false;
        for number in 1..=MAX_DEVICES as u8 {
            let Ok(Device {
                role: Role::Hub(hub),
                ..
            }) = self.device(number)
            else {
                continue;
            };
            let now = timer::milliseconds();
            if now < hub.next_check {
                is_busy |= !hub.was_checked;
                continue;
            }
            hub.next_check = now + HUB_INTERVAL;
            hub.was_checked = true;
            for port in 1..=hub.port_count {
                // It can fail when the hub itself is gone, which shows elsewhere.
                match self.check_hub_port(number, port) {
                    Ok(changed) => is_busy |= changed,
                    Err(_) => break,
                }
            }
        }
        is_busy
    }

    fn port_state(&mut self, hub: u8, port: u8) -> Result<&mut PortState, Failure> {
        match &mut self.device(hub)?.role {
            Role::Hub(hub) => Ok(&mut hub.ports[usize::from(port)]),
            _ => Err(Failure::Refused),
        }
    }

    fn check_hub_port(&mut self, hub: u8, port: u8) -> Result<bool, Failure> {
        let (state, changes) = self.read_hub_port(hub, port)?;
        let root_port = self.device(hub)?.place.root_port;
        if changes & CONNECTED != 0 {
            self.clear_port(hub, port, CHANGED_CONNECTION)?;
            self.detach_from(root_port, Some(hub), port);
            *self.port_state(hub, port)? = PortState::Empty;
        }
        let known = *self.port_state(hub, port)?;
        if state & CONNECTED == 0 || known == PortState::Done {
            return Ok(changes & CONNECTED != 0);
        }
        // Wait until the plug is all the way in.
        task::sleep(100);
        let result = self
            .reset_hub_port(hub, port)
            .and_then(|place| self.attach(place));
        *self.port_state(hub, port)? = known.after(result);
        Ok(true)
    }

    /// Prepares a new device on a hub.
    fn reset_hub_port(&mut self, hub: u8, port: u8) -> Result<Place, Failure> {
        self.set_port(hub, port, PORT_RESET)?;
        let until = timer::milliseconds() + 1000;
        let state = loop {
            task::sleep(20);
            let (state, changes) = self.read_hub_port(hub, port)?;
            if changes & RESETTING != 0 && state & RESETTING == 0 {
                break state;
            }
            if timer::milliseconds() > until {
                return Err(Failure::NoAnswer);
            }
        };
        self.clear_port(hub, port, CHANGED_RESET)?;
        if state & ENABLED == 0 {
            return Err(Failure::Refused);
        }
        task::sleep(20);

        let speed = match (state & LOW_SPEED != 0, state & HIGH_SPEED != 0) {
            (true, _) => Speed::Low,
            (_, true) => Speed::High,
            _ => Speed::Full,
        };
        let parent = self.device(hub)?.place;
        Ok(Place {
            root_port: parent.root_port,
            hub: Some(hub),
            port,
            depth: parent.depth + 1,
            route: parent.route | u32::from(port) << (4 * parent.depth),
            speed,
            translator: match (speed, parent.speed) {
                (Speed::High, _) => None,
                (_, Speed::High) => Some((hub, port)),
                _ => parent.translator,
            },
        })
    }

    /// Repeats keys that are held down, and gets keyboards going again after
    /// errors.
    pub fn check_keyboards(&mut self) {
        const MAX_FAILURES: u32 = 10;

        for number in 1..=MAX_DEVICES as u8 {
            let Ok(Device {
                role: Role::Keyboard(keyboard),
                ..
            }) = self.device(number)
            else {
                continue;
            };
            keyboard.keys.repeat();
            if keyboard.has_failed && keyboard.failures < MAX_FAILURES {
                keyboard.has_failed = false;
                keyboard.failures += 1;
                keyboard.keys.release_all();
                let endpoint = keyboard.endpoint;
                // The device also has to forget the error.
                let address = (endpoint / 2) | 0x80;
                let is_working = self.recover(number, endpoint).is_ok()
                    && self
                        .request(number, [0x02, 1, 0, 0, address, 0, 0, 0])
                        .is_ok()
                    && self.listen(number).is_ok();
                if !is_working
                    && let Ok(device) = self.device(number)
                    && let Role::Keyboard(keyboard) = &mut device.role
                {
                    keyboard.failures = MAX_FAILURES;
                }
            }
        }
    }

    pub fn count_keyboards(&self) -> usize {
        let devices = self.devices.iter().flatten();
        devices
            .filter(|device| matches!(device.role, Role::Keyboard(_)))
            .count()
    }
}

// The state of a hub's port. The changes use the same bits.
const CONNECTED: u16 = 1 << 0;
const ENABLED: u16 = 1 << 1;
const RESETTING: u16 = 1 << 4;
const LOW_SPEED: u16 = 1 << 9;
const HIGH_SPEED: u16 = 1 << 10;

// What to set or clear about a hub's port.
const PORT_RESET: u8 = 4;
const PORT_POWER: u8 = 8;
const CHANGED_CONNECTION: u8 = 16;
const CHANGED_RESET: u8 = 20;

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
    let expected = KeyboardInfo {
        interface: 1,
        endpoint: 0x82,
        report_size: 8,
        interval: 4,
    };
    assert_eq!(find_keyboard(&description), Some(expected));
    for length in 0..description.len() {
        assert_eq!(find_keyboard(&description[..length]), None);
    }
    let mut damaged = description;
    for (offset, &byte) in description.iter().enumerate() {
        for value in [0, 1, 0xFF] {
            damaged[offset] = value;
            let _ = find_keyboard(&damaged);
        }
        damaged[offset] = byte;
    }

    // 8 ms in all of them.
    assert_eq!(encode_interval(7, Speed::High), 6);
    assert_eq!(encode_interval(8, Speed::Full), 6);
    assert_eq!(encode_interval(10, Speed::Low), 6);
    assert_eq!(encode_interval(0, Speed::Low), 3);
    assert_eq!(encode_interval(255, Speed::Full), 10);

    let failed = Err(Failure::Refused);
    let state = PortState::Empty.after(failed).after(failed).after(failed);
    assert!(state == PortState::Trying(3) && state.after(failed) == PortState::Done);
}
