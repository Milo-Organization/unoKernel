//! USB keyboards, on controllers of the xHCI kind.
//!
//! A task of its own looks for changes a hundred times per second, which is
//! often enough for typing.

mod controller;
mod device;
mod keys;

use crate::cpu::timer;
use crate::sync::SpinLock;
use crate::{pci, println, task};
use controller::Controller;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use device::{Place, PortState, Speed};

const MAX_CONTROLLERS: usize = 4;

struct Bus {
    controller: Controller,
    ports: [PortState; 256],
}

/// Only used by `init`, and then by the task for as long as the kernel runs.
static BUSES: SpinLock<[Option<Bus>; MAX_CONTROLLERS]> =
    SpinLock::new([const { None }; MAX_CONTROLLERS]);
static KEYBOARDS: AtomicUsize = AtomicUsize::new(0);
static IS_SETTLED: AtomicBool = AtomicBool::new(false);

/// How many keyboards are connected right now.
pub fn keyboards() -> usize {
    KEYBOARDS.load(Ordering::Relaxed)
}

/// Starts all controllers and looks for keyboards. Ones that get connected later
/// work as well.
///
/// # Safety
/// Must be called once, with tasks and the timer running.
pub unsafe fn init() {
    let mut count = 0;
    {
        let mut buses = BUSES.lock();
        for device in pci::devices().filter(|device| device.kind() == controller::KIND) {
            if count == MAX_CONTROLLERS {
                println!("usb: left a controller out, because there are too many");
                break;
            }
            // SAFETY: only this driver uses devices of this kind.
            match unsafe { Controller::start(&device) } {
                Ok(controller) => {
                    for port in 1..=controller.port_count {
                        controller.write_port(port, POWER);
                    }
                    buses[count] = Some(Bus {
                        controller,
                        ports: [PortState::Empty; 256],
                    });
                    count += 1;
                }
                Err(problem) => println!("usb: a controller is not usable, {problem}"),
            }
        }
    }
    if count == 0 {
        println!("usb: no controller that works with this kernel");
        return;
    }
    if task::add_kernel_task("usb", run).is_err() {
        println!("usb: there are too many tasks");
        return;
    }
    // Devices need some time to show up. The search goes on after this.
    let until = timer::milliseconds() + 4000;
    task::wait_for(Some(until), || IS_SETTLED.load(Ordering::Relaxed));
    println!("usb: controllers: {count}, keyboards: {}", keyboards());
}

extern "sysv64" fn run() -> ! {
    // The first look comes after a while, because devices have to notice first
    // that the controller was started again.
    const START_TIME: u64 = 200;
    const PORT_INTERVAL: u64 = 100;

    let mut buses = BUSES.lock();
    let mut next_check = timer::milliseconds() + START_TIME;
    loop {
        for bus in buses.iter_mut().flatten() {
            bus.controller.handle_events();
            bus.controller.check_keyboards();
        }
        if timer::milliseconds() >= next_check {
            let mut is_busy = false;
            for bus in buses.iter_mut().flatten() {
                is_busy |= bus.check_ports();
                is_busy |= bus.controller.check_hubs();
            }
            let working = buses.iter().flatten().filter(|b| !b.controller.is_lost);
            let keyboards = working.map(|bus| bus.controller.count_keyboards()).sum();
            KEYBOARDS.store(keyboards, Ordering::Relaxed);
            if !is_busy && !IS_SETTLED.swap(true, Ordering::Relaxed) {
                task::notify();
            }
            next_check = timer::milliseconds() + PORT_INTERVAL;
        }
        task::sleep(10);
    }
}

// The state of a controller's port.
const CONNECTED: u32 = 1 << 0;
const ENABLED: u32 = 1 << 1;
const RESET: u32 = 1 << 4;
const POWER: u32 = 1 << 9;
const CHANGED_CONNECTION: u32 = 1 << 17;
const CHANGED_RESET: u32 = 1 << 21;
/// All of the changes that a port can report.
const CHANGES: u32 = 0x00FE_0000;

fn speed_of(state: u32) -> u32 {
    state >> 10 & 0xF
}

impl Bus {
    /// Looks for new devices on the controller's own ports, and for ones that
    /// are gone. Returns whether anything happened.
    fn check_ports(&mut self) -> bool {
        let mut is_busy = false;
        for port in 1..=self.controller.port_count {
            if self.controller.is_lost {
                return false;
            }
            is_busy |= self.check_port(port);
        }
        is_busy
    }

    fn check_port(&mut self, port: u8) -> bool {
        let state = self.controller.read_port(port);
        let known = &mut self.ports[usize::from(port)];
        let has_changed = state & CHANGED_CONNECTION != 0;
        if has_changed || (state & CONNECTED == 0 && *known != PortState::Empty) {
            *known = PortState::Empty;
            self.controller.write_port(port, CHANGES);
            self.controller.detach_from(port, None, port);
        }
        if state & CONNECTED == 0 || self.ports[usize::from(port)] == PortState::Done {
            return has_changed;
        }
        // Wait until the plug is all the way in.
        task::sleep(100);
        let result = self.start_device(port);
        let known = &mut self.ports[usize::from(port)];
        *known = known.after(result);
        true
    }

    fn start_device(&mut self, port: u8) -> Result<(), controller::Failure> {
        use controller::Failure;
        const SUPER_SPEED: u32 = 4;

        let controller = &mut self.controller;
        // The fastest devices have ports of their own, which need no reset. None
        // of them are keyboards, and hubs appear a second time as a slower one.
        let is_too_fast = |state| state & ENABLED != 0 && speed_of(state) >= SUPER_SPEED;
        if is_too_fast(controller.read_port(port)) {
            return Ok(());
        }
        controller.write_port(port, RESET);
        if !task::poll_for(1000, || controller.read_port(port) & CHANGED_RESET != 0) {
            return Err(Failure::NoAnswer);
        }
        controller.write_port(port, CHANGES & !CHANGED_CONNECTION);
        task::sleep(20);
        let state = controller.read_port(port);
        if state & ENABLED == 0 {
            return Err(Failure::Refused);
        }
        let speed = match speed_of(state) {
            1 => Speed::Full,
            2 => Speed::Low,
            3 => Speed::High,
            _ => return Ok(()),
        };
        controller.attach(Place {
            root_port: port,
            hub: None,
            port,
            depth: 0,
            route: 0,
            speed,
            translator: None,
        })
    }
}

pub fn self_test() {
    keys::self_test();
    device::self_test();
    // The virtual machine for the tests has one directly, and one behind a hub.
    assert_eq!(keyboards(), 2);

    // Checking the hub is enough to go around every ring a few times.
    let seen = || controller::EVENTS_SEEN.load(Ordering::Relaxed);
    let goal = seen() + 600;
    assert!(task::poll_for(20_000, || seen() >= goal), "{}", seen());
    assert_eq!(keyboards(), 2);
}
