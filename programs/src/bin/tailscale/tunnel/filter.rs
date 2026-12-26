//! Which packets from other devices may come in. The owner of the network decides
//! that, and every device has to follow it.

use crate::server::json::Json;
use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec::Vec;
use uno::network::Ipv4Addr;

const ICMP: u8 = 1;
const TCP: u8 = 6;
const UDP: u8 = 17;
/// How many conversations without a connection we remember.
const MAX_TALKS: usize = 512;

/// All addresses from one to another one.
type Range = (Ipv4Addr, Ipv4Addr);

struct Rule {
    from: Vec<Range>,
    to: Vec<(Range, u16, u16)>,
    protocols: Vec<u8>,
}

/// What the start of an IPv4 packet says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Packet {
    pub from: Ipv4Addr,
    pub to: Ipv4Addr,
    pub protocol: u8,
    /// Zero for protocols without any.
    pub ports: (u16, u16),
    /// It starts something, and is no part of what goes on already.
    is_start: bool,
    pub length: usize,
}

impl Packet {
    pub fn parse(data: &[u8]) -> Option<Self> {
        let first = *data.first()?;
        let header = usize::from(first & 0xF) * 4;
        let u16_at = |place: usize| Some(u16::from_be_bytes(*data.get(place..)?.first_chunk()?));
        let address = |place: usize| Some(Ipv4Addr::from(*data.get(place..)?.first_chunk::<4>()?));
        let length = usize::from(u16_at(2)?);
        if first >> 4 != 4 || header < 20 || length < header || length > data.len() {
            return None;
        }
        // Later parts of a bigger packet do not say what they belong to.
        if u16_at(6)? & 0x1FFF != 0 {
            return None;
        }
        let protocol = data[9];
        let ports = match protocol {
            TCP | UDP => (u16_at(header)?, u16_at(header + 2)?),
            _ => (0, 0),
        };
        let is_start = match protocol {
            // Only the first packet asks for a connection and confirms nothing.
            TCP => data.get(header + 13)? & 0x12 == 0x02,
            // Answers to a ping, and reports of problems.
            ICMP => !matches!(data.get(header)?, 0 | 3 | 11 | 12),
            _ => true,
        };
        Some(Self {
            from: address(12)?,
            to: address(16)?,
            protocol,
            ports,
            is_start,
            length,
        })
    }
}

#[derive(Default)]
pub struct Filter {
    /// The rules come in groups with names, which the server changes one by one.
    groups: Vec<(String, Vec<Rule>)>,
    /// The other address with its port, and our port, for what we have sent.
    talks: VecDeque<(Ipv4Addr, u16, u16)>,
}

impl Filter {
    /// Takes over what the server says about this, if it does.
    pub fn update(&mut self, message: &Json) {
        let single = message.get("PacketFilter");
        if !single.is_null() {
            self.set("base", single);
        }
        let groups = message.get("PacketFilters").fields();
        // This one means that all others are gone, so it comes first.
        if groups
            .iter()
            .any(|(name, rules)| name == "*" && rules.is_null())
        {
            self.groups.clear();
        }
        for (name, rules) in groups.iter().filter(|(name, _)| name != "*") {
            self.set(name, rules);
        }
    }

    fn set(&mut self, name: &str, rules: &Json) {
        self.groups.retain(|(other, _)| other != name);
        if !rules.is_null() {
            let rules = rules.list().iter().map(parse_rule).collect();
            self.groups.push((name.into(), rules));
        }
    }

    /// Notices what this device sends, so that the answers can come in.
    pub fn remember(&mut self, packet: &Packet) {
        let talk = (packet.to, packet.ports.1, packet.ports.0);
        if packet.protocol != UDP || self.talks.back() == Some(&talk) {
            return;
        }
        self.talks.retain(|other| *other != talk);
        if self.talks.len() == MAX_TALKS {
            self.talks.pop_front();
        }
        self.talks.push_back(talk);
    }

    pub fn lets_in(&self, packet: &Packet) -> bool {
        let talk = (packet.from, packet.ports.0, packet.ports.1);
        let is_answer = match packet.protocol {
            TCP | ICMP => !packet.is_start,
            UDP => self.talks.contains(&talk),
            _ => false,
        };
        let mut rules = self.groups.iter().flat_map(|(_, rules)| rules);
        is_answer || rules.any(|rule| rule.has(packet))
    }
}

