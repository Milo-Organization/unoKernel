//! I2C, a slow bus with two wires for small devices inside of laptops.
//!
//! Only touchpads need it here. Nothing on this bus can be found by looking, so
//! the ACPI tables have to say what there is, see `power`.

mod controller;
mod hid;
mod simulated;

use crate::cpu::paging;
use crate::drivers::hid::touchpad::Report;
use crate::input::mouse;
use crate::input::touchpad::{Contact, MOST_FINGERS, Touchpad};
use crate::process::task;
use crate::util::sync::SpinLock;
use crate::{FRAMES, cpu::timer, println};
use controller::{Controller, Real};

/// What can go wrong with a device or its controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// There is no controller that this driver knows.
    NoController,
    /// Nobody has this address on the bus.
    NoAnswer,
    TooSlow,
    /// The answers make no sense.
    Nonsense,
    NoTouchpad,
}

impl core::fmt::Display for Problem {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str(match self {
            Self::NoController => "its controller is of an unknown kind",
            Self::NoAnswer => "it does not answer",
            Self::TooSlow => "it takes too long",
            Self::Nonsense => "it says something that makes no sense",
            Self::NoTouchpad => "it is something else",
        })
    }
}

/// Where a device is, as the ACPI tables say it.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    /// The registers of the controller.
    pub controller: u64,
    /// Its number on the bus.
    pub address: u16,
    /// Where it describes itself.
    pub description: u16,
    /// The register with the state of the pin that it pulls when it has something
    /// to say, and whether it pulls that down.
    pub pin: Option<(u64, bool)>,
}

/// A way to talk to one device.
trait Connection {
    /// Sends some bytes and then receives some, in one go.
    fn transfer(&mut self, output: &[u8], input: &mut [u8]) -> Result<(), Problem>;
    /// Does the device have something to say? Returns nothing if there is no way
    /// to know.
    fn wants_attention(&mut self) -> Option<bool>;
    fn sleep(&mut self, milliseconds: u64);
}

struct Device {
    controller: Controller<Real>,
    place: Place,
}

impl Connection for Device {
    fn transfer(&mut self, output: &[u8], input: &mut [u8]) -> Result<(), Problem> {
        self.controller.transfer(self.place.address, output, input)
    }

    fn wants_attention(&mut self) -> Option<bool> {
        const IS_HIGH: u32 = 1 << 16;
        let (register, is_low) = self.place.pin?;
        // SAFETY: `start` has mapped the register, and reading it does nothing.
        let state = unsafe { (register as *const u32).read_volatile() };
        Some((state & IS_HIGH == 0) == is_low)
    }

    fn sleep(&mut self, milliseconds: u64) {
        task::sleep(milliseconds);
    }
}

pub const MOST_PLACES: usize = 4;

static PLACES: SpinLock<[Option<Place>; MOST_PLACES]> = SpinLock::new([None; MOST_PLACES]);

/// Starts a task that looks for a touchpad at these places.
///
/// # Safety
/// Must be called once, with tasks and the timer running. The places must come
/// from the tables of this machine.
pub unsafe fn start(places: [Option<Place>; MOST_PLACES]) {
    *PLACES.lock() = places;
    if task::add_kernel_task("touchpad", run).is_err() {
        println!("touchpad: there are too many tasks");
    }
}

extern "sysv64" fn run() -> ! {
    let places = *PLACES.lock();
    for place in places.into_iter().flatten() {
        match open(place) {
            Ok(touchpad) => follow(touchpad),
            // Touchscreens and sensors look the same from the outside.
            Err(Problem::NoTouchpad) => {}
            Err(problem) => println!("touchpad: {problem}"),
        }
    }
    task::finish(crate::abi::Ending::Exited(0));
}

