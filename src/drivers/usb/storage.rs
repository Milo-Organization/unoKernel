//! USB drives: sticks, card readers, and disks in a case of their own. They take
//! SCSI commands, each wrapped into a message of its own.
//!
//! Only the task for USB talks to them. Others leave it a job, and wait until it
//! is done.

use super::controller::{Controller, Failure};
use super::description::Interface;
use super::device::Function;
use crate::cpu::timer;
use crate::memory::frames::FRAME_SIZE;
use crate::process::task;
use crate::util::sync::SpinLock;
use crate::util::text::Text;
use core::sync::atomic::{AtomicU64, Ordering};

/// Drives that take the usual commands, one at a time.
pub const CLASS: [u8; 3] = [8, 6, 0x50];

pub const MAX_DRIVES: usize = 4;
const PAGE: usize = FRAME_SIZE as usize;

/// What the driver knows about a drive.
#[derive(Clone, Copy)]
pub struct Properties {
    /// Never used again, not even for the same drive.
    pub id: u64,
    pub model: Text,
    pub sectors: u64,
    pub sector_size: usize,
}

/// All drives that are connected right now.
static DRIVES: SpinLock<[Option<Properties>; MAX_DRIVES]> = SpinLock::new([None; MAX_DRIVES]);
static LAST_ID: AtomicU64 = AtomicU64::new(0);

pub fn drives() -> [Option<Properties>; MAX_DRIVES] {
    *DRIVES.lock()
}

/// How to reach a drive.
pub struct Drive {
    id: u64,
    interface: u8,
    input: u8,
    output: u8,
    last_message: u32,
}

impl Drive {
    /// The drive is gone.
    pub fn remove(&self) {
        for drive in DRIVES.lock().iter_mut() {
            *drive = drive.filter(|drive| drive.id != self.id);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Read { sector: u64, sectors: u16 },
    Write { sector: u64, sectors: u16 },
    Flush,
}

struct Job {
    drive: u64,
    work: Work,
    /// What to write, or what was read.
    data: [u8; PAGE],
    state: JobState,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum JobState {
    None,
    Waiting,
    Running,
    /// Nobody waits for it any more, but it is still going on.
    GivenUp,
    Done(Result<(), Failure>),
}

/// The disk code only asks for one thing at a time.
static JOB: SpinLock<Job> = SpinLock::new(Job {
    drive: 0,
    work: Work::Flush,
    data: [0; PAGE],
    state: JobState::None,
});

/// Lets the task for USB do something, and waits for that. The data goes to or
/// comes from the slice.
pub fn run(drive: u64, work: Work, data: &mut [u8]) -> Result<(), Failure> {
    /// Longer than the driver itself waits, with several tries.
    const PATIENCE: u64 = 60_000;

    {
        let mut job = JOB.lock();
        if !matches!(job.state, JobState::None | JobState::Done(_)) {
            return Err(Failure::NoAnswer);
        }
        (job.drive, job.work, job.state) = (drive, work, JobState::Waiting);
        if matches!(work, Work::Write { .. }) {
            job.data[..data.len()].copy_from_slice(data);
        }
    }
    task::notify();
    task::poll_for(PATIENCE, || matches!(JOB.lock().state, JobState::Done(_)));
    let mut job = JOB.lock();
    let JobState::Done(result) = job.state else {
        job.state = match job.state {
            JobState::Running => JobState::GivenUp,
            _ => JobState::None,
        };
        return Err(Failure::NoAnswer);
    };
    if matches!(work, Work::Read { .. }) && result.is_ok() {
        data.copy_from_slice(&job.data[..data.len()]);
    }
    job.state = JobState::None;
    result
}

pub fn has_work() -> bool {
    JOB.lock().state == JobState::Waiting
}

/// Does what someone asked for, if they did.
pub fn do_work<'a>(controllers: impl Iterator<Item = &'a mut Controller>) {
    let (id, work) = {
        let mut job = JOB.lock();
        if job.state != JobState::Waiting {
            return;
        }
        job.state = JobState::Running;
        (job.drive, job.work)
    };
    let mut result = Err(Failure::Refused);
    for controller in controllers {
        if let Some(place) = controller.find_drive(id) {
            result = controller.do_job(place, work);
            break;
        }
    }
    let mut job = JOB.lock();
    job.state = match job.state {
        JobState::GivenUp => JobState::None,
        _ => JobState::Done(result),
    };
    drop(job);
    task::notify();
}

/// The number of a device, and which of its functions is the drive.
type DrivePlace = (u8, usize);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    None,
    Read,
    Write,
}

/// Why a drive did not do something: a general reason, and more about it.
type Reason = (u8, u8);
/// Something changed, for example because the drive was just turned on.
const ATTENTION: u8 = 6;
const NOT_READY: u8 = 2;
/// This drive has room for something like a card, and it is empty.
const NOTHING_INSIDE: u8 = 0x3A;

enum Trouble {
    Usb(Failure),
    Drive(Reason),
}

impl From<Failure> for Trouble {
    fn from(failure: Failure) -> Self {
        Self::Usb(failure)
    }
}

impl From<Trouble> for Failure {
    fn from(trouble: Trouble) -> Self {
        match trouble {
            Trouble::Usb(failure) => failure,
            Trouble::Drive(_) => Self::Refused,
        }
    }
}

impl Controller {
    fn drive(&mut self, (number, index): DrivePlace) -> Result<&mut Drive, Failure> {
        match &mut self.device(number)?.functions[index] {
            Some(Function::Drive(drive)) => Ok(drive),
            _ => Err(Failure::Refused),
        }
    }

