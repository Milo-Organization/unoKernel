//! Sound cards that follow the High Definition Audio standard. Nearly every PC
//! since 2005 has one.
//!
//! The controller moves the data, and is the same everywhere. Behind it are one
//! or more codecs, which turn numbers into sound. Those are all different, but
//! describe themselves as a graph: outputs, converters, and what is in between.
//! The driver looks for ways through it from every speaker back to a converter.

use super::{Driver, PAGES};
use crate::drivers::pci::{Device, Kind, Registers, SharedPage};
use crate::memory::frames::FRAME_SIZE;
use crate::process::task;
use crate::util::text::Text;
use core::fmt::Write;

pub const KINDS: [Kind; 2] = [[0x04, 0x03, 0x00], [0x04, 0x03, 0x80]];

// Registers of the controller. Some have only 8 or 16 bits.
const ABILITIES: u64 = 0x00;
const CONTROL: u64 = 0x08;
const CODECS: u64 = 0x0E;
const INTERRUPTS: u64 = 0x20;
const COMMANDS: u64 = 0x40;
const COMMANDS_END: u64 = 0x48;
const COMMANDS_START: u64 = 0x4A;
const COMMANDS_CONTROL: u64 = 0x4C;
const COMMANDS_SIZE: u64 = 0x4E;
const ANSWERS: u64 = 0x50;
const ANSWERS_END: u64 = 0x58;
const ANSWERS_LIMIT: u64 = 0x5A;
const ANSWERS_CONTROL: u64 = 0x5C;
const ANSWERS_STATE: u64 = 0x5D;
const ANSWERS_SIZE: u64 = 0x5E;
const STREAMS: u64 = 0x80;
const STREAM_SIZE: u64 = 0x20;

// Registers of a stream.
const STREAM_CONTROL: u64 = 0x00;
const STREAM_POSITION: u64 = 0x04;
const STREAM_LENGTH: u64 = 0x08;
const STREAM_LAST: u64 = 0x0C;
const STREAM_FORMAT: u64 = 0x12;
const STREAM_LIST: u64 = 0x18;

const STREAM_RESET: u32 = 1 << 0;
const STREAM_RUN: u32 = 1 << 1;
/// The stream's name for the codecs. Zero would mean that it is not used.
const STREAM_NUMBER: u32 = 1;

/// 48000 samples per second, with 16 bits for each of two speakers.
const FORMAT: u16 = 0x0011;

/// Where the answers are in the page that starts with the commands.
const ANSWERS_OFFSET: usize = 2048;

// Commands for a codec. The first ones have room for 16 bits of data.
const SET_FORMAT: u32 = 0x2_0000;
const SET_LOUDNESS: u32 = 0x3_0000;
const GET_PROPERTY: u32 = 0xF_0000;
const SELECT_INPUT: u32 = 0x7_0100;
const GET_CONNECTIONS: u32 = 0xF_0200;
const SET_POWER: u32 = 0x7_0500;
const SET_STREAM: u32 = 0x7_0600;
const SET_PIN: u32 = 0x7_0700;
const GET_SENSE: u32 = 0xF_0900;
const SET_AMPLIFIER: u32 = 0x7_0C00;
const GET_WIRING: u32 = 0xF_1C00;

// Properties of a node.
const MAKER: u32 = 0x00;
const CHILDREN: u32 = 0x04;
const GROUP_KIND: u32 = 0x05;
const NODE_ABILITIES: u32 = 0x09;
const PIN_ABILITIES: u32 = 0x0C;
const CONNECTION_COUNT: u32 = 0x0E;
const LOUDNESS_RANGE: u32 = 0x12;

// Kinds of nodes.
const CONVERTER: u32 = 0;
const MIXER: u32 = 2;
const SELECTOR: u32 = 3;
const PIN: u32 = 4;

/// The longest way from a speaker to a converter.
const MAX_STEPS: usize = 8;
const MAX_OUTPUTS: usize = 8;

