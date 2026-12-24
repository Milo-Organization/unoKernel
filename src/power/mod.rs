//! Batteries, the charger, the lid, the power button, and where the touchpad is.
//!
//! Only the firmware knows how these work on a certain device. It explains that
//! with programs in the ACPI tables, and one task runs them. Everybody else just
//! gets to see what it found out last.

pub mod aml;
mod controller;
mod hardware;
mod resources;
pub mod rest;
mod touchpad;

use crate::abi::PowerInfo;
use crate::boot::acpi::{Hardware, PowerRegisters};
use crate::cpu::{port, timer};
use crate::drivers::i2c;
use crate::drivers::pci::SharedMemory;
use crate::input::keyboard;
use crate::println;
use crate::process::task;
use crate::util::sync::SpinLock;
use crate::util::text::Text;
use aml::{Kind, Machine, Memory, Node, NodeId, Problem, ROOT, SLOTS, Value};
use controller::Controller;
use core::fmt::Write;
use hardware::KernelHardware;

type Firmware = Machine<'static, KernelHardware>;

static STATE: SpinLock<PowerInfo> = SpinLock::new(PowerInfo {
    state: 0,
    percent: 0,
    minutes: 0,
    reserved: 0,
});

/// What the task gets from `init`.
static START: SpinLock<Option<(Firmware, Option<PowerRegisters>)>> = SpinLock::new(None);

/// What the last look at everything has shown.
pub fn state() -> PowerInfo {
    *STATE.lock()
}

/// Reads the programs in the tables, and starts the task that runs them.
///
/// # Safety
/// Must be called once, with tasks and the timer running. `system` must describe
/// this machine.
pub unsafe fn init(system: &Hardware) {
    let start = match read_programs(system) {
        Ok(firmware) => {
            let (count, skipped) = (firmware.all().count(), firmware.skipped);
            print_result(system, count, skipped);
            firmware
        }
        Err(problem) => {
            println!("power: {problem}");
            return;
        }
    };
    *START.lock() = Some((start, system.power));
    if task::add_kernel_task("power", run).is_err() {
        println!("power: there are too many tasks");
    }
}

fn print_result(system: &Hardware, count: usize, skipped: usize) {
    let tables = system.programs.code().count();
    if skipped == 0 {
        println!("power: {count} names in {tables} tables");
    } else {
        println!("power: {count} names in {tables} tables, without {skipped} parts");
    }
}

fn read_programs(system: &Hardware) -> Result<Firmware, &'static str> {
    const HEAP_SIZE: usize = 1024 * 1024;

    let size: usize = system.programs.code().map(<[u8]>::len).sum();
    if size == 0 {
        return Err("the firmware does not explain how it works");
    }
    // Real tables have one name for every 50 bytes.
    let node_count = size / 20 + 2048;
    let code = SharedMemory::new_block(size)?;
    let nodes = SharedMemory::new_block(node_count * size_of::<Node>())?;
    let heap = SharedMemory::new_block(HEAP_SIZE)?;
    let slots = SharedMemory::new_block(size_of::<Value>() * SLOTS)?;
    // SAFETY: each of these is a new block of the right size that nobody else
    // has, and it is never given back. Pages are aligned for everything, and all
    // of it gets a value before there is a reference.
    let (code, memory) = unsafe {
        let nodes = nodes.address() as *mut Node;
        for place in 0..node_count {
            nodes.add(place).write(Node::EMPTY);
        }
        let slots = slots.address() as *mut Value;
        for place in 0..SLOTS {
            slots.add(place).write(Value::Nothing);
        }
        let memory = Memory {
            nodes: core::slice::from_raw_parts_mut(nodes, node_count),
            heap: core::slice::from_raw_parts_mut(heap.address() as *mut u64, HEAP_SIZE / 8),
            slots: &mut *slots.cast(),
        };
        let mut end = 0;
        for table in system.programs.code() {
            code.write_bytes(end, table);
            end += table.len();
        }
        let code = core::slice::from_raw_parts(code.address() as *const u8, size);
        (code, memory)
    };
    let has_long_numbers = system.programs.has_long_numbers;
    let mut firmware = Machine::new(code, has_long_numbers, memory, KernelHardware::new());
    let mut start = 0;
    for table in system.programs.code() {
        firmware.load(start, start + table.len());
        start += table.len();
    }
    Ok(firmware)
}