    fn find_drive(&self, id: u64) -> Option<DrivePlace> {
        if self.is_lost {
            return None;
        }
        self.devices.iter().enumerate().find_map(|(i, device)| {
            let mut functions = device.as_ref()?.functions.iter();
            let index = functions
                .position(|f| matches!(f, Some(Function::Drive(drive)) if drive.id == id))?;
            Some((i as u8 + 1, index))
        })
    }

    pub fn set_up_drive(&mut self, number: u8, interface: &Interface) -> Result<(), Failure> {
        let (input, output) = self.open_bulk_pipes(number, interface)?;
        let device = self.device(number)?;
        let id = LAST_ID.fetch_add(1, Ordering::Relaxed) + 1;
        device.add(Function::Drive(Drive {
            id,
            interface: interface.number,
            input,
            output,
            last_message: 0,
        }))?;
        let index = device.functions.iter().flatten().count() - 1;
        match self.read_properties((number, index), id) {
            Ok(properties) => {
                let mut drives = DRIVES.lock();
                let place = drives.iter_mut().find(|drive| drive.is_none());
                *place.ok_or(Failure::NoMemory)? = Some(properties);
                Ok(())
            }
            Err(trouble) => {
                self.device(number)?.functions[index] = None;
                match trouble {
                    Trouble::Drive((_, NOTHING_INSIDE)) => Ok(()),
                    trouble => Err(trouble.into()),
                }
            }
        }
    }

