//! What to tell the card, and how that is laid out. Numbers have the smallest
//! byte first. The size of every message has to be exactly right, or else the
//! firmware of the card gives up.

use crate::drivers::network::{HardwareAddress, Target};

/// A group of messages, and the number of one in it.
pub type Kind = (u8, u8);

/// Old messages have no group in what the card sends, and this one in what it
/// gets.
pub const GENERAL: u8 = 1;
const SYSTEM: u8 = 2;
const MAC: u8 = 3;
const PHYSICAL: u8 = 4;
const PATH: u8 = 5;
const REGULATORY: u8 = 12;

// What the card sends by itself.
pub const ALIVE: Kind = (GENERAL, 0x01);
pub const COMPLAINT: Kind = (GENERAL, 0x02);
pub const READY: Kind = (GENERAL, 0x04);
pub const SEARCH_DONE: Kind = (GENERAL, 0x0F);
pub const SEARCH_ROUND_DONE: Kind = (GENERAL, 0xB5);
pub const RECEIVED: Kind = (GENERAL, 0xC1);
pub const PROTECTION_CHANGED: Kind = (MAC, 0xFB);

// What it has to do.
pub const CONFIGURE_START: Kind = (SYSTEM, 0x03);
pub const END_START: Kind = (REGULATORY, 0x00);
pub const GET_PROPERTIES: Kind = (REGULATORY, 0x02);
pub const SET_ANTENNAS: Kind = (GENERAL, 0x98);
pub const SET_BLUETOOTH: Kind = (GENERAL, 0x9B);
pub const SET_CHIP: Kind = (SYSTEM, 0x01);
pub const SET_LATENCY: Kind = (GENERAL, 0xEE);
pub const SET_TEMPERATURES: Kind = (PHYSICAL, 0x04);
pub const SET_POWER: Kind = (GENERAL, 0x77);
pub const SET_COUNTRY: Kind = (GENERAL, 0xC8);
pub const SET_SEARCH: Kind = (GENERAL, 0x0C);
pub const SET_BEACON_FILTER: Kind = (GENERAL, 0xD2);
pub const SEARCH: Kind = (GENERAL, 0x0D);
pub const END_SEARCH: Kind = (GENERAL, 0x0E);
pub const CHANGE_CHANNEL: Kind = (GENERAL, 0x08);
pub const SET_RECEIVERS: Kind = (PATH, 0x08);
pub const CHANGE_MAC: Kind = (GENERAL, 0x28);
pub const CHANGE_BINDING: Kind = (GENERAL, 0x2B);
pub const CHANGE_STATION: Kind = (GENERAL, 0x18);
pub const REMOVE_STATION: Kind = (GENERAL, 0x19);
pub const CHANGE_QUEUE: Kind = (PATH, 0x17);
pub const PROTECT: Kind = (MAC, 0x05);
pub const SET_FIFO: Kind = (GENERAL, 0xD1);
pub const SET_GROUP_FILTER: Kind = (GENERAL, 0xD0);
pub const SET_MAC_POWER: Kind = (GENERAL, 0xA9);
pub const SET_RATES: Kind = (PATH, 0x0F);
pub const FLUSH: Kind = (GENERAL, 0x1E);
pub const SEND: Kind = (GENERAL, 0x1C);

/// Both antennas. Every AX200 has two.
pub const ANTENNAS: u32 = 0b11;

/// Every rate, as one bit each: 1, 2, 5.5 and 11 megabits per second first,
/// which are only for the lower band, and then those from 6 to 54.
const ALL_RATES: u16 = 0xFFF;
const OLD_RATES: u16 = 0x00F;

const CAPACITY: usize = 2048;

/// A message that is being put together.
pub struct Content {
    bytes: [u8; CAPACITY],
    length: usize,
}

impl Content {
    pub const fn new() -> Self {
        Self {
            bytes: [0; CAPACITY],
            length: 0,
        }
    }

    pub fn add(&mut self, data: &[u8]) -> &mut Self {
        self.bytes[self.length..][..data.len()].copy_from_slice(data);
        self.length += data.len();
        self
    }