/// A way through the codec: the nodes, and which input of each leads to the
/// next one.
#[derive(Clone, Copy, Default)]
struct Path {
    nodes: [(u8, u8); MAX_STEPS],
    length: usize,
}

#[derive(Clone, Copy)]
struct Output {
    path: Path,
    is_headphone: bool,
    /// It notices when something is plugged in.
    has_sense: bool,
    has_amplifier: bool,
}

pub struct Card {
    registers: Registers,
    stream: Registers,
    commands: SharedPage,
    /// How many commands and answers there is room for.
    command_count: u16,
    answer_count: u16,
    next_answer: u16,
    stream_list: SharedPage,
    codec: u32,
    outputs: [Option<Output>; MAX_OUTPUTS],
    maker: u32,
}

impl Card {
    /// # Safety
    /// No other driver may use this device.
    pub unsafe fn open(device: &Device) -> Result<Self, &'static str> {
        const ON: u32 = 1 << 0;
        const RUN: u8 = 1 << 1;
        const LONG_ADDRESSES: u16 = 1 << 0;

        // SAFETY: the caller promises that the device is ours, and everything
        // written here follows the standard.
        unsafe {
            let registers = device.open(0)?;
            let wait = |offset: u64, bits: u32, value: u32| {
                task::poll_for(200, || registers.read(offset) & bits == value)
            };
            registers.write(CONTROL, registers.read(CONTROL) & !ON);
            if !wait(CONTROL, ON, 0) {
                return Err("the sound card does not stop");
            }
            task::sleep(10);
            registers.write(CONTROL, ON);
            if !wait(CONTROL, ON, ON) {
                return Err("the sound card does not start");
            }
            // The codecs need a moment to say that they are there.
            task::sleep(20);
            registers.write(INTERRUPTS, 0);

            let abilities: u16 = registers.read_part(ABILITIES);
            let is_long = abilities & LONG_ADDRESSES != 0;
            let (inputs, outputs) = (abilities >> 8 & 0xF, abilities >> 12);
            if outputs == 0 {
                return Err("the sound card has no outputs");
            }
            let stream = registers
                .after(STREAMS + u64::from(inputs) * STREAM_SIZE)
                .ok_or("its registers make no sense")?;

            let commands = SharedPage::new(is_long)?;
            registers.write_part(COMMANDS_CONTROL, 0u8);
            registers.write_part(ANSWERS_CONTROL, 0u8);
            let command_count = choose_size(&registers, COMMANDS_SIZE);
            let answer_count = choose_size(&registers, ANSWERS_SIZE);
            registers.write_long(COMMANDS, commands.address());
            registers.write_long(ANSWERS, commands.address() + ANSWERS_OFFSET as u64);
            const START_OVER: u16 = 1 << 15;
            let start = || registers.read_part::<u16>(COMMANDS_START) & START_OVER;
            registers.write_part(COMMANDS_START, START_OVER);
            task::poll_for(20, || start() != 0);
            registers.write_part(COMMANDS_START, 0u16);
            task::poll_for(20, || start() == 0);
            registers.write_part(COMMANDS_END, 0u16);
            registers.write_part(ANSWERS_END, START_OVER);
            registers.write_part(ANSWERS_LIMIT, 1u16);
            registers.write_part(COMMANDS_CONTROL, RUN);
            // The lowest bit makes it note every answer.
            registers.write_part(ANSWERS_CONTROL, RUN | 1);

            let mut card = Self {
                stream,
                commands,
                command_count,
                answer_count,
                next_answer: 0,
                stream_list: SharedPage::new(is_long)?,
                codec: 0,
                outputs: [None; MAX_OUTPUTS],
                maker: 0,
                registers,
            };
            let codecs: u16 = registers.read_part(CODECS);
            for codec in (0..15).filter(|codec| codecs >> codec & 1 != 0) {
                card.codec = codec;
                if card.find_outputs().is_some() {
                    return Ok(card);
                }
            }
        }
        Err("the sound card has no speakers or headphones")
    }

    pub fn long_addresses(&self) -> bool {
        self.registers.read_part::<u16>(ABILITIES) & 1 != 0
    }

    /// Tells the card where the sound will be.
    ///
    /// # Safety
    /// The pages must stay for as long as the card is running.
    pub unsafe fn set_ring(&mut self, ring: &[SharedPage; PAGES]) {
        for (i, page) in ring.iter().enumerate() {
            self.stream_list.write(i * 16, page.address());
            self.stream_list.write(i * 16 + 8, [FRAME_SIZE as u32, 0]);
        }
    }

    /// Sends a command to a node, and returns the answer.
    fn ask(&mut self, node: u8, command: u32) -> Option<u32> {
        const FROM_NODE_ITSELF: u32 = 1 << 4;

        let message = self.codec << 28 | u32::from(node) << 20 | command;
        let place = self.registers.read_part::<u16>(COMMANDS_END) + 1;
        let place = place % self.command_count;
        self.commands.write(usize::from(place) * 4, message);
        // SAFETY: the command is complete.
        unsafe { self.registers.write_part(COMMANDS_END, place) };
        loop {
            let end = || self.registers.read_part::<u16>(ANSWERS_END);
            if !task::poll_for(50, || end() != self.next_answer) {
                return None;
            }
            self.next_answer = (self.next_answer + 1) % self.answer_count;
            let offset = ANSWERS_OFFSET + usize::from(self.next_answer) * 8;
            let [answer, more]: [u32; 2] = self.commands.read(offset);
            // SAFETY: this only forgets that there was an answer.
            unsafe { self.registers.write_part(ANSWERS_STATE, 0b101u8) };
            if more & FROM_NODE_ITSELF == 0 {
                return Some(answer);
            }
        }
    }

    fn property(&mut self, node: u8, property: u32) -> Option<u32> {
        self.ask(node, GET_PROPERTY | property)
    }

    /// The first node that belongs to this one, and how many there are.
    fn children(&mut self, node: u8) -> Option<core::ops::Range<u8>> {
        let answer = self.property(node, CHILDREN)?;
        let (first, count) = ((answer >> 16) as u8, answer as u8);
        Some(first..first.saturating_add(count))
    }

    /// Finds everything that can make sound, and turns the way there on.
    fn find_outputs(&mut self) -> Option<()> {
        const AUDIO: u32 = 1;
        // What a pin leads to.
        const HEADPHONE: u32 = 2;
        const UNCONNECTED: u32 = 1;

        const CAN_SENSE: u32 = 1 << 2;
        const CAN_OUTPUT: u32 = 1 << 4;
        const HAS_AMPLIFIER: u32 = 1 << 16;
        const IS_DIGITAL: u32 = 1 << 9;

        self.maker = self.property(0, MAKER)?;
        let mut groups = self.children(0)?;
        let group = groups.find(|&node| {
            self.property(node, GROUP_KIND)
                .is_some_and(|kind| kind & 0xFF == AUDIO)
        })?;
        self.ask(group, SET_POWER)?;
        task::sleep(10);

        let mut count = 0;
        for node in self.children(group)? {
            let abilities = self.property(node, NODE_ABILITIES)?;
            if abilities >> 20 & 0xF != PIN || abilities & IS_DIGITAL != 0 || count == MAX_OUTPUTS {
                continue;
            }
            let pin = self.property(node, PIN_ABILITIES)?;
            let wiring = self.ask(node, GET_WIRING)?;
            // Zero is a socket for speakers, one is built in.
            let kind = wiring >> 20 & 0xF;
            if pin & CAN_OUTPUT == 0 || kind > HEADPHONE || wiring >> 30 == UNCONNECTED {
                continue;
            }
            let mut path = Path::default();
            if self.find_path(node, &mut path) {
                self.outputs[count] = Some(Output {
                    path,
                    is_headphone: kind == HEADPHONE,
                    has_sense: pin & CAN_SENSE != 0,
                    has_amplifier: pin & HAS_AMPLIFIER != 0,
                });
                count += 1;
            }
        }
        for output in self.outputs.into_iter().flatten() {
            self.open_path(group, &output)?;
        }
        (count > 0).then_some(())
    }

    /// Looks for a converter behind a node.
    fn find_path(&mut self, node: u8, path: &mut Path) -> bool {
        const IS_DIGITAL: u32 = 1 << 9;

        let place = path.length;
        if place == MAX_STEPS {
            return false;
        }
        let Some(abilities) = self.property(node, NODE_ABILITIES) else {
            return false;
        };
        path.nodes[place] = (node, 0);
        path.length += 1;
        match abilities >> 20 & 0xF {
            CONVERTER if abilities & IS_DIGITAL == 0 => return true,
            PIN if place > 0 => {}
            MIXER | SELECTOR | PIN => {
                let (inputs, count) = self.connections(node);
                for (i, &input) in inputs[..count].iter().enumerate() {
                    path.nodes[place].1 = i as u8;
                    if self.find_path(input, path) {
                        return true;
                    }
                }
            }
            _ => {}
        }
        path.length = place;
        false
    }

    /// Lists the nodes that a node can get its sound from.
    fn connections(&mut self, node: u8) -> ([u8; 32], usize) {
        const HAS_LONG_NUMBERS: u32 = 1 << 7;

        let (mut list, mut count) = ([0; 32], 0);
        let mut add = |node: u32| {
            if let (Some(place), Ok(node)) = (list.get_mut(count), u8::try_from(node)) {
                *place = node;
                count += 1;
            }
        };
        let info = self.property(node, CONNECTION_COUNT).unwrap_or(0);
        let (step, bits) = match info & HAS_LONG_NUMBERS {
            0 => (4, 8),
            _ => (2, 16),
        };
        let mut last = 0;
        for i in 0..info & 0x7F {
            let Some(answer) = self.ask(node, GET_CONNECTIONS | (i / step * step)) else {
                break;
            };
            let entry = answer >> (i % step * bits) & ((1 << bits) - 1);
            // The top bit means everything from the last one up to this one.
            let is_range = entry >> (bits - 1) != 0;
            let node = entry & ((1 << (bits - 1)) - 1);
            if is_range && last > 0 {
                (last + 1..=node).for_each(&mut add);
            } else {
                add(node);
            }
            last = node;
        }
        (list, count)
    }

    /// Turns on everything between a speaker and its converter.
    fn open_path(&mut self, group: u8, output: &Output) -> Option<()> {
        const OUTPUT: u32 = 1 << 15 | 0b11 << 12;
        const INPUT: u32 = 1 << 14 | 0b11 << 12;
        const HAS_INPUT_LOUDNESS: u32 = 1 << 1;
        const HAS_OUTPUT_LOUDNESS: u32 = 1 << 2;
        const HAS_OWN_RANGE: u32 = 1 << 3;

        let Path { nodes, length } = output.path;
        for &(node, input) in &nodes[..length] {
            let abilities = self.property(node, NODE_ABILITIES)?;
            let kind = abilities >> 20 & 0xF;
            self.ask(node, SET_POWER)?;
            if abilities & HAS_OUTPUT_LOUDNESS != 0 {
                let owner = if abilities & HAS_OWN_RANGE != 0 {
                    node
                } else {
                    group
                };
                // The step that neither adds nor takes away anything.
                let neutral = self.property(owner, LOUDNESS_RANGE)? & 0x7F;
                self.ask(node, SET_LOUDNESS | OUTPUT | neutral)?;
            }
            if abilities & HAS_INPUT_LOUDNESS != 0 && kind != CONVERTER {
                let range = self.property(node, 0x0D)? & 0x7F;
                self.ask(node, SET_LOUDNESS | INPUT | u32::from(input) << 8 | range)?;
            }
            match kind {
                CONVERTER => {
                    self.ask(node, SET_FORMAT | u32::from(FORMAT))?;
                    self.ask(node, SET_STREAM | STREAM_NUMBER << 4)?;
                }
                PIN | SELECTOR => {
                    self.ask(node, SELECT_INPUT | u32::from(input))?;
                }
                _ => {}
            }
        }
        if output.has_amplifier {
            self.ask(nodes[0].0, SET_AMPLIFIER | 0b10)?;
        }
        Some(())
    }

    /// Uses the headphones if there are any, and all other outputs otherwise.
    fn choose_outputs(&mut self) {
        const ON: u32 = 1 << 6;
        const FOR_HEADPHONES: u32 = 1 << 7;
        const IS_PLUGGED_IN: u32 = 1 << 31;

        let outputs = self.outputs;
        let mut plugged_in = outputs.iter().flatten().filter(|output| {
            let node = output.path.nodes[0].0;
            output.is_headphone
                && output.has_sense
                && self
                    .ask(node, GET_SENSE)
                    .is_some_and(|sense| sense & IS_PLUGGED_IN != 0)
        });
        let has_headphones = plugged_in.next().is_some();
        for output in outputs.iter().flatten() {
            let setting = match (output.is_headphone, has_headphones) {
                (true, _) => ON | FOR_HEADPHONES,
                (false, false) => ON,
                (false, true) => 0,
            };
            self.ask(output.path.nodes[0].0, SET_PIN | setting);
        }
    }
}