const MAX_BATTERIES: usize = 4;

/// The devices that matter here.
#[derive(Default)]
struct Devices {
    controller: Option<NodeId>,
    batteries: [Option<NodeId>; MAX_BATTERIES],
    lid: Option<NodeId>,
}

/// Wakes up ten times per second, which is fast enough for a button.
extern "sysv64" fn run() -> ! {
    const PAUSE: u64 = 100;
    const BETWEEN_LOOKS: u64 = 5_000;

    let start = START.lock().take();
    let Some((mut firmware, registers)) = start else {
        task::finish(crate::abi::Ending::Exited(0));
    };
    if let Some(registers) = &registers {
        take_over(registers);
        want_button(registers);
    }
    let devices = start_devices(&mut firmware);
    let touchpads = touchpad::find(&mut firmware);
    if touchpads[0].is_some() {
        // SAFETY: this task only runs once, and it is a task. The places come from
        // the tables.
        unsafe { i2c::start(touchpads) };
    }
    let mut events = GeneralEvents::new(&mut firmware);
    let mut next_look = 0;
    loop {
        if let Some(registers) = &registers {
            if registers.has_button && take_button(registers) {
                keyboard::press_power();
            }
            events.handle(&mut firmware, registers);
        }
        if let Some(id) = devices.controller {
            handle_controller(&mut firmware, id);
        }
        if core::mem::take(&mut firmware.hardware.was_pressed) {
            keyboard::press_power();
        }
        let has_changed = core::mem::take(&mut firmware.hardware.has_changed);
        let now = timer::milliseconds();
        let info = if has_changed || now >= next_look {
            next_look = now + BETWEEN_LOOKS;
            Some(look(&mut firmware, &devices))
        } else {
            None
        };
        if let Some(info) = info {
            let old = core::mem::replace(&mut *STATE.lock(), info);
            if old != info {
                rest::follow(&old, &info);
                task::notify();
            }
        }
        task::sleep(PAUSE);
    }
}

/// Until this, the firmware handles everything by itself, and the kernel would
/// not hear about any of it.
fn take_over(registers: &PowerRegisters) {
    const BELONGS_TO_KERNEL: u16 = 1 << 0;
    // SAFETY: the tables say that this is what the ports are for.
    let is_done = || unsafe { port::read_u16(registers.control) } & BELONGS_TO_KERNEL != 0;
    if registers.control == 0 || is_done() {
        return;
    }
    if registers.command != 0 && registers.take_over != 0 {
        // SAFETY: as above.
        unsafe { port::write_u8(registers.command, registers.take_over) };
        task::poll_for(3_000, is_done);
    }
}

const BUTTON: u16 = 1 << 8;

/// Turns on the event for the power button. It would cause an interrupt as well,
/// but nothing lets that one through.
fn want_button(registers: &PowerRegisters) {
    if !registers.has_button {
        return;
    }
    // One press could be the one that turned the device on.
    take_button(registers);
    for port in registers.events.into_iter().filter(|&port| port != 0) {
        let port = port + registers.wanted_events;
        // SAFETY: the tables say that this is what the ports are for.
        unsafe { port::write_u16(port, port::read_u16(port) | BUTTON) };
    }
}

