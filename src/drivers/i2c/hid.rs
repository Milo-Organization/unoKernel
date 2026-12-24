//! Input devices on an I2C bus. Microsoft has written down how they work, and
//! all of them do it the same way.

use super::{Connection, Problem};
use crate::drivers::hid::touchpad::{Layout, Report};

const DESCRIPTION_SIZE: usize = 30;
const REPORT_DESCRIPTION_CAPACITY: usize = 2048;
const INPUT_CAPACITY: usize = 256;

// Commands.
const RESET: u8 = 1;
const CHANGE_SETTING: u8 = 3;
const CHANGE_POWER: u8 = 8;

pub struct Touchpad<C> {
    connection: C,
    pub layout: Layout,
    registers: DeviceRegisters,
}

/// Where the parts of a device are.
#[derive(Clone, Copy)]
struct DeviceRegisters {
    input: u16,
    /// How many bytes to read there.
    input_size: usize,
    command: u16,
    data: u16,
}

impl<C: Connection> Touchpad<C> {
    /// Starts the device, and asks it to tell about fingers.
    pub fn open(mut connection: C, description: u16) -> Result<Self, Problem> {
        let mut data = [0; DESCRIPTION_SIZE];
        // Devices that sleep often miss what wakes them up.
        let mut tries = 0;
        while let Err(problem) = connection.transfer(&description.to_le_bytes(), &mut data) {
            tries += 1;
            if tries == 5 {
                return Err(problem);
            }
            connection.sleep(20);
        }
        let word = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
        const VERSION: u16 = 0x0100;
        let report_size = usize::from(word(4));
        if usize::from(word(0)) != DESCRIPTION_SIZE
            || word(2) != VERSION
            || !(1..=REPORT_DESCRIPTION_CAPACITY).contains(&report_size)
            || word(10) < 2
        {
            return Err(Problem::Nonsense);
        }
        let registers = DeviceRegisters {
            input: word(8),
            input_size: usize::from(word(10)).min(INPUT_CAPACITY),
            command: word(16),
            data: word(18),
        };
        reset(&mut connection, &registers)?;

        let mut report = [0; REPORT_DESCRIPTION_CAPACITY];
        let report = &mut report[..report_size];
        connection.transfer(&word(6).to_le_bytes(), report)?;
        let layout = Layout::new(report).ok_or(Problem::NoTouchpad)?;
        for (kind, report, length) in layout.first_settings() {
            change_setting(&mut connection, &registers, kind, &report[..length])?;
        }
        Ok(Self {
            connection,
            layout,
            registers,
        })
    }

    /// How it is connected, for tests.
    pub fn connection(&self) -> &C {
        &self.connection
    }

    /// Returns nothing if the device has nothing to say.
    pub fn next_report(&mut self) -> Result<Option<Report>, Problem> {
        // Some of them could be for other parts, such as an extra button.
        for _ in 0..4 {
            if self.connection.wants_attention() == Some(false) {
                break;
            }
            let mut data = [0; INPUT_CAPACITY];
            let data = &mut data[..self.registers.input_size];
            let register = self.registers.input.to_le_bytes();
            self.connection.transfer(&register, data)?;
            // The length counts itself. It is zero if there is nothing.
            let length = usize::from(u16::from_le_bytes([data[0], data[1]]));
            if length <= 2 {
                break;
            }
            let report = data.get(2..length).ok_or(Problem::Nonsense)?;
            if let Some(report) = self.layout.read(report) {
                return Ok(Some(report));
            }
        }
        Ok(None)
    }
}

fn command(
    connection: &mut impl Connection,
    registers: &DeviceRegisters,
    command: u8,
    argument: u8,
) -> Result<(), Problem> {
    let [low, high] = registers.command.to_le_bytes();
    connection.transfer(&[low, high, argument, command], &mut [])
}

/// Turns it on, and brings it into the state that it starts in.
fn reset(connection: &mut impl Connection, registers: &DeviceRegisters) -> Result<(), Problem> {
    const ON: u8 = 0;
    const STEP: u64 = 10;
    /// The specification allows five seconds, but nothing real needs that.
    const STEPS: usize = 200;

    command(connection, registers, CHANGE_POWER, ON)?;
    connection.sleep(60);
    command(connection, registers, RESET, 0)?;
    if connection.wants_attention().is_none() {
        connection.sleep(200);
    }
    for _ in 0..STEPS {
        if connection.wants_attention() != Some(false) {
            break;
        }
        connection.sleep(STEP);
    }
    // It is done when it sends a report without anything in it. If that is
    // missing, it may work anyway.
    let mut length = [0; 2];
    connection.transfer(&registers.input.to_le_bytes(), &mut length)?;
    command(connection, registers, CHANGE_POWER, ON)
}

/// Sends a report with a setting. It starts with its kind.
fn change_setting(
    connection: &mut impl Connection,
    registers: &DeviceRegisters,
    kind: u8,
    report: &[u8],
) -> Result<(), Problem> {
    const SETTING: u8 = 3 << 4;
    /// Larger kinds do not fit, and get a byte of their own.
    const LARGE: u8 = 0xF;

    let mut output = [0; 80];
    let mut end = 0;
    let mut add = |bytes: &[u8]| {
        output[end..][..bytes.len()].copy_from_slice(bytes);
        end += bytes.len();
    };
    add(&registers.command.to_le_bytes());
    add(&[SETTING | kind.min(LARGE), CHANGE_SETTING]);
    if kind >= LARGE {
        add(&[kind]);
    }
    add(&registers.data.to_le_bytes());
    add(&(report.len() as u16 + 2).to_le_bytes());
    add(report);
    connection.transfer(&output[..end], &mut [])
}