impl Rule {
    fn has(&self, packet: &Packet) -> bool {
        let is_in = |range: &Range, address| (range.0..=range.1).contains(&address);
        let has_port = |first, last| match packet.protocol {
            TCP | UDP => (first..=last).contains(&packet.ports.1),
            // The others have none, so only all ports together can mean them.
            _ => packet.protocol == ICMP || (first, last) == (0, u16::MAX),
        };
        self.protocols.contains(&packet.protocol)
            && self.from.iter().any(|range| is_in(range, packet.from))
            && self
                .to
                .iter()
                .any(|(range, first, last)| is_in(range, packet.to) && has_port(*first, *last))
    }
}

fn parse_rule(rule: &Json) -> Rule {
    let to = rule.get("DstPorts").list().iter().filter_map(|to| {
        let ports = to.get("Ports");
        let port = |name| ports.get(name).number()?.try_into().ok();
        let range = parse_range(to.get("IP").text(), to.get("Bits").number())?;
        Some((range, port("First")?, port("Last")?))
    });
    let from = rule.get("SrcIPs").list().iter();
    let mut lengths = rule.get("SrcBits").list().iter();
    let mut protocols: Vec<u8> = rule
        .get("IPProto")
        .list()
        .iter()
        .filter_map(|number| number.number()?.try_into().ok())
        .collect();
    if rule.get("IPProto").list().is_empty() {
        protocols.extend([ICMP, TCP, UDP]);
    }
    Rule {
        from: { from }
            .filter_map(|from| {
                let length = lengths.next().and_then(Json::number);
                parse_range(from.text(), length)
            })
            .collect(),
        to: to.collect(),
        protocols,
    }
}

/// Reads one address, all of them, or some with the first bits or the ends of the
/// range. Addresses with 128 bits do not count, because this device has none.
pub fn parse_range(text: &str, length: Option<i64>) -> Option<Range> {
    if text == "*" {
        return Some((Ipv4Addr::UNSPECIFIED, Ipv4Addr::BROADCAST));
    }
    if let Some((first, last)) = text.split_once('-') {
        return Some((first.parse().ok()?, last.parse().ok()?));
    }
    let (address, length) = match text.split_once('/') {
        Some((address, length)) => (address, length.parse().ok()?),
        None => (text, length.unwrap_or(32).try_into().ok()?),
    };
    let address = address.parse::<Ipv4Addr>().ok()?.to_bits();
    let rest = match length {
        0u32 => u32::MAX,
        1..=32 => !(u32::MAX << (32 - length)),
        _ => return None,
    };
    Some(((address & !rest).into(), (address | rest).into()))
}

pub fn self_test() {
    let range = |a: [u8; 4], b: [u8; 4]| Some((a.into(), b.into()));
    let all = range([0; 4], [255; 4]);
    assert_eq!(parse_range("*", None), all);
    assert_eq!(parse_range("0.0.0.0/0", None), all);
    let some = range([100, 64, 0, 0], [100, 127, 255, 255]);
    assert_eq!(parse_range("100.64.3.4/10", None), some);
    assert_eq!(
        parse_range("1.2.3.4", None),
        range([1, 2, 3, 4], [1, 2, 3, 4])
    );
    assert_eq!(parse_range("fd7a::1", None), None);
    assert_eq!(parse_range("1.2.3.4/33", None), None);

    let packet = |protocol, ports, is_start| Packet {
        from: Ipv4Addr::new(100, 64, 0, 2),
        to: Ipv4Addr::new(100, 64, 0, 1),
        protocol,
        ports,
        is_start,
        length: 40,
    };
    let mut filter = Filter::default();
    // Without any rules, only answers get in.
    assert!(!filter.lets_in(&packet(TCP, (5000, 80), true)));
    assert!(filter.lets_in(&packet(TCP, (5000, 80), false)));
    let message = br#"{"PacketFilter": [{"SrcIPs": ["100.64.0.2"],
        "DstPorts": [{"IP": "100.64.0.1", "Ports": {"First": 80, "Last": 81}}]}]}"#;
    filter.update(&Json::parse(message).expect("it is fine"));
    assert!(filter.lets_in(&packet(TCP, (5000, 80), true)));
    assert!(!filter.lets_in(&packet(TCP, (5000, 82), true)));
    assert!(filter.lets_in(&packet(ICMP, (0, 0), true)));
    assert!(!filter.lets_in(&packet(UDP, (53, 4000), true)));
    filter.remember(&Packet {
        from: Ipv4Addr::new(100, 64, 0, 1),
        to: Ipv4Addr::new(100, 64, 0, 2),
        ports: (4000, 53),
        ..packet(UDP, (0, 0), true)
    });
    assert!(filter.lets_in(&packet(UDP, (53, 4000), true)));
    let message = br#"{"PacketFilters": {"*": null, "a": []}}"#;
    filter.update(&Json::parse(message).expect("it is fine"));
    assert!(!filter.lets_in(&packet(TCP, (5000, 80), true)));
}
