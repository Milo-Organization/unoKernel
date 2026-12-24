//! A simulated touchpad behind a simulated controller, because no virtual machine
//! has them. It checks that the driver follows the specifications. What it
//! cannot show is whether real ones do.

use super::controller::{self, Controller, Registers};
use super::hid::Touchpad;
use super::{Connection, Problem};
use crate::drivers::hid::touchpad::EXAMPLE;

const ADDRESS: u16 = 0x2C;
const DESCRIPTION: u16 = 0x20;
const REPORT_DESCRIPTION: u16 = 0x21;
const INPUT: u16 = 0x24;
const COMMAND: u16 = 0x22;
const DATA: u16 = 0x23;
const INPUT_SIZE: usize = 12;
/// How many bytes the controller keeps.
const CAPACITY: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    None,
    /// The registers belong to something else.
    OtherController,
    Gone,
    /// It misses the first few transfers.
    Sleepy(u32),
    /// It holds the wire down forever.
    Stuck,
    /// It says that a report is longer than it can be.
    LongReport,
    WrongVersion,
    /// It never says that the reset is done.
    NoReset,
    /// It describes itself as a mouse.
    Mouse,
}

/// What the touchpad knows.
struct Simulated {
    fault: Fault,
    is_on: bool,
    /// It has to tell this first.
    was_reset: bool,
    mode: u8,
    switches: u8,
    reports: [Option<[u8; 10]>; 3],

    // The controller.
    time: u64,
    is_enabled: bool,
    target: u16,
    events: u32,
    output: [u8; 128],
    output_length: usize,
    /// All that the touchpad answers, how much of that was asked for, and how much
    /// the driver has read.
    input: [u8; 512],
    asked: usize,
    read: usize,
    is_answering: bool,
}

impl Simulated {
    fn new(fault: Fault) -> Self {
        Self {
            fault,
            is_on: false,
            was_reset: false,
            mode: 0,
            switches: 0,
            reports: [None; 3],
            time: 0,
            is_enabled: false,
            target: 0,
            events: 0,
            output: [0; 128],
            output_length: 0,
            input: [0; 512],
            asked: 0,
            read: 0,
            is_answering: false,
        }
    }

    fn has_something(&self) -> bool {
        self.was_reset || self.reports[0].is_some()
    }

    /// The touchpad gets the bytes before a restart or the end.
    fn receive(&mut self) {
        let output = self.output;
        let output = &output[..self.output_length];
        let register = u16::from_le_bytes([output[0], output[1]]);
        self.input = [0xEE; 512];
        match (register, &output[2..]) {
            (DESCRIPTION, []) => self.answer(&self.description()),
            (REPORT_DESCRIPTION, []) => {
                assert!(self.is_on && !self.was_reset, "it has to be reset first");
                self.answer(EXAMPLE);
            }
            (INPUT, []) => {
                if self.was_reset {
                    self.was_reset = false;
                    self.answer(&[0, 0]);
                } else if let Some(report) = self.reports[0] {
                    self.reports.rotate_left(1);
                    self.reports[2] = None;
                    let mut data = [0; INPUT_SIZE];
                    data[0] = if self.fault == Fault::LongReport {
                        0xFF
                    } else {
                        INPUT_SIZE as u8
                    };
                    data[2..].copy_from_slice(&report);
                    self.answer(&data);
                } else {
                    self.answer(&[0, 0]);
                }
            }
            (COMMAND, [0, 8]) => self.is_on = true,
            (COMMAND, [0, 1]) => {
                assert!(self.is_on);
                (self.mode, self.switches) = (0, 0);
                self.was_reset = self.fault != Fault::NoReset;
            }
            (COMMAND, [0x34, 3, low, high, 4, 0, 4, mode]) => {
                assert_eq!([*low, *high], DATA.to_le_bytes());
                self.mode = *mode;
            }
            (COMMAND, [0x35, 3, low, high, 4, 0, 5, switches]) => {
                assert_eq!([*low, *high], DATA.to_le_bytes());
                self.switches = *switches;
            }
            _ => panic!("nobody says this to a touchpad: {output:x?}"),
        }
    }

    fn answer(&mut self, data: &[u8]) {
        self.input[..data.len()].copy_from_slice(data);
    }

    fn description(&self) -> [u8; 30] {
        let version = if self.fault == Fault::WrongVersion {
            2
        } else {
            1
        };
        let length = if self.fault == Fault::Mouse {
            50
        } else {
            EXAMPLE.len() as u16
        };
        let words = [
            30,
            version << 8,
            length,
            REPORT_DESCRIPTION,
            INPUT,
            INPUT_SIZE as u16,
            0,
            0,
            COMMAND,
            DATA,
            0x06CB,
        ];
        let mut data = [0; 30];
        for (to, word) in data.as_chunks_mut().0.iter_mut().zip(words) {
            *to = word.to_le_bytes();
        }
        data
    }