    pub fn u8(&mut self, value: u8) -> &mut Self {
        self.add(&[value])
    }

    pub fn u16(&mut self, value: u16) -> &mut Self {
        self.add(&value.to_le_bytes())
    }

    pub fn u32(&mut self, value: u32) -> &mut Self {
        self.add(&value.to_le_bytes())
    }

    pub fn u64(&mut self, value: u64) -> &mut Self {
        self.add(&value.to_le_bytes())
    }

    /// Leaves some bytes at zero.
    pub fn skip(&mut self, count: usize) -> &mut Self {
        self.length += count;
        assert!(self.length <= CAPACITY);
        self
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.bytes[..self.length]
    }
}

/// What to do with something that the card keeps track of. We only ever have
/// one of each, with the number zero.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Action {
    Add = 1,
    Modify = 2,
    Remove = 3,
}

fn change(message: &mut Content, action: Action) -> &mut Content {
    message.u32(0).u32(action as u32)
}

pub fn set_bluetooth(message: &mut Content) {
    const WIFI_FIRST: u32 = 3;
    message.u32(WIFI_FIRST).u32(0);
}

pub fn set_chip(message: &mut Content) {
    const IS_ITS_OWN_CHIP: u32 = 1 << 0;
    message.u32(IS_ITS_OWN_CHIP).u32(0);
}

pub fn set_latency(message: &mut Content) {
    const IS_ALLOWED: u32 = 1 << 0;
    message.u32(IS_ALLOWED).skip(28);
}

/// Without any, the card takes care of not getting too hot by itself.
pub fn set_temperatures(message: &mut Content) {
    message.u32(0).skip(16);
}

/// No power saving, which would make it harder to find mistakes.
pub fn set_power(message: &mut Content) {
    message.u32(0);
}

/// Lets the card find out in which country it is.
pub fn set_country(message: &mut Content) {
    const UNKNOWN: u16 = u16::from_be_bytes(*b"ZZ");
    const FROM_CARD: u8 = 0x10;
    message.u16(UNKNOWN).u8(FROM_CARD).skip(1 + 4 + 20);
}

pub fn set_search(message: &mut Content) {
    message.skip(4).u32(ANTENNAS).u32(ANTENNAS);
}

/// We want to see every beacon.
pub fn set_beacon_filter(message: &mut Content) {
    message.skip(60);
}

pub fn is_low_band(channel: u8) -> bool {
    channel <= 14
}

fn band(channel: u8) -> u8 {
    u8::from(is_low_band(channel))
}

/// How many channels a search can have.
pub const MAX_CHANNELS: usize = 67;

