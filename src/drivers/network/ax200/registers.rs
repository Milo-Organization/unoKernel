//! The registers of the card, and how to turn it on and off with them.

use crate::cpu::timer;
use crate::drivers::network::HardwareAddress;
use crate::drivers::pci::Registers;
use crate::process::task;

/// How to reach the registers. The tests have a card that they simulate.
pub trait Bus {
    fn read(&mut self, offset: u64) -> u32;
    /// # Safety
    /// The card can do anything to memory, so the value must be right.
    unsafe fn write(&mut self, offset: u64, value: u32);
}

impl Bus for Registers {
    fn read(&mut self, offset: u64) -> u32 {
        Registers::read(self, offset)
    }

    unsafe fn write(&mut self, offset: u64, value: u32) {
        // SAFETY: the caller promises the same.
        unsafe { Registers::write(self, offset, value) };
    }
}

const SETTINGS: u64 = 0x000;
const EVENT_DELAY: u64 = 0x004;
pub const EVENTS: u64 = 0x008;
const EVENT_MASK: u64 = 0x00C;
pub const TRANSFER_EVENTS: u64 = 0x010;
const RESET: u64 = 0x020;
pub const CONTROL: u64 = 0x024;
const REVISION: u64 = 0x028;
const LINK: u64 = 0x03C;
pub const START_INFORMATION: u64 = 0x040;
const CLEAR_FLAGS: u64 = 0x05C;
const SET_FLAGS: u64 = 0x088;
const SHADOW: u64 = 0x0A8;
const LONG_LATENCY: u64 = 0x0D4;
const CHICKEN: u64 = 0x100;
const THRESHOLD: u64 = 0x240;
const LINK_POWER: u64 = 0x250;
/// Two for the address that the maker of the device chose, and then two for the
/// one from the factory.
const ADDRESSES: [u64; 2] = [0x388, 0x380];
const MEMORY_ADDRESS: u64 = 0x40C;
const MEMORY_DATA: u64 = 0x41C;
/// Says how far a list with things to send is filled.
pub const FILLED_TO_SEND: u64 = 0x460;
/// The same for the list with free memory.
pub const FILLED_FREE: u64 = 0x1C80;

// More registers, which only the ones after this lead to.
const INNER_WRITE_ADDRESS: u64 = 0x444;
const INNER_READ_ADDRESS: u64 = 0x448;
const INNER_WRITE_DATA: u64 = 0x44C;
const INNER_READ_DATA: u64 = 0x450;
const INNER_EVENTS: u32 = 0xA0_5C00;
pub const INNER_LOAD_STATE: u32 = 0xA0_5C40;
pub const INNER_START: u32 = 0xA0_5C44;
const INNER_PROTECTION: u32 = 0xA0_4D00;
const INNER_PERSISTENCE: u32 = 0xA0_3440;
const INNER_RECEIVE: u32 = 0xA0_9820;
const INNER_RECEIVE_STATE: u32 = 0xA0_9808;

// Flags in `SETTINGS`.
const IS_READY: u32 = 1 << 22;
const PREPARE: u32 = 1 << 27;
const WAKE_ON_LINK: u32 = 1 << 19;
const WAKE_ENABLED: u32 = 1 << 28;

// Flags in `CONTROL`.
const HAS_CLOCK: u32 = 1 << 0;
const TURN_ON: u32 = 1 << 2;
const STAY_AWAKE: u32 = 1 << 3;
const FALLS_ASLEEP: u32 = 1 << 4;
/// This is not set if a switch turned the radio off.
const IS_RADIO_ALLOWED: u32 = 1 << 27;

// Flags in `RESET`.
const RESET_ALL: u32 = 1 << 7;
const TRANSFERS_STOPPED: u32 = 1 << 8;
const STOP_TRANSFERS: u32 = 1 << 9;

// What can happen.
pub const IS_ALIVE: u32 = 1 << 0;
const TOO_HOT: u32 = 1 << 6;
const SWITCH_CHANGED: u32 = 1 << 7;
pub const FIRMWARE_FAILED: u32 = 1 << 25;
const HARDWARE_FAILED: u32 = 1 << 29;
const RECEIVED: u32 = 1 << 31;

