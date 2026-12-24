//! USB devices: finding out what they can do, and hubs, which connect more of
//! them.

use super::controller::{
    ADDRESS_DEVICE, CONFIGURE, Controller, EVALUATE, Failure, MAX_DEVICES, Ring,
};
use super::description::{BULK, Endpoint, INTERRUPT, Interface, interfaces};
use super::keys::KeyState;
use super::{network, storage};
use crate::cpu::timer;
use crate::drivers::hid::mouse::Layout;
use crate::drivers::pci::SharedPage;
use crate::process::task;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Speed {
    Full = 1,
    Low = 2,
    High = 3,
    /// USB 3 and newer.
    Super = 4,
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
    /// The controller's own number for the speed. There are several super ones.
    pub speed_number: u32,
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
    pub pipes: [Option<Pipe>; 8],
    pub functions: [Option<Function>; 4],
    hub: Option<Hub>,
}

/// A connection to one of the device's endpoints. It moves up to a page of data
/// in one direction at a time.
pub struct Pipe {
    /// The controller's number for the endpoint.
    pub endpoint: u8,
    pub ring: Ring,
    pub page: SharedPage,
    pub packet_size: usize,
    /// It moves short messages, one at a time.
    pub is_for_reports: bool,
    /// How much was moved, once that is done.
    pub result: Option<Result<usize, ()>>,
    asked: usize,
    /// Transfers that are not done yet.
    waiting: u32,
    failures: u32,
}

/// What a device can do. Some of them have several of these.
pub enum Function {
    Keyboard { input: u8, keys: KeyState },
    Mouse { input: u8, layout: Layout },
    Drive(storage::Drive),
    Network(network::Adapter),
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

impl Pipe {
    /// Lets the controller move this much next.
    pub fn queue(&mut self, length: usize) {
        const NORMAL: u32 = 1 << 10;
        const REPORT_WHEN_SHORT: u32 = 1 << 2;
        const REPORT_WHEN_DONE: u32 = 1 << 5;

        let address = self.page.address();
        self.result = None;
        self.asked = length;
        self.waiting += 1;
        self.ring.push([
            address as u32,
            (address >> 32) as u32,
            length as u32,
            NORMAL | REPORT_WHEN_SHORT | REPORT_WHEN_DONE,
        ]);
    }

    /// Handles the report about it. `rest` is what was not moved.
    pub fn finish(&mut self, is_success: bool, rest: usize) {
        self.waiting = self.waiting.saturating_sub(1);
        self.result = Some(if is_success {
            self.failures = 0;
            Ok(self.asked.saturating_sub(rest))
        } else {
            Err(())
        });
    }

    pub fn is_busy(&self) -> bool {
        self.waiting > 0 && self.result != Some(Err(()))
    }

    /// Everything that was waiting is not going to happen.
    pub fn forget(&mut self) {
        self.waiting = 0;
    }

    /// The endpoint, the way the device numbers it.
    fn address(&self) -> u8 {
        (self.endpoint / 2) | ((self.endpoint & 1) << 7)
    }
}

impl Function {
    /// The endpoint that sends data by itself, if there is one.
    pub fn input(&self) -> Option<u8> {
        match self {
            Self::Keyboard { input, .. } | Self::Mouse { input, .. } => Some(*input),
            Self::Network(adapter) => Some(adapter.input),
            Self::Drive(_) => None,
        }
    }

    /// Handles data from that endpoint.
    pub fn receive(&mut self, page: &SharedPage, length: usize) {
        match self {
            Self::Keyboard { keys, .. } if length >= 8 => keys.update(page.read(0)),
            Self::Mouse { layout, .. } => {
                let mut report = [0; 64];
                let report = &mut report[..length.min(64)];
                page.copy_to(report);
                layout.handle(report);
            }
            Self::Network(adapter) => adapter.receive(page, length),
            _ => {}
        }
    }