/// Listens on all channels for a bit longer than access points take to send the
/// next beacon.
pub fn search(message: &mut Content, own: HardwareAddress, channels: &[u8]) {
    const HIGH_PRIORITY: u32 = 6;
    const REPORT_ALL: u16 = 1 << 1;
    const REPORT_END: u16 = 1 << 2;
    const ADAPT_TIME: u16 = 1 << 7;
    const ONLY_LISTEN: u16 = 1 << 11;
    /// In units of 1024 microseconds.
    const TIME: u8 = 110;
    const TIME_IF_ASKING: u8 = 10;
    const KEEP_ORDER: u8 = 1 << 5;
    const ASK: [u8; 4] = [0x40, 0, 0, 0];
    const ASK_HEADER: usize = 26;
    /// The rates that we know, and the channel, which the card fills in.
    const ASK_LOW: [u8; 19] = [
        1, 8, 0x82, 0x84, 0x8B, 0x96, 12, 18, 24, 36, 50, 4, 48, 72, 96, 108, 3, 1, 0,
    ];
    const ASK_HIGH: [u8; 10] = [1, 8, 0x8C, 18, 0x98, 36, 0xB0, 72, 96, 108];
    const QUESTION_CAPACITY: usize = 512;

    assert!(channels.len() <= MAX_CHANNELS);
    message
        .u32(0)
        .u32(HIGH_PRIORITY)
        // General things.
        .u16(REPORT_ALL | REPORT_END | ADAPT_TIME | ONLY_LISTEN)
        .skip(2)
        .add(&[TIME_IF_ASKING; 2])
        // How many access points to expect: in each band, and where most are.
        .add(&[2, 8, 10, 0])
        .u16(300)
        .skip(16)
        .u32(HIGH_PRIORITY)
        .add(&[TIME; 2])
        .skip(2)
        // The channels.
        .add(&[KEEP_ORDER, channels.len() as u8, 10, 2]);
    for &channel in channels {
        message.u32(0).add(&[channel, band(channel), 1, 0]);
    }
    message
        .skip((MAX_CHANNELS - channels.len()) * 8)
        // Search once.
        .add(&[0, 0, 1, 0])
        .skip(8);

    // A question that the card could send. It never does, because it only
    // listens, but it wants to have one anyway.
    let (low, high) = (ASK_LOW.len(), ASK_HIGH.len());
    let places = [
        (0, ASK_HEADER),
        (ASK_HEADER, low),
        (ASK_HEADER + low, high),
        (0, 0), // for a third band
        (ASK_HEADER + low + high, 0),
    ];
    for (offset, length) in places {
        message.u16(offset as u16).u16(length as u16);
    }
    message
        .add(&ASK)
        .add(&[0xFF; 6])
        .add(&own)
        .add(&[0xFF; 6])
        .skip(2)
        .add(&[0, 0]) // no name
        .add(&ASK_LOW)
        .add(&ASK_HIGH)
        .skip(QUESTION_CAPACITY - ASK_HEADER - low - high)
        // No names to ask for.
        .skip(4 + 20 * 34 + 8 * 4 + 16 * 6);
}

/// 20 megahertz wide, which every access point can do.
pub fn change_channel(message: &mut Content, action: Action, channel: u8) {
    change(message, action)
        .u32(channel.into())
        .add(&[band(channel), 0, 0, 0])
        .skip(16);
}

pub fn set_receivers(message: &mut Content) {
    const ONE_AT_ONCE: u32 = 1 << 10 | 1 << 12;
    message
        .u32(0)
        .u32(ANTENNAS << 1 | ONE_AT_ONCE)
        .skip(4 + 16 + 4);
}

/// What a beacon says about time. Some devices sleep, and wake up together for
/// every few of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timing {
    /// When the beacon came, on the clock of the card.
    pub received: u32,
    /// The same on the clock of the access point.
    pub time: u64,
    /// The number of beacons until all wake up, and how many are in between.
    pub count: u8,
    pub period: u8,
}