fn open(place: Place) -> Result<hid::Touchpad<Device>, Problem> {
    let map = |address: u64, size: u64| {
        // SAFETY: the tables say that these are registers. This refuses memory
        // that belongs to the kernel or to programs.
        unsafe { paging::map_for_firmware(address, size, &mut FRAMES.lock()) }
            .map_err(|_| Problem::NoController)
    };
    map(place.controller, controller::REGISTERS_SIZE)?;
    if let Some((register, _)) = place.pin {
        map(register, 4)?;
    }
    // SAFETY: they are mapped, and only this task uses them.
    let registers = unsafe { Real::new(place.controller) };
    let device = Device {
        controller: Controller::new(registers)?,
        place,
    };
    hid::Touchpad::open(device, place.description)
}

/// Turns what a touchpad reports into motion, as long as it works.
fn follow(mut device: hid::Touchpad<Device>) {
    /// The timer has no shorter steps.
    const PAUSE: u64 = 10;
    /// More than a touchpad sends between two looks.
    const MOST_REPORTS: usize = 8;
    /// After this many failures in a row, it is gone.
    const MOST_FAILURES: u32 = 50;

    let (width, height) = device.layout.size();
    println!("touchpad: ready, {} by {} mm", width / 1000, height / 1000);
    let mut touchpad = Touchpad::new((width, height), mouse::screen_size().0);
    let mut frame = Frame::default();
    let mut failures = 0;
    while failures < MOST_FAILURES {
        for _ in 0..MOST_REPORTS {
            match device.next_report() {
                Ok(Some(report)) => {
                    failures = 0;
                    if frame.add(&report) {
                        touchpad.handle(&frame.contacts, frame.button, timer::milliseconds());
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    failures += 1;
                    break;
                }
            }
        }
        touchpad.pass_time(timer::milliseconds());
        task::sleep(PAUSE);
    }
    // Nothing should stay pressed.
    touchpad.handle(&[], false, timer::milliseconds());
    touchpad.pass_time(u64::MAX);
    println!("touchpad: it does not answer any more");
}

/// Everything on the touchpad at one time. Some touchpads need several reports
/// for that, and only the first one says how many contacts there are.
#[derive(Default)]
struct Frame {
    contacts: [Option<Contact>; MOST_FINGERS],
    count: usize,
    expected: usize,
    button: bool,
}

impl Frame {
    /// Returns whether that was the last part.
    fn add(&mut self, report: &Report) -> bool {
        if report.count > 0 || self.count >= self.expected {
            *self = Self {
                expected: report.count,
                ..Self::default()
            };
        }
        self.button = report.button;
        // What comes after the last contact is from before.
        for contact in report.contacts.into_iter().flatten() {
            if self.count < self.expected {
                if let Some(place) = self.contacts.get_mut(self.count) {
                    *place = Some(contact);
                }
                self.count += 1;
            }
        }
        self.count >= self.expected
    }
}

pub fn self_test() {
    simulated::self_test();

    let contact = |id| {
        Some(Contact {
            id,
            ..Contact::default()
        })
    };
    let report = |ids: [Option<i32>; 2], count| {
        let mut report = Report {
            count,
            ..Report::default()
        };
        for (place, id) in report.contacts.iter_mut().zip(ids) {
            *place = id.and_then(contact);
        }
        report
    };
    let mut frame = Frame::default();
    assert!(frame.add(&report([Some(1), Some(9)], 1)));
    assert_eq!(frame.contacts[..2], [contact(1), None]);
    // Three fingers, two at a time.
    assert!(!frame.add(&report([Some(1), Some(2)], 3)));
    assert!(frame.add(&report([Some(3), Some(9)], 0)));
    assert_eq!(
        frame.contacts,
        [contact(1), contact(2), contact(3), None, None]
    );
    // The second part got lost.
    assert!(!frame.add(&report([Some(1), Some(2)], 3)));
    assert!(frame.add(&report([Some(4), Some(9)], 1)));
    assert_eq!(frame.contacts[..2], [contact(4), None]);
    // No fingers, only the button.
    assert!(frame.add(&report([Some(9), Some(9)], 0)));
    assert_eq!(frame.contacts[0], None);
    // More than anyone has.
    for _ in 0..40 {
        frame.add(&report([Some(1), Some(2)], 64));
        frame.add(&report([Some(3), Some(4)], 0));
    }
}