/// Was the power button pressed since the last time?
fn take_button(registers: &PowerRegisters) -> bool {
    let mut was_pressed = false;
    for port in registers.events.into_iter().filter(|&port| port != 0) {
        // SAFETY: the tables say that this is what the ports are for. Writing a
        // one clears that event, and only that.
        unsafe {
            // Hardware that is not there has all bits set.
            let events = port::read_u16(port);
            if events & BUTTON != 0 && events != u16::MAX {
                port::write_u16(port, BUTTON);
                was_pressed = true;
            }
        }
    }
    was_pressed
}

/// Does what every system has to do before anything else: it tells the devices
/// that it is here, and that they can use the registers.
fn start_devices(firmware: &mut Firmware) -> Devices {
    let mut devices = Devices::default();
    let mut buttons = 0;
    for id in firmware.all() {
        if firmware.is_device(id, "PNP0C09") && devices.controller.is_none() {
            devices.controller = Some(id);
            let mut resources = [0; 256];
            let length = firmware
                .get(id, "_CRS")
                .ok()
                .and_then(|value| firmware.copy_bytes(value, &mut resources));
            let resources = &resources[..length.unwrap_or(0)];
            firmware.hardware.controller = Controller::new(resources);
        } else if firmware.is_device(id, "PNP0C0C") && buttons == 0 {
            buttons = id;
        }
    }
    firmware.hardware.button = Some(buttons).filter(|&id| id != ROOT);

    allow_registers(firmware, false);
    start_device(firmware, ROOT, true);
    allow_registers(firmware, true);

    let mut batteries = devices.batteries.iter_mut();
    for id in firmware.all() {
        if firmware.is_device(id, "PNP0C0A") {
            if let Some(battery) = batteries.next() {
                *battery = Some(id);
            }
        } else if firmware.is_device(id, "PNP0C0D") {
            devices.lid = Some(id);
        }
    }
    devices
}

/// Runs `_INI` for a device and everything on it, from the top down.
fn start_device(firmware: &mut Firmware, id: NodeId, is_top: bool) {
    if !is_top && firmware.kind(id) == Kind::Device && !firmware.is_present(id) {
        return;
    }
    if let Some(method) = firmware.find(id, "_INI") {
        let _ = firmware.evaluate(method, &[]);
    }
    // The devices are all there already, but a method can still add names that
    // are gone afterwards, so this looks for the next one each time.
    let mut last = None;
    while let Some(next) = next_child(firmware, id, last) {
        last = Some(next);
        if matches!(
            firmware.kind(next),
            Kind::Device | Kind::Scope | Kind::Processor
        ) {
            start_device(firmware, next, false);
        }
    }
}

fn next_child(firmware: &Firmware, id: NodeId, last: Option<NodeId>) -> Option<NodeId> {
    let mut children = firmware.children(id);
    if last.is_some() {
        children.find(|&child| Some(child) == last);
    }
    children.next()
}

/// Runs the `_REG` methods, for the embedded controller or for everything else.
fn allow_registers(firmware: &mut Firmware, for_controller: bool) {
    for id in firmware.all() {
        if firmware.name(id) != *b"_REG" {
            continue;
        }
        let Some(device) = firmware.parent(id) else {
            continue;
        };
        for space in 0..=aml::CONTROLLER {
            let is_right = (space == aml::CONTROLLER) == for_controller;
            let is_used = firmware.children(device).any(
                |child| matches!(firmware.kind(child), Kind::Region { space: other, .. } if other == space),
            );
            if is_right && is_used {
                let _ = firmware.run(id, &[space.into(), 1]);
            }
        }
    }
}

/// Runs the methods for what the embedded controller has to tell.
fn handle_controller(firmware: &mut Firmware, id: NodeId) {
    // More than this can wait for the next round.
    for _ in 0..8 {
        let Some(number) = firmware.hardware.next_event() else {
            return;
        };
        let mut name = Text::EMPTY;
        let _ = write!(name, "_Q{number:02X}");
        if let Some(method) = firmware.find(id, name.as_str()) {
            let _ = firmware.evaluate(method, &[]);
        }
    }
}