    /// The device is gone, or about to start over.
    fn reset(&mut self) {
        if let Self::Keyboard { keys, .. } = self {
            keys.release_all();
        }
    }
}

impl Device {
    /// # Safety
    /// The controller must not use the device any more.
    pub unsafe fn free(self) {
        for mut function in self.functions.into_iter().flatten() {
            function.reset();
            match function {
                Function::Drive(drive) => drive.remove(),
                Function::Network(adapter) => adapter.remove(),
                _ => {}
            }
        }
        // SAFETY: the caller promises that this is over.
        unsafe {
            self.input.free();
            self.output.free();
            self.control.free();
            self.buffer.free();
            for pipe in self.pipes.into_iter().flatten() {
                pipe.ring.free();
                pipe.page.free();
            }
        }
    }

    pub fn pipe(&mut self, endpoint: u8) -> Result<&mut Pipe, Failure> {
        let mut pipes = self.pipes.iter_mut().flatten();
        pipes
            .find(|pipe| pipe.endpoint == endpoint)
            .ok_or(Failure::Refused)
    }

    pub fn add(&mut self, function: Function) -> Result<(), Failure> {
        let place = self.functions.iter_mut().find(|place| place.is_none());
        *place.ok_or(Failure::NoMemory)? = Some(function);
        Ok(())
    }
}

/// The request to read a description of the device.
fn get_descriptor(kind: u8, index: u8, length: u16) -> [u8; 8] {
    let [low, high] = length.to_le_bytes();
    [0x80, 6, index, kind, 0, 0, low, high]
}

const DEVICE: u8 = 1;
const CONFIGURATION: u8 = 2;

const KEYBOARD: [u8; 3] = [3, 1, 1];
const INPUT_DEVICE: u8 = 3;

/// Does the kernel have a driver for this?
fn is_useful(interface: &Interface) -> bool {
    interface.setting == 0
        && (interface.class[0] == INPUT_DEVICE
            || matches!(interface.class, storage::CLASS | network::CLASS))
}

/// Turns the time between reports into the controller's unit: a power of two,
/// times an eighth of a millisecond.
fn encode_interval(interval: u8, speed: Speed) -> u32 {
    let interval = u32::from(interval.max(1));
    match speed {
        Speed::High | Speed::Super => (interval - 1).min(15),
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
            && self.device(number).is_ok_and(|device| {
                device.hub.is_some() || device.functions.iter().any(Option::is_some)
            });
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
            pipes: [const { None }; 8],
            functions: [const { None }; 4],
            hub: None,
        };
        self.contexts
            .write(usize::from(number) * 8, device.output.address());
        self.devices[usize::from(number) - 1] = Some(device);

        // Slow devices can only take little at a time, and some of them do not
        // say how much before the kernel has asked.
        let packet_size = match place.speed {
            Speed::Super => 512,
            Speed::High => 64,
            Speed::Full | Speed::Low => 8,
        };
        self.describe_control(number, packet_size)?;
        self.describe_device(ADDRESS_DEVICE, number)?;
        task::sleep(10); // devices may need this to get used to the address

        self.request(number, get_descriptor(DEVICE, 0, 8))?;
        let real_size: u8 = self.device(number)?.buffer.read(7);
        if place.speed == Speed::Full && u16::from(real_size) != packet_size {
            if !matches!(real_size, 8 | 16 | 32 | 64) {
                return Err(Failure::Nonsense);
            }
            self.describe_control(number, real_size.into())?;
            self.describe_device(EVALUATE, number)?;
        }

        const HUB: u8 = 9;
        self.request(number, get_descriptor(DEVICE, 0, 18))?;
        let class: u8 = self.device(number)?.buffer.read(4);
        let configurations: u8 = self.device(number)?.buffer.read(17);
        let mut description = [0; 1024];
        // Some can work in different ways, of which one can be a standard.
        for index in 0..configurations.clamp(1, 4) {
            let description = self.read_configuration(number, index, &mut description)?;
            if class != HUB && !interfaces(description).any(|i| is_useful(&i)) {
                continue;
            }
            self.request(number, [0, 9, description[5], 0, 0, 0, 0, 0])?;
            if class == HUB {
                // The fast side of a hub works differently.
                return match place.speed {
                    Speed::Super => Ok(()),
                    _ => self.set_up_hub(number),
                };
            }
            return self.set_up_functions(number, description);
        }
        Ok(())
    }