/// Many registers read as this, or with other low bits, if the card sleeps.
const ASLEEP: u32 = 0xA5A5_A5A0;

/// The registers, and how the driver may wait for them.
pub struct Link<B> {
    bus: B,
    /// Only while the driver starts the card. Later, other tasks need what this
    /// one has locked, so that it must not let them run.
    pub may_sleep: bool,
}

impl<B: Bus> Link<B> {
    pub fn new(bus: B) -> Self {
        Self {
            bus,
            may_sleep: true,
        }
    }

    /// Only the tests need this, for the card that they simulate.
    pub fn bus(&mut self) -> &mut B {
        &mut self.bus
    }

    pub fn read(&mut self, offset: u64) -> u32 {
        self.bus.read(offset)
    }

    pub fn write(&mut self, offset: u64, value: u32) {
        // SAFETY: this driver only tells the card about memory that belongs to
        // them both, for as long as the card is on.
        unsafe { self.bus.write(offset, value) };
    }

    fn set(&mut self, offset: u64, flags: u32) {
        let value = self.read(offset);
        self.write(offset, value | flags);
    }

    fn clear(&mut self, offset: u64, flags: u32) {
        let value = self.read(offset);
        self.write(offset, value & !flags);
    }

    /// Waits a bit before looking at something again.
    pub fn pause(&self) {
        if self.may_sleep {
            task::give_way();
        }
        core::hint::spin_loop();
    }

    fn sleep(&self, milliseconds: u64) {
        if self.may_sleep {
            // The timer could be about to tick.
            task::sleep(milliseconds + 10);
        } else {
            timer::wait_exactly(milliseconds * 1000);
        }
    }

    fn wait_for(&mut self, offset: u64, mask: u32, expected: u32, microseconds: u64) -> bool {
        let end = timer::microseconds() + microseconds;
        loop {
            // Look at the time first, so that being interrupted does no harm.
            let is_late = timer::microseconds() > end;
            if self.read(offset) & mask == expected {
                return true;
            }
            if is_late {
                return false;
            }
            core::hint::spin_loop();
        }
    }