    fn read_properties(&mut self, place: DrivePlace, id: u64) -> Result<Properties, Trouble> {
        const INQUIRY: u8 = 0x12;
        const IS_READY: u8 = 0x00;
        const READ_SIZE: u8 = 0x25;
        const READ_LONG_SIZE: [u8; 2] = [0x9E, 0x10];
        const START_TIME: u64 = 5000;

        self.command(place, &[INQUIRY, 0, 0, 0, 36, 0], 36, Direction::Read)?;
        let answer: [u8; 36] = self.input_page(place)?;
        if answer[0] & 0x1F != 0 {
            // It is something else, for example a drive for CDs.
            return Err(Trouble::Drive((0, NOTHING_INSIDE)));
        }
        let model = Text::new(answer[8..32].iter().copied().map(char::from));

        // Disks can need a while until they turn.
        let until = timer::milliseconds() + START_TIME;
        loop {
            match self.command(place, &[IS_READY, 0, 0, 0, 0, 0], 0, Direction::None) {
                Ok(()) => break,
                Err(Trouble::Drive(reason @ (NOT_READY, detail))) if detail == NOTHING_INSIDE => {
                    return Err(Trouble::Drive(reason));
                }
                Err(Trouble::Drive(_)) if timer::milliseconds() < until => task::sleep(100),
                Err(trouble) => return Err(trouble),
            }
        }

        let command = [READ_SIZE, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        self.command(place, &command, 8, Direction::Read)?;
        let [last, size] = self.input_page::<[[u8; 4]; 2]>(place)?;
        let (mut last, mut size) = (u32::from_be_bytes(last).into(), u32::from_be_bytes(size));
        if last == u64::from(u32::MAX) {
            let [a, b] = READ_LONG_SIZE;
            let command = [a, b, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 32, 0, 0];
            self.command(place, &command, 32, Direction::Read)?;
            let answer: [u8; 12] = self.input_page(place)?;
            let (low, high) = answer.split_at(8);
            last = u64::from_be_bytes(low.try_into().expect("eight bytes"));
            size = u32::from_be_bytes(high.try_into().expect("four bytes"));
        }
        Ok(Properties {
            id,
            model,
            sectors: last.saturating_add(1),
            sector_size: size as usize,
        })
    }

    /// The start of what the drive sent last.
    fn input_page<T: Copy>(&mut self, place: DrivePlace) -> Result<T, Failure> {
        let input = self.drive(place)?.input;
        Ok(self.device(place.0)?.pipe(input)?.page.read(0))
    }

    fn do_job(&mut self, place: DrivePlace, work: Work) -> Result<(), Failure> {
        const TRIES: usize = 3;
        let sector_size = {
            let id = self.drive(place)?.id;
            let drives = drives();
            let drive = drives.iter().flatten().find(|drive| drive.id == id);
            drive.ok_or(Failure::Refused)?.sector_size
        };
        let mut result = Ok(());
        for _ in 0..TRIES {
            result = match self.try_job(place, work, sector_size) {
                Ok(()) => return Ok(()),
                // It did not even try.
                Err(Trouble::Drive((ATTENTION, _))) => Err(Failure::Refused),
                Err(Trouble::Usb(Failure::Nonsense)) => Err(Failure::Refused),
                Err(trouble) => return Err(trouble.into()),
            };
        }
        result
    }

    fn try_job(
        &mut self,
        place: DrivePlace,
        work: Work,
        sector_size: usize,
    ) -> Result<(), Trouble> {
        const READ: [u8; 2] = [0x28, 0x88];
        const WRITE: [u8; 2] = [0x2A, 0x8A];
        const FLUSH: u8 = 0x35;
        /// The drive does not know the command.
        const UNKNOWN: Reason = (5, 0x20);

        let (codes, sector, sectors, direction) = match work {
            Work::Read { sector, sectors } => (READ, sector, sectors, Direction::Read),
            Work::Write { sector, sectors } => (WRITE, sector, sectors, Direction::Write),
            Work::Flush => {
                let command = [FLUSH, 0, 0, 0, 0, 0, 0, 0, 0, 0];
                return match self.command(place, &command, 0, Direction::None) {
                    // Many sticks have nothing to flush.
                    Err(Trouble::Drive(UNKNOWN)) => Ok(()),
                    result => result,
                };
            }
        };
        let length = usize::from(sectors) * sector_size;
        if length > PAGE {
            return Err(Failure::Nonsense.into());
        }
        let [count_high, count_low] = sectors.to_be_bytes();
        if let Ok(sector) = u32::try_from(sector) {
            let [a, b, c, d] = sector.to_be_bytes();
            let command = [codes[0], 0, a, b, c, d, 0, count_high, count_low, 0];
            self.command(place, &command, length, direction)?;
        } else {
            let [a, b, c, d, e, f, g, h] = sector.to_be_bytes();
            let (high, low) = (count_high, count_low);
            let command = [codes[1], 0, a, b, c, d, e, f, g, h, 0, 0, high, low, 0, 0];
            self.command(place, &command, length, direction)?;
        }
        if direction == Direction::Read {
            let input = self.drive(place)?.input;
            let page = &self.device(place.0)?.pipe(input)?.page;
            page.copy_to(&mut JOB.lock().data[..length]);
        }
        Ok(())
    }

    /// Runs a command, and finds out why if it does not work.
    fn command(
        &mut self,
        place: DrivePlace,
        command: &[u8],
        length: usize,
        direction: Direction,
    ) -> Result<(), Trouble> {
        const GET_REASON: [u8; 6] = [0x03, 0, 0, 0, 18, 0];
        if self.send_command(place, command, length, direction)? {
            return Ok(());
        }
        if !self.send_command(place, &GET_REASON, 18, Direction::Read)? {
            return Err(Failure::Refused.into());
        }
        let reason: [u8; 18] = self.input_page(place)?;
        Err(Trouble::Drive((reason[2] & 0xF, reason[12])))
    }

    /// Sends a message with a command, moves the data, and reads how it went.
    /// Returns whether the drive did it, or `Nonsense` if it lost track and had
    /// to start over.
    fn send_command(
        &mut self,
        place: DrivePlace,
        command: &[u8],
        length: usize,
        direction: Direction,
    ) -> Result<bool, Failure> {
        const COMMAND: u32 = 0x4342_5355;
        const ANSWER: u32 = 0x5342_5355;
        const COMMAND_SIZE: usize = 31;
        const ANSWER_SIZE: usize = 13;

        let number = place.0;
        let drive = self.drive(place)?;
        drive.last_message = drive.last_message.wrapping_add(1);
        let message = drive.last_message;
        let (input, output) = (drive.input, drive.output);

        let page = &self.device(number)?.pipe(output)?.page;
        page.write(0, [COMMAND, message, length as u32]);
        let mut rest = [0; COMMAND_SIZE - 12];
        rest[0] = if direction == Direction::Read {
            0x80
        } else {
            0
        };
        rest[2] = command.len() as u8;
        rest[3..3 + command.len()].copy_from_slice(command);
        page.write(12, rest);
        if self.transfer(number, output, COMMAND_SIZE)? != COMMAND_SIZE {
            return self.start_over(place);
        }

        // If the drive does not want all of the data, its answer says why.
        let moved = match direction {
            Direction::None => Ok(0),
            Direction::Read => self.transfer(number, input, length),
            Direction::Write => {
                let page = &self.device(number)?.pipe(output)?.page;
                page.copy_from(&JOB.lock().data[..length]);
                self.transfer(number, output, length)
            }
        };
        if moved == Err(Failure::NoAnswer) {
            return Err(Failure::NoAnswer);
        }
        // The answer goes into the same page, so keep the data.
        let mut data = [0; PAGE];
        self.device(number)?.pipe(input)?.page.copy_to(&mut data);
        let answer_size = match self.transfer(number, input, ANSWER_SIZE) {
            // It may refuse once to end the data.
            Err(Failure::Refused) => self.transfer(number, input, ANSWER_SIZE)?,
            result => result?,
        };
        let page = &self.device(number)?.pipe(input)?.page;
        let [kind, to_message, missing]: [u32; 3] = page.read(0);
        let result: u8 = page.read(12);
        page.copy_from(&data);
        if answer_size != ANSWER_SIZE || kind != ANSWER || to_message != message || result > 1 {
            return self.start_over(place);
        }
        let is_complete = moved == Ok(length) && missing == 0;
        // Only what the drive says about itself may be shorter than asked.
        let is_description = length < 512;
        if result == 0 && !is_complete && !is_description {
            return Err(Failure::Refused);
        }
        Ok(result == 0)
    }

    /// Makes a drive forget everything about its last command.
    fn start_over(&mut self, place: DrivePlace) -> Result<bool, Failure> {
        let number = place.0;
        let drive = self.drive(place)?;
        let (interface, pipes) = (drive.interface, [drive.input, drive.output]);
        self.request(number, [0x21, 0xFF, 0, 0, interface, 0, 0, 0])?;
        for endpoint in pipes {
            let address = (endpoint / 2) | ((endpoint & 1) << 7);
            self.request(number, [0x02, 1, 0, 0, address, 0, 0, 0])?;
        }
        Err(Failure::Nonsense)
    }
}
