//! What devices are, and the parts that they have.

use crate::drivers::hid::mouse::Layout;
use crate::drivers::pci::SharedPage;
use crate::drivers::usb::controller::{Failure, Ring};
use crate::drivers::usb::keys::KeyState;
use crate::drivers::usb::{network, storage};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Speed {
    Full = 1,
    Low = 2,
    High = 3,
    /// USB 3 and newer.
    Super = 4,
}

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
    pub(super) output: SharedPage,
    /// For requests, which every device understands.
    pub control: Ring,
    pub control_result: Option<bool>,
    pub buffer: SharedPage,
    pub pipes: [Option<Pipe>; 8],
    pub functions: [Option<Function>; 4],
    pub(super) hub: Option<Hub>,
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
    pub(super) asked: usize,
    /// Transfers that are not done yet.
    pub(super) waiting: u32,
    pub(super) failures: u32,
}

/// What a device can do. Some of them have several of these.
pub enum Function {
    Keyboard { input: u8, keys: KeyState },
    Mouse { input: u8, layout: Layout },
    Drive(storage::Drive),
    Network(network::Adapter),
}

pub struct Hub {
    pub(super) port_count: u8,
    pub(super) ports: [PortState; 16],
    pub(super) next_check: u64,
    pub(super) was_checked: bool,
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
    pub(super) fn address(&self) -> u8 {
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
    pub(super) fn reset(&mut self) {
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
