//! The embedded controller: a small processor that runs the battery, the fans and
//! some keys of a laptop. The methods in the ACPI tables talk to it, and it tells
//! the kernel when something happens.

use super::aml::Problem;

/// How to reach it. Tests have another one.
pub trait Ports {
    fn read(&mut self, port: u16) -> u8;
    fn write(&mut self, port: u16, value: u8);
    /// Waits until `done` comes true, but not forever.
    fn wait_for(&mut self, done: impl FnMut(&mut Self) -> bool) -> bool;
}

const HAS_ANSWER: u8 = 1 << 0;
const IS_BUSY: u8 = 1 << 1;
const HAS_EVENT: u8 = 1 << 5;

const READ: u8 = 0x80;
const WRITE: u8 = 0x81;
const GET_EVENT: u8 = 0x84;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Controller {
    pub data: u16,
    /// Takes commands, and shows the state when read.
    pub command: u16,
}

impl Controller {
    /// Finds the two ports in the list of what the device uses.
    pub fn new(resources: &[u8]) -> Option<Self> {
        let mut ports = super::resources::list(resources).filter_map(|resource| match resource {
            super::resources::Resource::Ports(first) => Some(first),
            _ => None,
        });
        Some(Self {
            data: ports.next()?,
            command: ports.next()?,
        })
    }

    fn send(&self, ports: &mut impl Ports, port: u16, value: u8) -> Result<(), Problem> {
        let is_ready = ports.wait_for(|ports| ports.read(self.command) & IS_BUSY == 0);
        if !is_ready {
            return Err(Problem::NoHardware);
        }
        ports.write(port, value);
        Ok(())
    }

    fn receive(&self, ports: &mut impl Ports) -> Result<u8, Problem> {
        let is_ready = ports.wait_for(|ports| ports.read(self.command) & HAS_ANSWER != 0);
        is_ready
            .then(|| ports.read(self.data))
            .ok_or(Problem::NoHardware)
    }

    pub fn read(&self, ports: &mut impl Ports, address: u8) -> Result<u8, Problem> {
        self.send(ports, self.command, READ)?;
        self.send(ports, self.data, address)?;
        self.receive(ports)
    }

    pub fn write(&self, ports: &mut impl Ports, address: u8, value: u8) -> Result<(), Problem> {
        self.send(ports, self.command, WRITE)?;
        self.send(ports, self.data, address)?;
        self.send(ports, self.data, value)
    }

    /// The number of something that has happened.
    pub fn next_event(&self, ports: &mut impl Ports) -> Option<u8> {
        if ports.read(self.command) & HAS_EVENT == 0 {
            return None;
        }
        self.send(ports, self.command, GET_EVENT).ok()?;
        // Zero means that there is nothing after all.
        self.receive(ports).ok().filter(|&number| number != 0)
    }
}

pub fn self_test() {
    /// Does what the specification says a controller does.
    struct Fake {
        memory: [u8; 256],
        command: Option<(u8, Option<u8>)>,
        answer: Option<u8>,
        event: Option<u8>,
        /// It stays busy for this many looks after each write.
        busy: u8,
        is_dead: bool,
    }
    impl Ports for Fake {
        fn read(&mut self, port: u16) -> u8 {
            if port == 0x62 {
                return self.answer.take().expect("there is no answer");
            }
            assert_eq!(port, 0x66);
            if self.busy > 0 || self.is_dead {
                self.busy = self.busy.saturating_sub(1);
                return IS_BUSY;
            }
            let answer = if self.answer.is_some() { HAS_ANSWER } else { 0 };
            answer | if self.event.is_some() { HAS_EVENT } else { 0 }
        }

        fn write(&mut self, port: u16, value: u8) {
            assert_eq!(self.busy, 0, "it was not ready");
            self.busy = 3;
            self.command = match (port, self.command) {
                (0x66, None) if value == GET_EVENT => {
                    self.answer = Some(self.event.take().unwrap_or(0));
                    None
                }
                (0x66, None) => Some((value, None)),
                (0x62, Some((READ, None))) => {
                    self.answer = Some(self.memory[usize::from(value)]);
                    None
                }
                (0x62, Some((WRITE, None))) => Some((WRITE, Some(value))),
                (0x62, Some((WRITE, Some(address)))) => {
                    self.memory[usize::from(address)] = value;
                    None
                }
                other => panic!("this makes no sense: {other:?}"),
            };
        }

        fn wait_for(&mut self, mut done: impl FnMut(&mut Self) -> bool) -> bool {
            (0..10).any(|_| done(self))
        }
    }

    // As it is in the tables: two lists of ports with a length of one.
    let resources = [
        0x47, 1, 0x62, 0, 0x62, 0, 1, 1, 0x47, 1, 0x66, 0, 0x66, 0, 1, 1, 0x79, 0,
    ];
    let controller = Controller::new(&resources).expect("both ports are there");
    let expected = Controller {
        data: 0x62,
        command: 0x66,
    };
    assert_eq!(controller, expected);
    let mut fake = Fake {
        memory: [0; 256],
        command: None,
        answer: None,
        event: None,
        busy: 0,
        is_dead: false,
    };
    assert_eq!(controller.write(&mut fake, 0x42, 7), Ok(()));
    assert_eq!(controller.read(&mut fake, 0x42), Ok(7));
    assert_eq!(controller.read(&mut fake, 0x43), Ok(0));
    fake.busy = 0;
    assert_eq!(controller.next_event(&mut fake), None);
    fake.event = Some(0x25);
    assert_eq!(controller.next_event(&mut fake), Some(0x25));
    fake.is_dead = true;
    assert_eq!(controller.read(&mut fake, 0), Err(Problem::NoHardware));
}