    fn read_configuration<'a>(
        &mut self,
        number: u8,
        index: u8,
        description: &'a mut [u8; 1024],
    ) -> Result<&'a [u8], Failure> {
        self.request(number, get_descriptor(CONFIGURATION, index, 9))?;
        let size: [u8; 2] = self.device(number)?.buffer.read(2);
        let size = u16::from_le_bytes(size).clamp(9, 1024);
        self.request(number, get_descriptor(CONFIGURATION, index, size))?;
        let description = &mut description[..usize::from(size)];
        self.device(number)?.buffer.copy_to(description);
        Ok(description)
    }

    /// Starts everything that the kernel has a driver for. One part that does
    /// not work must not keep the others from it.
    fn set_up_functions(&mut self, number: u8, description: &[u8]) -> Result<(), Failure> {
        let mut result = Ok(());
        for interface in interfaces(description).filter(is_useful) {
            let outcome = match interface.class {
                KEYBOARD => self.set_up_keyboard(number, &interface),
                [INPUT_DEVICE, ..] => self.set_up_mouse(number, &interface),
                storage::CLASS => self.set_up_drive(number, &interface),
                _ => self.set_up_network(number, &interface, description),
            };
            result = result.and(outcome);
        }
        let device = self.device(number)?;
        if device.functions.iter().any(Option::is_some) {
            Ok(())
        } else {
            result
        }
    }

    /// Describes the device itself, and the endpoint for requests.
    fn describe_control(&mut self, number: u8, packet_size: u16) -> Result<(), Failure> {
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
                1 << 27 | place.speed_number << 20 | place.route,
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

    /// Connects to an endpoint, and returns the controller's number for it.
    pub fn open_pipe(&mut self, number: u8, info: Endpoint) -> Result<u8, Failure> {
        const RETRIES: u32 = 3 << 1;

        let ring = Ring::new(self.long_addresses)?;
        let page = SharedPage::new(self.long_addresses)?;
        let position = ring.position();
        // Every number has two endpoints, first the one for output.
        let is_input = info.address & 0x80 != 0;
        let endpoint = (info.address & 0xF) * 2 + u8::from(is_input);
        let device = self.device(number)?;
        let speed = device.place.speed;
        let size = u32::from(info.packet_size);
        let place = device.pipes.iter_mut().find(|place| place.is_none());
        *place.ok_or(Failure::NoMemory)? = Some(Pipe {
            endpoint,
            ring,
            page,
            packet_size: size as usize,
            is_for_reports: info.kind == INTERRUPT,
            result: None,
            asked: 0,
            waiting: 0,
            failures: 0,
        });
        let pipes = device.pipes.iter().flatten();
        let last = pipes.map(|pipe| pipe.endpoint).max().unwrap_or(1);

        self.begin_changes(number, 1 | 1 << endpoint, last)?;
        let kind = u32::from(info.kind) | u32::from(is_input) << 2;
        let (interval, average, reserved) = match info.kind {
            INTERRUPT => (encode_interval(info.interval, speed), 8, size),
            _ => (0, 1024, 0),
        };
        let offset = self.context_size * (usize::from(endpoint) + 1);
        self.device(number)?.input.write(
            offset,
            [
                interval << 16,
                size << 16 | u32::from(info.burst) << 8 | kind << 3 | RETRIES,
                position as u32,
                (position >> 32) as u32,
                reserved << 16 | average,
            ],
        );
        self.describe_device(CONFIGURE, number)?;
        Ok(endpoint)
    }

    fn set_up_keyboard(&mut self, number: u8, interface: &Interface) -> Result<(), Failure> {
        let endpoint = interface
            .endpoint(INTERRUPT, true)
            .filter(|endpoint| (8..=1024).contains(&endpoint.packet_size))
            .ok_or(Failure::Nonsense)?;
        // Always the same simple reports, and only when something changes. Some
        // refuse the second one, which does no harm.
        self.request(number, [0x21, 0x0B, 0, 0, interface.number, 0, 0, 0])?;
        let _ = self.request(number, [0x21, 0x0A, 0, 0, interface.number, 0, 0, 0]);
        let input = self.open_pipe(number, endpoint)?;
        self.device(number)?.add(Function::Keyboard {
            input,
            keys: KeyState::new(),
        })?;
        self.listen(number, input)
    }

    /// Starts any device that points at things, like a mouse or a tablet. It
    /// describes what its reports look like.
    fn set_up_mouse(&mut self, number: u8, interface: &Interface) -> Result<(), Failure> {
        const REPORT_DESCRIPTION: u8 = 0x22;
        const SIMPLE_MOUSE: [u8; 3] = [3, 1, 2];

        let (Some(endpoint), Some(size)) = (
            interface.endpoint(INTERRUPT, true),
            interface.report_description_size(),
        ) else {
            return Err(Failure::Nonsense);
        };
        let size = size.min(1024);
        let [low, high] = (size as u16).to_le_bytes();
        let request = [
            0x81,
            6,
            0,
            REPORT_DESCRIPTION,
            interface.number,
            0,
            low,
            high,
        ];
        let mut layout = None;
        if self.request(number, request).is_ok() {
            let mut description = [0; 1024];
            let description = &mut description[..size];
            self.device(number)?.buffer.copy_to(description);
            layout = Layout::new(description);
        }
        let is_simple = interface.class == SIMPLE_MOUSE;
        if is_simple {
            // Simple reports are only for when nothing else works.
            let detailed = u8::from(layout.is_some());
            let request = [0x21, 0x0B, detailed, 0, interface.number, 0, 0, 0];
            let _ = self.request(number, request);
        }
        let Some(layout) = layout.or(is_simple.then_some(Layout::SIMPLE_MOUSE)) else {
            return Ok(()); // it is something else
        };
        let _ = self.request(number, [0x21, 0x0A, 0, 0, interface.number, 0, 0, 0]);
        let input = self.open_pipe(number, endpoint)?;
        self.device(number)?
            .add(Function::Mouse { input, layout })?;
        self.listen(number, input)
    }

    /// Opens the two endpoints for larger amounts of data, first the one for
    /// input.
    pub fn open_bulk_pipes(
        &mut self,
        number: u8,
        interface: &Interface,
    ) -> Result<(u8, u8), Failure> {
        let (Some(input), Some(output)) = (
            interface.endpoint(BULK, true),
            interface.endpoint(BULK, false),
        ) else {
            return Err(Failure::Nonsense);
        };
        Ok((
            self.open_pipe(number, input)?,
            self.open_pipe(number, output)?,
        ))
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
        self.device(number)?.hub = Some(Hub {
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
            let Ok(Device { hub: Some(hub), .. }) = self.device(number) else {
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
        let hub = self.device(hub)?.hub.as_mut().ok_or(Failure::Refused)?;
        Ok(&mut hub.ports[usize::from(port)])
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
            speed_number: speed as u32,
            translator: match (speed, parent.speed) {
                (Speed::High, _) => None,
                (_, Speed::High) => Some((hub, port)),
                _ => parent.translator,
            },
        })
    }

    /// Repeats keys that are held down, and gets devices going again after
    /// errors.
    pub fn check_inputs(&mut self) {
        const MAX_FAILURES: u32 = 10;

        for number in 1..=MAX_DEVICES as u8 {
            for index in 0..4 {
                let Ok(device) = self.device(number) else {
                    break;
                };
                let Some(function) = &mut device.functions[index] else {
                    continue;
                };
                if let Function::Keyboard { keys, .. } = function {
                    keys.repeat();
                }
                let Some(endpoint) = function.input() else {
                    continue;
                };
                let mut pipes = device.pipes.iter_mut().flatten();
                let Some(pipe) = pipes.find(|pipe| pipe.endpoint == endpoint) else {
                    continue;
                };
                if pipe.result == Some(Err(())) && pipe.failures < MAX_FAILURES {
                    pipe.failures += 1;
                    function.reset();
                    if self.clear_error(number, endpoint).is_ok() {
                        let _ = self.listen(number, endpoint);
                    }
                }
            }
        }
    }

    /// Makes both the controller and the device forget an error.
    pub fn clear_error(&mut self, number: u8, endpoint: u8) -> Result<(), Failure> {
        let address = self.device(number)?.pipe(endpoint)?.address();
        self.recover(number, endpoint)?;
        self.request(number, [0x02, 1, 0, 0, address, 0, 0, 0])
    }

    pub fn count(&self, is_wanted: impl Fn(&Function) -> bool) -> usize {
        let devices = self.devices.iter().flatten();
        let functions = devices.flat_map(|device| device.functions.iter().flatten());
        functions.filter(|function| is_wanted(function)).count()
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
