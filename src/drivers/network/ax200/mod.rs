//! The Intel AX200, a Wi-Fi card that many laptops have.
//!
//! The card runs a program of its own, the firmware, which Intel makes. It takes
//! care of everything that has to be fast. This driver gives it the firmware,
//! and tells it with messages what to do: which channels to search, and which
//! access point to talk with. Encryption is not up to the card, see
//! `crate::network::wifi`.
//!
//! There is no public documentation. What the registers and messages mean comes
//! from the open source drivers iwx of OpenBSD and iwlwifi of Linux. The code is
//! our own, and simpler: one network at a time, channels that are 20 megahertz
//! wide, the rates from before Wi-Fi 4, and no power saving.

mod firmware;
mod lists;
mod messages;
mod radio;
mod registers;
pub mod simulated;

use super::{HardwareAddress, RADIO_CAPACITY, Target};
use crate::cpu::timer;
use crate::drivers::pci::{Device, Registers, SharedMemory};
use crate::println;
use firmware::{Firmware, MAX_SECTIONS, PARTS};
use lists::{FIRST_PART, Message, ReceiveList, SendList};
use messages::{Content, Kind, Timing};
use registers::{Bus, FAILURES, FILLED_FREE, FILLED_TO_SEND, IS_ALIVE, Link};

const INTEL: u16 = 0x8086;

pub fn is_supported(device: &Device) -> bool {
    device.model() == (INTEL, 0x2723)
}

/// The numbers of the queues.
const COMMANDS: u8 = 0;
const PACKETS: u8 = 1;

/// Room for this many packets that came in while we waited for something else.
const MAX_KEPT: usize = 8;
/// How many packets the card can have to send at once.
const MAX_SENDING: usize = 64;
/// Packets get a buffer of this size each.
const PACKET_SIZE: usize = 2048;
const _: () = assert!(RADIO_CAPACITY + 64 <= PACKET_SIZE);

const ANSWER_CAPACITY: usize = 512;

/// What the card is doing about searching.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Search {
    None,
    Running {
        /// To notice if the card forgets about it.
        until: u64,
    },
}

/// What the card knows about, and has to forget in the right order.
#[derive(Clone, Copy, Default)]
struct Known {
    channel: bool,
    mac: bool,
    binding: bool,
    station: bool,
    queue: bool,
    protection: bool,
    /// It knows that the access point let us in.
    joined: bool,
}

pub struct Card<B = Registers> {
    link: Link<B>,
    /// Does the bus let the card say how long it can wait?
    reports_latency: bool,
    /// Which radio the firmware is for.
    radio: u32,
    /// Tells the card at the start where everything is.
    information: SharedMemory,
    received: ReceiveList,
    /// How far the card knows that it can use the memory in there.
    last_offered: u32,
    commands: SendList,
    command: SharedMemory,
    answer: [u8; ANSWER_CAPACITY],
    packets: SendList,
    packet_buffers: SharedMemory,
    /// The card wants to know the size of every packet before it reads them.
    packet_sizes: SharedMemory,
    /// The first packet that the card may still need.
    first_sending: usize,
    kept: SharedMemory,
    kept_lengths: [usize; MAX_KEPT],
    first_kept: usize,
    kept_count: usize,

    address: HardwareAddress,
    channels: [u8; messages::MAX_CHANNELS],
    channel_count: usize,
    /// Where the card describes its last failure, for both of its processors.
    failure_tables: Option<[u32; 2]>,
    is_ready: bool,
    search: Search,
    known: Known,
    target: Option<Target>,
    /// The number that the access point gave us.
    number: Option<u16>,
    timing: Option<Timing>,
    signal: i8,
    /// Nothing works any more after this.
    problem: Option<&'static str>,
}

impl Card {
    /// Gets a card ready, but does not turn it on yet.
    ///
    /// # Safety
    /// No other driver may use this device.
    pub unsafe fn open(device: &Device, file: &[u8]) -> Result<Self, &'static str> {
        // SAFETY: the caller promises that the device is ours, and
        // `is_supported` was true for it.
        let registers = unsafe {
            device.end_intel_retry_limit();
            device.open(0)?
        };
        Self::new(registers, device.reports_latency(), file)
    }
}