/// Which network we are in, and the number that it gave us. Without `joined`,
/// we only want to join.
pub fn change_mac(
    message: &mut Content,
    action: Action,
    own: HardwareAddress,
    target: &Target,
    joined: Option<(u16, Timing)>,
) {
    const STATION: u32 = 5;
    const OLD_RATES: u32 = 0xF;
    /// 6, 12 and 24 megabits per second.
    const NEW_RATES: u32 = 0b1_0101;
    const SHORT_START: u32 = 1 << 5;
    const SHORT_SLOT: u32 = 1 << 4;
    const RECEIVE_GROUPS: u32 = 1 << 2;
    const RECEIVE_BEACONS: u32 = 1 << 6;
    /// For background, normal, video and voice: how long to wait, and how long
    /// to send at once.
    const PRIORITIES: [(u16, u16, u8, u16); 4] = [
        (15, 1023, 7, 0),
        (15, 1023, 3, 0),
        (7, 15, 2, 94 * 32),
        (3, 7, 2, 47 * 32),
    ];
    const MICROSECONDS: u32 = 1024;
    const LAST_PART: usize = 48;

    change(message, action);
    if action == Action::Remove {
        message.skip(148 - 8);
        return;
    }
    let is_low = is_low_band(target.channel);
    message
        .u32(STATION)
        .u32(0)
        .add(&own)
        .skip(2)
        .add(&target.address)
        .skip(2)
        .u32(if is_low { OLD_RATES } else { 0 })
        .u32(NEW_RATES)
        .u32(0)
        .u32(if is_low { SHORT_START } else { 0 })
        .u32(SHORT_SLOT)
        // The card sends those of our own access point anyway. Those of others
        // do no harm, and this way we notice if ours changes.
        .u32(RECEIVE_GROUPS | RECEIVE_BEACONS)
        .u32(0);
    // The card has queues for these. The first one is for messages to it.
    message.skip(8);
    for (queue, (least, most, gap, time)) in (1..).zip(PRIORITIES) {
        message
            .u16(least)
            .u16(most)
            .add(&[gap, 1 << queue])
            .u16(time);
    }

    let start = message.length;
    let interval = u32::from(target.interval);
    let (number, timing) = joined.unzip();
    let offset = timing.map_or(0, |t| u32::from(t.count) * interval * MICROSECONDS);
    let period = timing.map_or(1, |t| u32::from(t.period.max(1)));
    let received = timing.map_or(0, |t| t.received);
    message
        .u32(joined.is_some().into())
        .u32(received.wrapping_add(offset))
        .u64(timing.map_or(0, |t| t.time.wrapping_add(offset.into())))
        .u32(interval)
        .u32(0)
        .u32(interval * period)
        .u32(0)
        .u32(10) // how often we listen
        .u32(number.unwrap_or(0).into())
        .u32(received);
    let used = message.length - start;
    message.skip(LAST_PART - used);
}

/// Connects the channel with the network.
pub fn change_binding(message: &mut Content, action: Action) {
    const NOTHING: u32 = u32::MAX;
    change(message, action)
        .u32(0)
        .u32(NOTHING)
        .u32(NOTHING)
        .skip(8);
}

/// What to do with the access point, which is a station as well for the card.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StationChange {
    Add(HardwareAddress),
    Update,
    /// Starts or ends throwing away everything that is for it.
    Drain(bool),
}

pub fn change_station(message: &mut Content, what: StationChange) {
    const WIDTH_AND_STREAMS: u32 = 0b1111 << 26;
    const DRAIN: u32 = 1 << 12;

    let address = match what {
        StationChange::Add(address) => address,
        _ => [0; 6],
    };
    let (flags, mask) = match what {
        StationChange::Drain(is_on) => (if is_on { DRAIN } else { 0 }, DRAIN),
        _ => (0, WIDTH_AND_STREAMS),
    };
    let is_new = matches!(what, StationChange::Add(_));
    message
        .u8((!is_new).into())
        .skip(3 + 4)
        .add(&address)
        .skip(2 + 4)
        .u32(flags)
        .u32(mask)
        .skip(20);
}

/// The queue for everything without a priority.
const QUEUE_PRIORITY: u8 = 15;

pub fn add_queue(message: &mut Content, counts: u64, list: u64) {
    /// 256 entries.
    const SIZE: u32 = 5;
    message
        .u32(0)
        .u32(1 << 0) // for the first station
        .add(&[QUEUE_PRIORITY, 0, 0, 0])
        .u32(0)
        .u32(SIZE)
        .u64(counts)
        .u64(list);
}

pub fn remove_queue(message: &mut Content) {
    message
        .u32(1)
        .u32(1 << 0)
        .u32(QUEUE_PRIORITY.into())
        .skip(24);
}

/// Keeps the card on the channel while we join, for some beacons.
pub fn protect(message: &mut Content, action: Action, interval: u16) {
    let time = match action {
        Action::Remove => 0,
        _ => u32::from(interval.max(100)) * 9,
    };
    change(message, action).u32(0).u32(time).skip(8);
}