    fn handle(&mut self, command: u32) {
        assert!(self.is_enabled, "nothing can be sent while it is off");
        if self.events & controller::FAILED != 0 {
            return;
        }
        let is_awake = match &mut self.fault {
            Fault::Gone => false,
            Fault::Sleepy(left) if *left > 0 => {
                *left -= 1;
                false
            }
            _ => true,
        };
        if self.target != ADDRESS || !is_awake {
            self.events |= controller::FAILED;
            return;
        }
        if self.fault == Fault::Stuck {
            return;
        }
        if command & controller::READ == 0 {
            assert!(!self.is_answering, "writing comes first");
            self.output[self.output_length] = command as u8;
            self.output_length += 1;
        } else {
            if !self.is_answering {
                assert!(command & controller::RESTART != 0);
                self.is_answering = true;
                self.receive();
            }
            self.asked += 1;
            assert!(self.asked - self.read <= CAPACITY, "that would lose a byte");
        }
        if command & controller::STOP != 0 {
            if !self.is_answering {
                self.receive();
            }
            self.events |= controller::STOPPED;
        }
    }
}

impl Registers for Simulated {
    fn read(&mut self, register: u32) -> u32 {
        match register {
            controller::KIND if self.fault == Fault::OtherController => u32::MAX,
            controller::KIND => controller::SYNOPSYS,
            controller::FEATURES => (CAPACITY as u32 - 1) << 8,
            controller::IS_ENABLED | controller::ENABLE => self.is_enabled.into(),
            controller::EVENTS => self.events,
            controller::CLEAR_EVENTS => core::mem::take(&mut self.events),
            controller::CLEAR_FAILURE => {
                self.events &= !controller::FAILED;
                0
            }
            controller::FAILURE => 1,
            controller::STATUS => {
                let has_input = self.asked > self.read;
                controller::HAS_ROOM | if has_input { controller::HAS_INPUT } else { 0 }
            }
            controller::DATA => {
                assert!(self.asked > self.read);
                self.read += 1;
                self.input[self.read - 1].into()
            }
            _ => 0,
        }
    }

    fn write(&mut self, register: u32, value: u32) {
        match register {
            controller::ENABLE => {
                self.is_enabled = value & 1 != 0;
                (self.output_length, self.asked, self.read) = (0, 0, 0);
                self.is_answering = false;
            }
            controller::TARGET | controller::CONTROL => {
                assert!(!self.is_enabled, "these only change while it is off");
                if register == controller::TARGET {
                    self.target = value as u16;
                }
            }
            controller::DATA => self.handle(value),
            _ => {}
        }
    }

    fn now(&mut self) -> u64 {
        self.time
    }

    fn pause(&mut self) {
        self.time += 1;
    }
}

impl Connection for Controller<Simulated> {
    fn transfer(&mut self, output: &[u8], input: &mut [u8]) -> Result<(), Problem> {
        self.transfer(ADDRESS, output, input)
    }

    fn wants_attention(&mut self) -> Option<bool> {
        Some(self.registers.has_something())
    }

    fn sleep(&mut self, milliseconds: u64) {
        self.registers.time += milliseconds;
    }
}

pub fn self_test() {
    let open = |fault| {
        let mut simulated = Simulated::new(fault);
        // A finger, the same report for old systems, and the finger is gone.
        simulated.reports = [
            Some([3, 0b111, 0, 8, 0x80, 0, 0, 0, 0, 1]),
            Some([2, 0, 1, 1, 0, 0, 0, 0, 0, 0]),
            Some([3, 0b101, 0, 8, 0x80, 0, 0, 0, 0, 1]),
        ];
        Touchpad::open(Controller::new(simulated)?, DESCRIPTION)
    };
    for fault in [Fault::None, Fault::Sleepy(3), Fault::NoReset] {
        let mut touchpad = open(fault).unwrap_or_else(|problem| panic!("{fault:?}: {problem}"));
        let simulated = &touchpad.connection().registers;
        assert_eq!((simulated.mode, simulated.switches), (3, 0b11));
        // Without a reset, waiting for it has used up the first report.
        for is_down in [true, false]
            .into_iter()
            .skip(usize::from(fault == Fault::NoReset))
        {
            let report = touchpad.next_report().expect("it works");
            let contact = report.expect("there is one more").contacts[0];
            assert!(contact.is_some_and(|contact| contact.id == 1 && contact.is_down == is_down));
        }
        assert_eq!(touchpad.next_report(), Ok(None));
    }
    for (fault, expected) in [
        (Fault::OtherController, Problem::NoController),
        (Fault::Gone, Problem::NoAnswer),
        (Fault::Sleepy(100), Problem::NoAnswer),
        (Fault::Stuck, Problem::TooSlow),
        (Fault::WrongVersion, Problem::Nonsense),
        (Fault::Mouse, Problem::NoTouchpad),
    ] {
        assert_eq!(open(fault).err(), Some(expected), "{fault:?}");
    }
    let mut touchpad = open(Fault::LongReport).unwrap_or_else(|problem| panic!("{problem}"));
    assert_eq!(touchpad.next_report(), Err(Problem::Nonsense));
}