/// Events of other hardware, which have a number each. The tables have a method
/// for some of them.
struct GeneralEvents {
    /// These only matter when the device sleeps.
    ignored: [bool; 256],
    /// How many times in a row there was an event. One that never ends would keep
    /// the processor busy for nothing.
    in_a_row: [u8; 256],
}

impl GeneralEvents {
    fn new(firmware: &mut Firmware) -> Self {
        let mut ignored = [false; 256];
        for id in firmware.all() {
            if firmware.name(id) == *b"_PRW"
                && let Ok(value) = firmware.evaluate(id, &[])
                && let Ok(number) = firmware.integer_in(value, 0)
                && let Some(is_ignored) = ignored.get_mut(number as usize)
            {
                *is_ignored = true;
            }
        }
        Self {
            ignored,
            in_a_row: [0; 256],
        }
    }

    fn handle(&mut self, firmware: &mut Firmware, registers: &PowerRegisters) {
        for (port, length, first) in registers.general {
            for place in (0..length).filter(|_| port != 0) {
                let port = port + u16::from(place);
                // SAFETY: the tables say that this is what the ports are for.
                let events = unsafe { port::read_u8(port) };
                for bit in 0..8 {
                    let number = usize::from(first) + usize::from(place) * 8 + bit;
                    let Some(in_a_row) = self.in_a_row.get_mut(number) else {
                        break;
                    };
                    // Hardware that is not there has all bits set.
                    if events >> bit & 1 == 0 || events == u8::MAX {
                        *in_a_row = 0;
                        continue;
                    }
                    const TOO_MANY: u8 = 20;
                    if self.ignored[number] || *in_a_row >= TOO_MANY {
                        continue;
                    }
                    *in_a_row += 1;
                    handle_event(firmware, port, 1 << bit, number);
                }
            }
        }
    }
}

fn handle_event(firmware: &mut Firmware, port: u16, bit: u8, number: usize) {
    // SAFETY: the port has events, and writing a one clears only that one.
    let clear = || unsafe { port::write_u8(port, bit) };
    let Some(scope) = firmware.find(ROOT, "\\_GPE") else {
        return;
    };
    for (kind, stays) in [("_E", false), ("_L", true)] {
        let mut name = Text::EMPTY;
        let _ = write!(name, "{kind}{number:02X}");
        let Some(method) = firmware.find(scope, name.as_str()) else {
            continue;
        };
        // One kind happens once. The other stays until its reason is gone, which
        // is what the method is for.
        if !stays {
            clear();
        }
        let _ = firmware.evaluate(method, &[]);
        if stays {
            clear();
        }
    }
}

/// Numbers from a battery, all in the same unit.
#[derive(Clone, Copy, Default)]
struct Battery {
    is_charging: bool,
    is_discharging: bool,
    full: u64,
    left: u64,
    rate: u64,
}

fn look(firmware: &mut Firmware, devices: &Devices) -> PowerInfo {
    let mut batteries = [None; MAX_BATTERIES];
    for (battery, id) in batteries.iter_mut().zip(devices.batteries) {
        *battery = id.and_then(|id| look_at_battery(firmware, id));
    }
    let mut info = combine(batteries.into_iter().flatten());
    if let Some(lid) = devices.lid
        && let Ok(is_open) = firmware.get_integer(lid, "_LID")
    {
        info.state |= PowerInfo::HAS_LID;
        if is_open == 0 {
            info.state |= PowerInfo::LID_CLOSED;
        }
    }
    info
}