/// Picks the largest size that the card supports for commands or answers, and
/// returns how many fit.
///
/// # Safety
/// The offset must be the one of a size, and nothing may be running.
unsafe fn choose_size(registers: &Registers, offset: u64) -> u16 {
    let sizes: u8 = registers.read_part(offset);
    let (code, count) = match sizes >> 4 {
        sizes if sizes & 0b100 != 0 => (2, 256),
        sizes if sizes & 0b010 != 0 => (1, 16),
        _ => (0, 2),
    };
    // SAFETY: the caller promises that this is right.
    unsafe { registers.write_part(offset, sizes & !0b11 | code) };
    count
}

impl Driver for Card {
    fn name(&self) -> Text {
        let outputs = self.outputs.iter().flatten().count();
        let (maker, model) = (self.maker >> 16, self.maker & 0xFFFF);
        let mut text = Text::EMPTY;
        let _ = write!(text, "HD Audio {maker:04x}:{model:04x}, outputs: {outputs}");
        text
    }

    fn start(&mut self) -> Result<(), &'static str> {
        self.stop();
        self.choose_outputs();
        let stream = self.stream;
        let is_reset = || stream.read(STREAM_CONTROL) & STREAM_RESET != 0;
        // SAFETY: the list is complete, and leads to the ring.
        unsafe {
            stream.write(STREAM_CONTROL, STREAM_RESET);
            if !task::poll_for(50, is_reset) {
                return Err("the sound card does not react");
            }
            stream.write(STREAM_CONTROL, 0);
            if !task::poll_for(50, || !is_reset()) {
                return Err("the sound card does not react");
            }
            stream.write(STREAM_LENGTH, (PAGES as u64 * FRAME_SIZE) as u32);
            stream.write_part(STREAM_LAST, PAGES as u16 - 1);
            stream.write_part(STREAM_FORMAT, FORMAT);
            stream.write_long(STREAM_LIST, self.stream_list.address());
            stream.write(STREAM_CONTROL, STREAM_NUMBER << 20);
            stream.write(STREAM_CONTROL, STREAM_NUMBER << 20 | STREAM_RUN);
        }
        Ok(())
    }

    fn stop(&mut self) {
        // SAFETY: this only makes it stop reading.
        unsafe {
            let control = self.stream.read(STREAM_CONTROL) & 0xFF_FFFF;
            self.stream.write(STREAM_CONTROL, control & !STREAM_RUN);
        }
        task::poll_for(50, || self.stream.read(STREAM_CONTROL) & STREAM_RUN == 0);
    }

    fn position(&self) -> usize {
        self.stream.read(STREAM_POSITION) as usize
    }
}