    /// Keeps the card awake while something uses what is inside of it.
    pub fn while_awake<R>(
        &mut self,
        action: impl FnOnce(&mut Self) -> R,
    ) -> Result<R, &'static str> {
        self.set(CONTROL, STAY_AWAKE);
        timer::wait_exactly(2);
        let is_awake = self.wait_for(CONTROL, HAS_CLOCK | FALLS_ASLEEP, HAS_CLOCK, 150_000);
        let result = is_awake.then(|| action(self));
        self.clear(CONTROL, STAY_AWAKE);
        result.ok_or("the card does not wake up")
    }

    /// Reads a register that is further inside. The card must be awake.
    pub fn read_inner(&mut self, address: u32) -> u32 {
        self.write(INNER_READ_ADDRESS, address & 0xF_FFFF | 3 << 24);
        self.read(INNER_READ_DATA)
    }

    pub fn write_inner(&mut self, address: u32, value: u32) {
        self.write(INNER_WRITE_ADDRESS, address & 0xF_FFFF | 3 << 24);
        self.write(INNER_WRITE_DATA, value);
    }

    /// Reads the memory of the card, which must be awake.
    pub fn read_memory(&mut self, address: u32, buffer: &mut [u32]) {
        self.write(MEMORY_ADDRESS, address);
        // The address moves on by itself.
        buffer.fill_with(|| self.read(MEMORY_DATA));
    }

    fn become_ready(&mut self) -> bool {
        const SYSTEM_IS_THERE: u32 = 1 << 5;
        self.set(SETTINGS, IS_READY);
        let is_ready = self.wait_for(SETTINGS, IS_READY, IS_READY, 50);
        if is_ready {
            self.set(SET_FLAGS, SYSTEM_IS_THERE);
        }
        is_ready
    }

    /// Takes the card over, from the firmware of the device or another system.
    pub fn take_over(&mut self) -> Result<(), &'static str> {
        const NO_POWER_SAVING: u32 = 1 << 31;

        if self.read(CONTROL) == u32::MAX {
            return Err("the card is gone");
        }
        if self.become_ready() {
            return Ok(());
        }
        self.set(LINK_POWER, NO_POWER_SAVING);
        self.sleep(1);
        for _ in 0..10 {
            self.set(SETTINGS, PREPARE);
            let end = timer::milliseconds() + 150;
            while timer::milliseconds() < end {
                if self.become_ready() {
                    return Ok(());
                }
                timer::wait_exactly(200);
            }
            self.sleep(25);
        }
        Err("something else uses the card")
    }

    /// The first thing to do with the card, after `take_over`.
    pub fn restart(&mut self) -> Result<(), &'static str> {
        const PERSISTS: u32 = 1 << 12;
        const IS_PROTECTED: u32 = 1 << 12;
        const PLAIN_EVENTS: u32 = 1 << 24;

        // Without this, the card would remember what it did before.
        let state = self.read_inner(INNER_PERSISTENCE);
        if state != ASLEEP && state & PERSISTS != 0 {
            if self.read_inner(INNER_PROTECTION) & IS_PROTECTED != 0 {
                return Err("the card cannot be restarted");
            }
            self.write_inner(INNER_PERSISTENCE, state & !PERSISTS);
        }
        self.reset();
        self.turn_on()?;
        self.while_awake(|link| link.write_inner(INNER_EVENTS, PLAIN_EVENTS))?;
        if self.is_radio_allowed() {
            Ok(())
        } else {
            Err("a switch or key of this device turned Wi-Fi off")
        }
    }

    pub fn is_radio_allowed(&mut self) -> bool {
        self.read(CONTROL) & IS_RADIO_ALLOWED != 0
    }

    fn reset(&mut self) {
        self.set(RESET, RESET_ALL);
        self.sleep(5);
    }

    fn turn_on(&mut self) -> Result<(), &'static str> {
        const NO_SHORT_SLEEP: u32 = 1 << 1;

        self.set(CHICKEN, 1 << 23);
        self.set(THRESHOLD, 0xFFFF_0000);
        self.set(SETTINGS, WAKE_ON_LINK);
        self.set(LINK, NO_SHORT_SLEEP);
        self.set(CONTROL, TURN_ON);
        if self.wait_for(CONTROL, HAS_CLOCK, HAS_CLOCK, 25_000) {
            Ok(())
        } else {
            Err("the card does not turn on")
        }
    }

    /// Makes the card ready to load its firmware, which is for this `radio`.
    pub fn prepare_to_load(&mut self, radio: u32) -> Result<(), &'static str> {
        const SWITCH_FLAGS: [u32; 2] = [1 << 1, 1 << 2];
        const RADIO_SETTINGS: u32 = 0xFF0F;

        self.write(EVENTS, u32::MAX);
        self.write(EVENT_MASK, 0);
        self.write(TRANSFER_EVENTS, u32::MAX);
        for flag in SWITCH_FLAGS {
            self.write(CLEAR_FLAGS, flag);
        }
        self.write(EVENTS, u32::MAX);
        self.turn_on()?;

        let step = self.read(REVISION) & 0b11;
        let (kind, radio_step, dash) = (radio & 0b11, radio >> 2 & 0b11, radio >> 4 & 0b11);
        let settings = self.read(SETTINGS) & !RADIO_SETTINGS;
        self.write(
            SETTINGS,
            settings | step << 2 | kind << 10 | dash << 12 | radio_step << 14,
        );
        // This register has parts, and the first one is the delay.
        let delay = self.read(EVENT_DELAY) & !0xFF;
        self.write(EVENT_DELAY, delay | 0x40);
        self.set(SHADOW, 0x800F_FFFF);
        // Nothing comes from this, because PCI has interrupts turned off. But it
        // is how the card is meant to be used.
        self.write(EVENT_MASK, IS_ALIVE | RECEIVED);
        Ok(())
    }

    /// The part of the revision that the card compares with its firmware.
    pub fn revision(&mut self) -> u32 {
        self.read(REVISION)
    }

    /// Lets the card load its firmware, after it knows where that is.
    pub fn load(&mut self, information: u64) -> Result<(), &'static str> {
        /// While it loads, the card may have to wait 250 microseconds for memory.
        const LATENCY: u32 = 0x88FA_88FA;

        self.write(START_INFORMATION, information as u32);
        self.write(START_INFORMATION + 4, (information >> 32) as u32);
        self.while_awake(|link| {
            link.write(LONG_LATENCY, LATENCY);
            link.write_inner(INNER_START, 1);
        })
    }

    /// Returns what happened since the last time, or `None` if the card is gone.
    pub fn take_events(&mut self) -> Option<u32> {
        let events = self.read(EVENTS);
        if events == u32::MAX || events & !0xF == ASLEEP {
            return None;
        }
        if events != 0 {
            self.write(EVENTS, events);
            self.write(TRANSFER_EVENTS, u32::MAX);
        }
        Some(events)
    }

    /// The events that matter once the firmware runs.
    pub fn enable_events(&mut self) {
        const OTHERS: u32 = 1 << 28 | 1 << 27 | 1 << 3 | 1 << 1;
        let failures = FIRMWARE_FAILED | HARDWARE_FAILED | SWITCH_CHANGED;
        self.write(EVENT_MASK, IS_ALIVE | RECEIVED | failures | OTHERS);
    }

    /// Stops everything, so that the card does not touch memory any more.
    pub fn turn_off(&mut self) {
        const NO_POWER_SAVING: u32 = 1 << 31;
        const IS_IDLE: u32 = 1 << 31;

        self.write(EVENT_MASK, 0);
        self.write(EVENTS, u32::MAX);
        self.write(TRANSFER_EVENTS, u32::MAX);
        // If this does not work, the reset below still does.
        let _ = self.while_awake(|link| {
            link.write_inner(INNER_RECEIVE, 0);
            let end = timer::microseconds() + 10_000;
            while link.read_inner(INNER_RECEIVE_STATE) & IS_IDLE == 0 && timer::microseconds() < end
            {
                core::hint::spin_loop();
            }
        });
        self.set(LINK_POWER, NO_POWER_SAVING);
        self.set(SETTINGS, PREPARE | WAKE_ENABLED);
        self.sleep(1);
        self.clear(LINK_POWER, NO_POWER_SAVING);
        self.sleep(5);
        self.set(RESET, STOP_TRANSFERS);
        self.wait_for(RESET, TRANSFERS_STOPPED, TRANSFERS_STOPPED, 100);
        self.clear(CONTROL, TURN_ON);
        self.reset();
    }

    pub fn hardware_address(&mut self) -> Result<HardwareAddress, &'static str> {
        /// What cards have before someone gives them one.
        const PLACEHOLDER: HardwareAddress = [0x02, 0xCC, 0xAA, 0xFF, 0xEE, 0x00];

        let addresses = self.while_awake(|link| {
            ADDRESSES.map(|offset| {
                let [d, c, b, a] = link.read(offset).to_le_bytes();
                let [f, e, ..] = link.read(offset + 4).to_le_bytes();
                [a, b, c, d, e, f]
            })
        })?;
        let is_valid = |address: &HardwareAddress| {
            address[0] & 1 == 0 && *address != [0; 6] && *address != PLACEHOLDER
        };
        addresses
            .into_iter()
            .find(is_valid)
            .ok_or("the card has no address")
    }
}

/// Says why a card stopped.
pub fn describe_failure(events: u32) -> &'static str {
    if events & TOO_HOT != 0 {
        "it got too hot"
    } else if events & HARDWARE_FAILED != 0 {
        "its hardware failed"
    } else if events & FIRMWARE_FAILED != 0 {
        "its firmware crashed"
    } else {
        "of an unknown problem"
    }
}

pub const FAILURES: u32 = TOO_HOT | HARDWARE_FAILED | FIRMWARE_FAILED;