fn look_at_battery(firmware: &mut Firmware, id: NodeId) -> Option<Battery> {
    const IS_THERE: u64 = 1 << 4;
    const UNKNOWN: u64 = u32::MAX as u64;
    const DISCHARGING: u64 = 1 << 0;
    const CHARGING: u64 = 1 << 1;

    if firmware.get_integer(id, "_STA").ok()? & IS_THERE == 0 {
        return None;
    }
    // The newer list has one more number in front.
    let (list, first) = match firmware.get(id, "_BIX") {
        Err(Problem::NotFound) => (firmware.get(id, "_BIF").ok()?, 0),
        list => (list.ok()?, 1),
    };
    let new = firmware.integer_in(list, first + 1).ok()? & UNKNOWN;
    let last = firmware.integer_in(list, first + 2).ok()? & UNKNOWN;
    let list = firmware.get(id, "_BST").ok()?;
    let [state, rate, left] = [0, 1, 2].map(|place| firmware.integer_in(list, place));
    let known = |number: u64| Some(number & UNKNOWN).filter(|&n| n != UNKNOWN);
    let state = state.ok()?;
    Some(Battery {
        is_charging: state & CHARGING != 0,
        is_discharging: state & DISCHARGING != 0,
        full: known(last).filter(|&full| full > 0).or(known(new))?,
        left: known(left.ok()?)?,
        rate: known(rate.ok()?).unwrap_or(0),
    })
}

fn combine(batteries: impl Iterator<Item = Battery>) -> PowerInfo {
    let mut sum = Battery::default();
    let mut info = PowerInfo::default();
    for battery in batteries {
        info.state |= PowerInfo::HAS_BATTERY;
        sum.is_charging |= battery.is_charging;
        sum.is_discharging |= battery.is_discharging;
        sum.full += battery.full;
        sum.left += battery.left.min(battery.full);
        sum.rate += battery.rate;
    }
    if sum.full == 0 {
        return info;
    }
    info.percent = ((sum.left * 100 + sum.full / 2) / sum.full) as u32;
    let missing = if sum.is_discharging {
        info.state |= PowerInfo::DISCHARGING;
        sum.left
    } else if sum.is_charging {
        info.state |= PowerInfo::CHARGING;
        sum.full - sum.left
    } else {
        0
    };
    info.minutes = (missing * 60).checked_div(sum.rate).unwrap_or(0) as u32;
    info
}

/// Shows everything to someone at the prompt.
pub fn print_state() {
    let info = state();
    let is = |state| info.state & state != 0;
    if is(PowerInfo::HAS_BATTERY) {
        let doing = match (is(PowerInfo::CHARGING), is(PowerInfo::DISCHARGING)) {
            (_, true) => "in use",
            (true, _) => "charging",
            _ => "not in use",
        };
        crate::print!("battery: {}%, {doing}", info.percent);
        match (info.minutes / 60, info.minutes % 60) {
            (0, 0) => println!(),
            (hours, minutes) => println!(", {hours}:{minutes:02} hours left"),
        }
    } else {
        println!("battery: none");
    }
    if is(PowerInfo::HAS_LID) {
        let state = if is(PowerInfo::LID_CLOSED) {
            "closed"
        } else {
            "open"
        };
        println!("lid: {state}");
    }
}

pub fn self_test() {
    controller::self_test();
    resources::self_test();
    aml::self_test();

    let battery = Battery {
        is_discharging: true,
        full: 50_000,
        left: 20_000,
        rate: 10_000,
        ..Battery::default()
    };
    let expected = PowerInfo {
        state: PowerInfo::HAS_BATTERY | PowerInfo::DISCHARGING,
        percent: 40,
        minutes: 120,
        reserved: 0,
    };
    assert_eq!(combine([battery].into_iter()), expected);
    let charging = Battery {
        is_charging: true,
        is_discharging: false,
        // Some count more than what fits.
        left: 60_000,
        ..battery
    };
    let info = combine([charging, charging].into_iter());
    assert_eq!((info.percent, info.minutes), (100, 0));
    assert_eq!(combine([].into_iter()), PowerInfo::default());
    let broken = Battery {
        rate: 0,
        full: 0,
        ..battery
    };
    assert_eq!(combine([broken].into_iter()).percent, 0);
}
