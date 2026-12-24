//! What the methods of the firmware can reach.

use super::aml::{Hardware, NodeId, Problem, Space};
use super::controller::{Controller, Ports};
use crate::FRAMES;
use crate::cpu::{paging, port, timer};
use crate::drivers::pci;
use crate::process::task;

pub struct KernelHardware {
    pub controller: Option<Controller>,
    /// The power button, if it is a device of its own.
    pub button: Option<NodeId>,
    pub was_pressed: bool,
    /// Some device wants to be looked at again.
    pub has_changed: bool,
}

/// The real ports.
struct Real;

impl Ports for Real {
    fn read(&mut self, port: u16) -> u8 {
        // SAFETY: the tables say that these ports belong to the controller.
        unsafe { port::read_u8(port) }
    }

    fn write(&mut self, port: u16, value: u8) {
        // SAFETY: as above.
        unsafe { port::write_u8(port, value) };
    }

    fn wait_for(&mut self, mut done: impl FnMut(&mut Self) -> bool) -> bool {
        const LONGEST: u64 = 500;
        task::poll_for(LONGEST, || done(self))
    }
}

impl KernelHardware {
    pub fn new() -> Self {
        Self {
            controller: None,
            button: None,
            was_pressed: false,
            has_changed: false,
        }
    }

    pub fn next_event(&mut self) -> Option<u8> {
        self.controller?.next_event(&mut Real)
    }

    fn controller(&self, address: u64, size: u8) -> Result<(Controller, u8), Problem> {
        let last = address + u64::from(size) - 1;
        let address = u8::try_from(last).map(|last| last - (size - 1));
        let address = address.map_err(|_| Problem::NoHardware)?;
        let controller = self.controller.ok_or(Problem::NoHardware)?;
        Ok((controller, address))
    }
}

/// Finds a port, and checks that all of it exists.
fn port_at(address: u64, size: u8) -> Result<u16, Problem> {
    let port = u16::try_from(address).map_err(|_| Problem::NoHardware)?;
    let last = port.checked_add(u16::from(size) - 1);
    last.map(|_| port).ok_or(Problem::NoHardware)
}

fn map(address: u64, size: u8) -> Result<(), Problem> {
    // SAFETY: the firmware says what is there, and this refuses the memory of the
    // kernel and of programs.
    unsafe { paging::map_for_firmware(address, size.into(), &mut FRAMES.lock()) }
        .map_err(|_| Problem::NoHardware)
}

fn settings_at(space: Space, address: u64) -> Result<(pci::Device, u8), Problem> {
    let Space::Pci {
        bus,
        slot,
        function,
    } = space
    else {
        return Err(Problem::NoHardware);
    };
    let offset = u8::try_from(address).map_err(|_| Problem::NoHardware)?;
    Ok((pci::Device::at(bus, slot, function), offset))
}

/// Devices react to how many bytes are read at once, but only to numbers that
/// start at a multiple of their size.
fn is_aligned(address: u64, size: u8) -> bool {
    matches!(size, 1 | 2 | 4 | 8) && address.is_multiple_of(size.into())
}

impl Hardware for KernelHardware {
    fn read(&mut self, space: Space, address: u64, size: u8) -> Result<u64, Problem> {
        let bytes = |read: &mut dyn FnMut(u64) -> Result<u8, Problem>| {
            (0..u64::from(size)).try_fold(0, |value, place| {
                Ok(value | u64::from(read(address + place)?) << (place * 8))
            })
        };
        match space {
            Space::Memory => {
                map(address, size)?;
                // SAFETY: it is mapped, and any bytes are a number.
                unsafe {
                    Ok(match size {
                        _ if !is_aligned(address, size) => {
                            return bytes(&mut |at| Ok((at as *const u8).read_volatile()));
                        }
                        1 => (address as *const u8).read_volatile().into(),
                        2 => (address as *const u16).read_volatile().into(),
                        4 => (address as *const u32).read_volatile().into(),
                        _ => (address as *const u64).read_volatile(),
                    })
                }
            }
            Space::Ports => {
                let port = port_at(address, size)?;
                // SAFETY: the firmware knows what its ports are for.
                unsafe {
                    Ok(match size {
                        1 => port::read_u8(port).into(),
                        2 => port::read_u16(port).into(),
                        4 => port::read_u32(port).into(),
                        _ => return Err(Problem::NoHardware),
                    })
                }
            }
            Space::Pci { .. } => {
                let (device, offset) = settings_at(space, address)?;
                if !is_aligned(address, size) || size == 8 {
                    return bytes(&mut |at| {
                        let (device, offset) = settings_at(space, at)?;
                        Ok(device.read_bytes(offset, 1) as u8)
                    });
                }
                Ok(device.read_bytes(offset, size).into())
            }
            Space::Controller => {
                let (controller, _) = self.controller(address, size)?;
                bytes(&mut |at| controller.read(&mut Real, at as u8))
            }
        }
    }

    fn write(&mut self, space: Space, address: u64, size: u8, value: u64) -> Result<(), Problem> {
        let mut bytes = (address..).zip(value.to_le_bytes()).take(size.into());
        match space {
            Space::Memory => {
                map(address, size)?;
                // SAFETY: it is mapped, and does not belong to the kernel.
                unsafe {
                    match size {
                        _ if !is_aligned(address, size) => {
                            bytes.for_each(|(at, byte)| (at as *mut u8).write_volatile(byte));
                        }
                        1 => (address as *mut u8).write_volatile(value as u8),
                        2 => (address as *mut u16).write_volatile(value as u16),
                        4 => (address as *mut u32).write_volatile(value as u32),
                        _ => (address as *mut u64).write_volatile(value),
                    }
                }
                Ok(())
            }
            Space::Ports => {
                let port = port_at(address, size)?;
                // SAFETY: the firmware knows what its ports are for.
                unsafe {
                    match size {
                        1 => port::write_u8(port, value as u8),
                        2 => port::write_u16(port, value as u16),
                        4 => port::write_u32(port, value as u32),
                        _ => return Err(Problem::NoHardware),
                    }
                }
                Ok(())
            }
            Space::Pci { .. } => {
                let is_whole = is_aligned(address, size) && size <= 4;
                let (device, offset) = settings_at(space, address)?;
                // SAFETY: as above.
                unsafe {
                    if is_whole {
                        device.write_bytes(offset, size, value as u32);
                        return Ok(());
                    }
                    bytes.try_for_each(|(at, byte)| {
                        let (device, offset) = settings_at(space, at)?;
                        device.write_bytes(offset, 1, byte.into());
                        Ok(())
                    })
                }
            }
            Space::Controller => {
                let (controller, _) = self.controller(address, size)?;
                bytes.try_for_each(|(at, byte)| controller.write(&mut Real, at as u8, byte))
            }
        }
    }

    fn wait(&mut self, microseconds: u64) {
        if microseconds < 1000 {
            timer::wait_exactly(microseconds);
        } else {
            task::sleep(microseconds.div_ceil(1000));
        }
    }

    fn time(&mut self) -> u64 {
        timer::microseconds()
    }

    fn notify(&mut self, id: NodeId, value: u64) {
        const PRESSED: u64 = 0x80;
        if Some(id) == self.button {
            self.was_pressed |= value == PRESSED;
        }
        self.has_changed = true;
    }
}