/// How long packets may wait inside of the card, in microseconds.
pub fn set_fifo(message: &mut Content, is_joined: bool) {
    const LONG: u32 = 1_000_000;
    let (state, mark) = if is_joined { (1, 4096) } else { (3, 8192) };
    let times = if is_joined {
        [
            [2016, 320],
            [2016, 320],
            [10016, 2016],
            [2016, 320],
            [2016, 320],
        ]
    } else {
        [[400, 160]; 5]
    };
    message.u32(state).u32(4096).u32(mark);
    for time in [LONG; 10].iter().chain(times.as_flattened()) {
        message.u32(*time);
    }
}

/// Lets through what is for a group of devices.
pub fn set_group_filter(message: &mut Content, address: HardwareAddress) {
    message.add(&[1, 0, 0, 1]).add(&address).skip(2);
}

/// Lets the card say something from time to time, so that the access point does
/// not forget us.
pub fn set_mac_power(message: &mut Content, interval: u16, period: u8) {
    let beacons = u32::from(interval) * u32::from(period.max(1)) * 3;
    let seconds = beacons.div_ceil(1000).max(25);
    message.u32(0).u16(0).u16(seconds as u16).skip(32);
}

/// Which rates the card can choose from, for packets with data.
pub fn set_rates(message: &mut Content, channel: u8) {
    const FIRST_ANTENNA: u8 = 1 << 0;
    const LONGEST: u16 = 2312;
    let rates = if is_low_band(channel) {
        ALL_RATES
    } else {
        ALL_RATES & !OLD_RATES
    };
    message
        .skip(4)
        .add(&[0, 0, FIRST_ANTENNA, 0])
        .u16(0)
        .u16(rates)
        .skip(12)
        .u16(LONGEST)
        .u16(0);
}

/// Throws away everything that is waiting.
pub fn flush(message: &mut Content) {
    message.u32(0).u16(u16::MAX).u16(0);
}

/// How long the message in front of a packet is.
pub const SEND_SIZE: usize = 20;

/// Comes in front of a packet that the card should send. The card chooses the
/// rate if it is not `slow`.
pub fn send(message: &mut Content, length: usize, header: usize, channel: u8, slow: bool) {
    const FIXED_RATE: u32 = 1 << 0;
    const IS_ENCRYPTED_ALREADY: u32 = 1 << 1;
    const HAS_PADDING: u16 = 1 << 13;
    const FIRST_ANTENNA: u32 = 1 << 14;
    /// The slowest one of the newer rates. That of the older ones is zero.
    const NEW_RATE: u32 = 1 << 8;

    let padding = if header.is_multiple_of(4) {
        0
    } else {
        HAS_PADDING
    };
    let rate = match (slow, is_low_band(channel)) {
        (false, _) => 0,
        (true, true) => FIRST_ANTENNA,
        (true, false) => FIRST_ANTENNA | NEW_RATE,
    };
    message
        .u16(length as u16)
        .u16(((header / 2) as u16 * 256) | padding)
        .u32(IS_ENCRYPTED_ALREADY | if slow { FIXED_RATE } else { 0 })
        .skip(8)
        .u32(rate);
}

/// How long each of these has to be.
pub const SIZES: [(Kind, usize); 27] = [
    (CONFIGURE_START, 4),
    (END_START, 4),
    (GET_PROPERTIES, 4),
    (SET_ANTENNAS, 4),
    (SET_BLUETOOTH, 8),
    (SET_CHIP, 8),
    (SET_LATENCY, 32),
    (SET_TEMPERATURES, 20),
    (SET_POWER, 4),
    (SET_COUNTRY, 28),
    (SET_SEARCH, 12),
    (SET_BEACON_FILTER, 60),
    (SEARCH, 1940),
    (END_SEARCH, 8),
    (CHANGE_CHANNEL, 32),
    (SET_RECEIVERS, 32),
    (CHANGE_MAC, 148),
    (CHANGE_BINDING, 28),
    (CHANGE_STATION, 48),
    (REMOVE_STATION, 4),
    (CHANGE_QUEUE, 36),
    (PROTECT, 24),
    (SET_FIFO, 92),
    (SET_GROUP_FILTER, 12),
    (SET_MAC_POWER, 40),
    (SET_RATES, 28),
    (FLUSH, 8),
];
