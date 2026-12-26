//! Finds out what a new device is, and gets it ready.

use super::{Device, Function, Pipe, Place, Speed};
use crate::drivers::hid::mouse::Layout;
use crate::drivers::pci::SharedPage;
use crate::drivers::usb::controller::{
    ADDRESS_DEVICE, CONFIGURE, Controller, EVALUATE, Failure, Ring,
};
use crate::drivers::usb::description::{BULK, Endpoint, INTERRUPT, Interface, interfaces};
use crate::drivers::usb::keys::KeyState;
use crate::drivers::usb::{network, storage};
use crate::process::task;

/// The request to read a description of the device.
pub(super) fn get_descriptor(kind: u8, index: u8, length: u16) -> [u8; 8] {
    let [low, high] = length.to_le_bytes();
    [0x80, 6, index, kind, 0, 0, low, high]
}

pub(super) const DEVICE: u8 = 1;

pub(super) const CONFIGURATION: u8 = 2;

pub(super) const KEYBOARD: [u8; 3] = [3, 1, 1];

pub(super) const INPUT_DEVICE: u8 = 3;

/// Does the kernel have a driver for this?
pub(super) fn is_useful(interface: &Interface) -> bool {
    interface.setting == 0
        && (interface.class[0] == INPUT_DEVICE
            || matches!(interface.class, storage::CLASS | network::CLASS))
}

/// Turns the time between reports into the controller's unit: a power of two,
/// times an eighth of a millisecond.
pub(super) fn encode_interval(interval: u8, speed: Speed) -> u32 {
    let interval = u32::from(interval.max(1));
    match speed {
        Speed::High | Speed::Super => (interval - 1).min(15),
        Speed::Full | Speed::Low => (interval * 8).ilog2().clamp(3, 10),
    }
}

impl Controller {
    pub(super) fn set_up(&mut self, number: u8, place: Place) -> Result<(), Failure> {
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

    pub(super) fn read_configuration<'a>(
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
    pub(super) fn set_up_functions(
        &mut self,
        number: u8,
        description: &[u8],
    ) -> Result<(), Failure> {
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
    pub(super) fn describe_control(&mut self, number: u8, packet_size: u16) -> Result<(), Failure> {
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
    pub(super) fn begin_changes(
        &mut self,
        number: u8,
        changes: u32,
        last: u8,
    ) -> Result<(), Failure> {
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

    pub(super) fn set_up_keyboard(
        &mut self,
        number: u8,
        interface: &Interface,
    ) -> Result<(), Failure> {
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
    pub(super) fn set_up_mouse(
        &mut self,
        number: u8,
        interface: &Interface,
    ) -> Result<(), Failure> {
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
}