impl<B: Bus> Card<B> {
    fn new(bus: B, reports_latency: bool, file: &[u8]) -> Result<Self, &'static str> {
        let firmware = Firmware::parse(file)?;
        println!("wi-fi: Intel AX200 with firmware {}", firmware.name());
        let mut counts = [0; PARTS];
        let information = SharedMemory::new(false)?;
        // This memory stays. The card loads some of it later, when it needs it, and
        // all of it if it has to start again.
        for (part, content) in firmware.sections() {
            let memory = SharedMemory::new_block(content.len())?;
            memory.write_bytes(0, content);
            // The second processor comes first here.
            let start = 192 + [1, 0, 2][part] * MAX_SECTIONS * 8;
            information.write(start + counts[part] * 8, memory.address());
            counts[part] += 1;
        }
        Ok(Self {
            link: Link::new(bus),
            reports_latency,
            radio: firmware.radio,
            information,
            received: ReceiveList::new()?,
            last_offered: 0,
            commands: SendList::new()?,
            command: SharedMemory::new(false)?,
            answer: [0; ANSWER_CAPACITY],
            packets: SendList::new()?,
            packet_buffers: SharedMemory::new_block(MAX_SENDING * PACKET_SIZE)?,
            packet_sizes: SharedMemory::new(false)?,
            first_sending: 0,
            kept: SharedMemory::new_block(MAX_KEPT * PACKET_SIZE)?,
            kept_lengths: [0; MAX_KEPT],
            first_kept: 0,
            kept_count: 0,
            address: [0; 6],
            channels: [0; messages::MAX_CHANNELS],
            channel_count: 0,
            failure_tables: None,
            is_ready: false,
            search: Search::None,
            known: Known::default(),
            target: None,
            number: None,
            timing: None,
            signal: 0,
            problem: Some("it is not turned on"),
        })
    }

    /// Turns the card on. This also helps after it stopped working. It takes up
    /// to a few seconds, and other tasks run in the meantime.
    pub fn start(&mut self) -> Result<(), &'static str> {
        self.link.may_sleep = true;
        self.problem = None;
        let result = self.try_to_start();
        if let Err(problem) = result {
            self.link.turn_off();
            self.problem = Some(problem);
        }
        self.link.may_sleep = false;
        result
    }

    /// Only the tests need this.
    pub fn bus(&mut self) -> &mut B {
        self.link.bus()
    }

    fn try_to_start(&mut self) -> Result<(), &'static str> {
        self.received.clear();
        self.commands.clear();
        self.packets.clear();
        self.packet_sizes.clear();
        (self.first_sending, self.kept_count) = (0, 0);
        self.known = Known::default();
        self.search = Search::None;
        (self.target, self.number, self.timing) = (None, None, None);
        (self.failure_tables, self.is_ready) = (None, false);

        self.link.take_over()?;
        self.link.restart()?;
        self.address = self.link.hardware_address()?;
        self.load()?;
        self.configure()
    }

    /// Lets the card load its firmware, and waits until that runs.
    fn load(&mut self) -> Result<(), &'static str> {
        const SIZE: u16 = 1792;
        const VERSION: usize = 0;
        const SETTINGS: usize = 8;
        const RECEIVE_LIST: usize = 24;
        const COMMAND_LIST: usize = 48;
        /// Long entries in lists to send, 512 to receive, with 4 KiB each.
        const FLAGS: u32 = 1 << 8 | 9 << 4 | 4 << 9;
        /// Stands for 256 entries.
        const COMMAND_COUNT: u8 = 5;

        self.link.prepare_to_load(self.radio)?;
        let information = &self.information;
        information.write(VERSION, self.link.revision() as u16);
        information.write(VERSION + 4, SIZE / 4);
        information.write(SETTINGS, FLAGS);
        for (number, address) in self.received.addresses().into_iter().enumerate() {
            information.write(RECEIVE_LIST + number * 8, address);
        }
        information.write(COMMAND_LIST, self.commands.address());
        information.write(COMMAND_LIST + 8, COMMAND_COUNT);
        self.link.load(information.address())?;

        let end = timer::milliseconds() + 1000;
        let mut events = 0;
        while events & IS_ALIVE == 0 {
            let is_late = timer::milliseconds() > end;
            events |= self.link.take_events().ok_or("the card is gone")?;
            if events & FAILURES != 0 || is_late {
                self.describe_load(events);
                return Err("the card does not start its firmware");
            }
            self.link.pause();
        }
        // Only now the card looks at the list.
        self.received.offer_all();
        self.last_offered = 8;
        self.link.write(FILLED_FREE, self.last_offered);
        self.wait_until(1000, |card, _| card.failure_tables.is_some())
            .inspect_err(|_| self.describe_load(events))?;
        self.link.enable_events();
        Ok(())
    }

    /// Everything that could help to find out why the start did not work.
    fn describe_load(&mut self, events: u32) {
        let state = self.link.while_awake(|link| {
            [registers::INNER_START, registers::INNER_LOAD_STATE].map(|r| link.read_inner(r))
        });
        let [start, state] = state.unwrap_or_default();
        println!(
            "wi-fi: events {events:#x} and {:#x}, control {:#x}, revision {:#x}, load {start:#x} and {state:#x}",
            self.link.read(registers::TRANSFER_EVENTS),
            self.link.read(registers::CONTROL),
            self.link.revision(),
        );
    }

    /// Tells the firmware how to work.
    fn configure(&mut self) -> Result<(), &'static str> {
        const WITH_PROPERTIES: u32 = 1 << 1;
        const LOW_BAND: u32 = 1 << 0;
        const HIGH_BAND: u32 = 1 << 1;

        self.order(messages::CONFIGURE_START, |m| {
            m.u32(WITH_PROPERTIES);
        })?;
        self.order(messages::END_START, |m| {
            m.u32(0);
        })?;
        if !self.is_ready {
            self.wait_until(2000, |card, _| card.is_ready)?;
        }

        self.order(messages::GET_PROPERTIES, |m| {
            m.u32(0);
        })?;
        let bands = self.answer_number(8);
        let depends_on_country = self.answer_number(20) != 0;
        let has_band = move |channel| match messages::is_low_band(channel) {
            true => bands & LOW_BAND != 0,
            false => bands & HIGH_BAND != 0,
        };
        self.read_channels(24, has_band);

        self.order(messages::SET_ANTENNAS, |m| {
            m.u32(messages::ANTENNAS);
        })?;
        self.order(messages::SET_BLUETOOTH, messages::set_bluetooth)?;
        self.order(messages::SET_CHIP, messages::set_chip)?;
        if self.reports_latency {
            self.order(messages::SET_LATENCY, messages::set_latency)?;
        }
        self.order(messages::SET_TEMPERATURES, messages::set_temperatures)?;
        self.order(messages::SET_POWER, messages::set_power)?;
        if depends_on_country {
            self.order(messages::SET_COUNTRY, messages::set_country)?;
            self.read_channels(16, has_band);
        }
        self.order(messages::SET_SEARCH, messages::set_search)?;
        self.order(messages::SET_BEACON_FILTER, messages::set_beacon_filter)?;
        if self.channel_count == 0 {
            return Err("the card has no channels that it may use");
        }
        Ok(())
    }

    /// Finds the channels in an answer. It has their count first, and then flags
    /// for each one.
    fn read_channels(&mut self, offset: usize, has_band: impl Fn(u8) -> bool) {
        const IS_ALLOWED: u32 = 1 << 0;

        // The card knows about more of them, in a band that is not for us.
        let numbers = (1..=14).chain((36..=144).step_by(4));
        let numbers = numbers.chain((149..=181).step_by(4));
        let count = self.answer_number(offset) as usize;
        self.channel_count = 0;
        for (place, number) in numbers.enumerate().take(count) {
            let flags = self.answer_number(offset + 4 + place * 4);
            if flags & IS_ALLOWED != 0 && has_band(number) {
                self.channels[self.channel_count] = number;
                self.channel_count += 1;
            }
        }
    }

    /// Sends a message, and waits for the answer.
    fn order(&mut self, kind: Kind, fill: impl FnOnce(&mut Content)) -> Result<(), &'static str> {
        const PATIENCE: u64 = 1000;
        const HEADER: usize = 8;
        /// Only this one has a version in its header.
        const VERSIONS: [(Kind, u8); 1] = [(messages::SET_RECEIVERS, 2)];

        if let Some(problem) = self.problem {
            return Err(problem);
        }
        let mut content = Content::new();
        fill(&mut content);
        let content = content.as_slice();
        let (group, code) = kind;
        let index = self.commands.next as u8;
        let version = VERSIONS.iter().find(|(known, _)| *known == kind);
        let version = version.map_or(0, |(_, version)| *version);
        self.command
            .write(0, [code, group, index, COMMANDS, 0, 0, 0, version]);
        self.command.write(4, content.len() as u16);
        self.command.write_bytes(HEADER, content);

        let (start, length) = (self.command.address(), HEADER + content.len());
        let first = length.min(FIRST_PART);
        let parts = [(start, first), (start + FIRST_PART as u64, length - first)];
        let count = if length > FIRST_PART { 2 } else { 1 };
        self.commands.add(&parts[..count]);
        self.link.write(FILLED_TO_SEND, self.commands.next as u32);

        let mut was_refused = false;
        let result = self.wait_until(PATIENCE, |card, message| {
            let is_answer = message.answers() == Some(COMMANDS)
                && message.index == index
                && message.kind == kind;
            if is_answer {
                card.answer = [0; ANSWER_CAPACITY];
                card.received.copy(message, 0, &mut card.answer);
                was_refused = message.was_refused();
            }
            is_answer
        });
        match result {
            Ok(()) if was_refused => {
                println!("wi-fi: the card refuses message {group}:{code:#x}");
                Err(self.fail("it refuses to do something"))
            }
            Ok(()) => Ok(()),
            Err(problem) => {
                println!("wi-fi: no answer to message {group}:{code:#x}");
                Err(self.fail(problem))
            }
        }
    }

    fn answer_number(&self, offset: usize) -> u32 {
        let bytes = self.answer.get(offset..offset + 4);
        bytes.map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Gives up on the card. The first problem is the one that counts.
    fn fail(&mut self, problem: &'static str) -> &'static str {
        self.problem.get_or_insert(problem)
    }

    /// Handles messages until one of them, or what it changed, is what we want.
    fn wait_until(
        &mut self,
        milliseconds: u64,
        mut is_done: impl FnMut(&mut Self, &Message) -> bool,
    ) -> Result<(), &'static str> {
        let end = timer::milliseconds() + milliseconds;
        loop {
            let is_late = timer::milliseconds() > end;
            while let Some(message) = self.received.next() {
                if message.kind == messages::RECEIVED {
                    self.keep(&message);
                } else {
                    self.handle(&message);
                }
                // This does not include the message that we still look at.
                self.offer_memory();
                if is_done(self, &message) {
                    return Ok(());
                }
            }
            self.check()?;
            if is_late {
                return Err("it does not answer");
            }
            self.link.pause();
        }
    }

    /// Lets the card use the memory again of what we have read.
    fn offer_memory(&mut self) {
        let offered = self.received.offered();
        if offered != self.last_offered {
            self.last_offered = offered;
            self.link.write(FILLED_FREE, offered);
        }
    }

    /// Finds out if the card still works.
    fn check(&mut self) -> Result<(), &'static str> {
        if let Some(problem) = self.problem {
            return Err(problem);
        }
        let Some(events) = self.link.take_events() else {
            return Err(self.fail("the card is gone"));
        };
        if events & FAILURES != 0 {
            self.describe_failure();
            return Err(self.fail(registers::describe_failure(events)));
        }
        if !self.link.is_radio_allowed() {
            return Err(self.fail("a switch or key of this device turned Wi-Fi off"));
        }
        Ok(())
    }

    /// Prints what the firmware wrote down before it crashed.
    fn describe_failure(&mut self) {
        /// Where the numbers are in the tables of both processors: the kind of
        /// error, three with details, and the last message.
        const PLACES: [[usize; 5]; 2] = [[1, 7, 8, 9, 20], [1, 6, 7, 8, 13]];
        const FIRST_ADDRESS: u32 = 0x40_0000;

        for (address, places) in self.failure_tables.unwrap_or_default().iter().zip(PLACES) {
            let mut table = [0; 21];
            if *address < FIRST_ADDRESS {
                continue;
            }
            let result = self
                .link
                .while_awake(|link| link.read_memory(*address, &mut table));
            let [kind, a, b, c, message] = places.map(|place| table[place]);
            // The first number says whether there is something in the table.
            if result.is_ok() && table[0] != 0 {
                println!(
                    "wi-fi: firmware error {kind:#x}, details {a:#x} {b:#x} {c:#x}, message {message:#x}"
                );
            }
        }
    }

    /// Handles what the card says by itself, except for packets.
    fn handle(&mut self, message: &Message) {
        const IS_FINE: u16 = 0xCAFE;

        let number = |offset| self.received.number(message, offset);
        match message.kind {
            messages::ALIVE if number(0) as u16 == IS_FINE => {
                self.failure_tables = Some([number(20), number(108)]);
            }
            messages::COMPLAINT => println!(
                "wi-fi: the card complains about message {:#x}, error {:#x}, details {:#x}",
                number(4) as u8,
                number(0),
                number(8),
            ),
            messages::READY => self.is_ready = true,
            messages::SEARCH_DONE => self.search = Search::None,
            messages::SEARCH_ROUND_DONE => {
                // The last message about it should come right after this.
                if let Search::Running { until } = &mut self.search {
                    *until = (*until).min(timer::milliseconds() + 500);
                }
            }
            messages::PROTECTION_CHANGED if number(4) == 1 && number(8) == 0 => {
                self.known.protection = false;
            }
            messages::SEND if message.answers() == Some(PACKETS) => {
                /// How many packets this is about, and up to which one the card
                /// does not need them any more.
                const COUNT: usize = 0;
                const DONE: usize = 44;
                let done = number(DONE) as usize;
                if number(COUNT) as u8 == 1 && done < lists::SEND_COUNT {
                    self.first_sending = done;
                }
            }
            _ => {}
        }
    }
}
