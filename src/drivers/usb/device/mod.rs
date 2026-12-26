//! USB devices: finding out what they can do, and hubs, which connect more of
//! them.

mod hub;
mod kinds;
mod set_up;
pub use kinds::{Device, Function, Hub, Pipe, Place, PortState, Speed};
use set_up::encode_interval;

use super::controller::{Controller, Failure, MAX_DEVICES};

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
