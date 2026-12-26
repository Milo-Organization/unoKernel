//! What the control server has told about the network: this device, the others, and
//! where the relay servers are.

use crate::server::json::Json;
use crate::server::stream::Server;
use crate::tunnel::disco::is_usable;
use crate::tunnel::filter::Filter;
use crate::tunnel::noise::{Key, parse_key};
use crate::tunnel::relay::Region;
use alloc::string::String;
use alloc::vec::Vec;
use uno::network::{Ipv4Addr, Place};

/// Another device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Node {
    pub id: i64,
    pub key: Key,
    /// For finding a direct way. Without it, there is none.
    pub disco: Option<Key>,
    /// The whole name, like `laptop.tail1234.ts.net`.
    pub name: String,
    pub address: Option<Ipv4Addr>,
    pub places: Vec<Place>,
    /// The relay server that it listens to, or zero.
    pub region: u16,
    pub is_online: bool,
    pub system: String,
    pub is_expired: bool,
}

#[derive(Default)]
pub struct Map {
    pub own: Option<Node>,
    pub others: Vec<Node>,
    pub regions: Vec<Region>,
    pub filter: Filter,
    /// The name of the network, and of whoever this device belongs to.
    pub network: String,
    pub user: String,
    /// The time at the server, in milliseconds since 1970, minus our uptime then.
    pub clock: Option<u64>,
}

/// The name of a device without the network.
pub fn short(name: &str) -> &str {
    name.split('.').next().unwrap_or("")
}

fn read_node(json: &Json) -> Option<Node> {
    // Which relay server it is has two ways to be written.
    let old = json.get("DERP").text().rsplit(':').next();
    let region = json.get("HomeDERP").number().filter(|&number| number > 0);
    let region = region.or_else(|| old?.parse().ok()).unwrap_or(0);
    let addresses = json.get("Addresses").list().iter();
    let mut addresses = addresses.filter_map(|address| {
        let (address, _) = address.text().split_once('/')?;
        address.parse().ok()
    });
    Some(Node {
        id: json.get("ID").number()?,
        key: parse_key(json.get("Key").text(), "nodekey:")?,
        disco: parse_key(json.get("DiscoKey").text(), "discokey:"),
        name: json.get("Name").text().trim_end_matches('.').into(),
        address: addresses.next(),
        places: read_places(json.get("Endpoints")),
        region: region.try_into().unwrap_or(0),
        is_online: json.get("Online").bool().unwrap_or(false),
        system: json.get("Hostinfo").get("OS").text().into(),
        is_expired: json.get("Expired").bool().unwrap_or(false),
    })
}

fn read_places(json: &Json) -> Vec<Place> {
    let all = json.list().iter().filter_map(|place| {
        let (address, port) = place.text().rsplit_once(':')?;
        Some((address.parse().ok()?, port.parse().ok()?))
    });
    all.filter(|&place| is_usable(place)).collect()
}

fn read_region(json: &Json, may_be_plain: bool) -> Option<Region> {
    let nodes = json.get("Nodes").list().iter();
    let is_relay = |node: &&Json| node.get("STUNOnly").bool() != Some(true);
    let node = nodes.clone().find(is_relay)?;
    let port = |name, usual| match node.get(name).number().unwrap_or(0) {
        0 => usual,
        port => port.try_into().unwrap_or(0),
    };
    // Only a control server that is for tests itself can want this.
    let is_plain = may_be_plain && node.get("InsecureForTests").bool() == Some(true);
    Some(Region {
        number: json.get("RegionID").number()?.try_into().ok()?,
        name: json.get("RegionName").text().into(),
        server: Server {
            is_secure: !is_plain,
            host: node.get("HostName").text().into(),
            port: port("DERPPort", 443),
        },
        address: node.get("IPv4").text().parse().ok(),
        stun_port: port("STUNPort", 3478),
        is_avoided: ["Avoid", "NoMeasureNoHome"]
            .iter()
            .any(|name| json.get(name).bool() == Some(true)),
    })
}

impl Map {
    /// Takes over a message, which often only has what is different now.
    pub fn update(&mut self, message: &Json, may_be_plain: bool) {
        if let Some(time) = read_time(message.get("ControlTime").text()) {
            self.clock = Some(time.saturating_sub(uno::uptime()));
        }
        if let Some(own) = read_node(message.get("Node")) {
            self.own = Some(own);
        }
        self.filter.update(message);
        let regions = message.get("DERPMap").get("Regions").fields();
        if !regions.is_empty() {
            let regions = regions.iter();
            let regions = regions.filter_map(|(_, region)| read_region(region, may_be_plain));
            self.regions = regions.collect();
        }
        if let text @ [_, ..] = message.get("Domain").text().as_bytes() {
            self.network = String::from_utf8_lossy(text).into();
        }
        self.update_user(message);

        let all = message.get("Peers").list();
        if !all.is_empty() {
            self.others = all.iter().filter_map(read_node).collect();
        }
        for node in message
            .get("PeersChanged")
            .list()
            .iter()
            .filter_map(read_node)
        {
            match self.find(node.id) {
                Some(old) => *old = node,
                None => self.others.push(node),
            }
        }
        for removed in message.get("PeersRemoved").list() {
            self.others.retain(|node| Some(node.id) != removed.number());
        }
        for change in message.get("PeersChangedPatch").list() {
            if let Some(node) = change.get("NodeID").number().and_then(|id| self.find(id)) {
                apply(node, change);
            }
        }
        for (id, is_online) in message.get("OnlineChange").fields() {
            if let Some(node) = id.parse().ok().and_then(|id| self.find(id)) {
                node.is_online = is_online.bool().unwrap_or(false);
            }
        }
    }

    fn update_user(&mut self, message: &Json) {
        let user = message.get("Node").get("User").number();
        let mut profiles = message.get("UserProfiles").list().iter();
        let profile = profiles.find(|profile| user.is_some() && profile.get("ID").number() == user);
        if let Some(profile) = profile {
            self.user = profile.get("LoginName").text().into();
        }
    }

    fn find(&mut self, id: i64) -> Option<&mut Node> {
        self.others.iter_mut().find(|node| node.id == id)
    }

    /// The part of all names after the first dot.
    pub fn ending(&self) -> &str {
        let own = self.own.as_ref().map_or("", |own| &own.name);
        own.split_once('.').map_or("", |(_, ending)| ending)
    }

    /// The address of a device. Its name can go without the ending.
    pub fn find_name(&self, name: &str) -> Option<Ipv4Addr> {
        let mut all = self.others.iter().chain(&self.own);
        let node = all.find(|node| {
            node.name.eq_ignore_ascii_case(name) || short(&node.name).eq_ignore_ascii_case(name)
        });
        node?.address
    }
}

fn apply(node: &mut Node, change: &Json) {
    if let Some(region @ 1..) = change.get("DERPRegion").number() {
        node.region = region.try_into().unwrap_or(0);
    }
    if !change.get("Endpoints").is_null() {
        node.places = read_places(change.get("Endpoints"));
    }
    if let Some(key) = parse_key(change.get("Key").text(), "nodekey:") {
        node.key = key;
    }
    if let Some(key) = parse_key(change.get("DiscoKey").text(), "discokey:") {
        node.disco = Some(key);
    }
    if let Some(is_online) = change.get("Online").bool() {
        node.is_online = is_online;
    }
}

/// Reads a time like `2026-12-24T18:30:05.25Z`, as milliseconds since 1970.
fn read_time(text: &str) -> Option<u64> {
    let number = |from: usize, to: usize| text.get(from..to)?.parse::<u64>().ok();
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    if !text.ends_with('Z') || year < 1970 || !(1..=12).contains(&month) {
        return None;
    }
    // With March as the first month, the day that is not always there comes last.
    let (year, month) = if month < 3 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let days = 365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day;
    let days = days.checked_sub(719_469)?;
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1000)
}

pub fn self_test() {
    assert_eq!(read_time("1970-01-01T00:00:01Z"), Some(1000));
    assert_eq!(read_time("2024-02-29T12:00:00.5Z"), Some(1_709_208_000_000));
    assert_eq!(read_time("2026-12-24T18:30:05Z"), Some(1_798_137_005_000));
    assert_eq!(read_time(""), None);

    let key = alloc::format!("nodekey:{}", crate::tunnel::noise::Digits(&[7; 32]));
    let text = alloc::format!(
        r#"{{"Node": {{"ID": 1, "Key": "{key}", "Name": "me.a.ts.net.", "User": 5,
            "Addresses": ["100.64.0.1/32", "fd7a::1/128"]}},
        "UserProfiles": [{{"ID": 5, "LoginName": "a@b"}}],
        "Peers": [{{"ID": 2, "Key": "{key}", "Name": "pc.a.ts.net.", "DERP": "127.3.3.40:4",
            "Addresses": ["100.64.0.2/32"], "Endpoints": ["1.2.3.4:5", "[::1]:6"]}}]}}"#
    );
    let mut map = Map::default();
    map.update(&Json::parse(text.as_bytes()).expect("it is fine"), false);
    assert_eq!((map.ending(), map.user.as_str()), ("a.ts.net", "a@b"));
    assert_eq!(map.find_name("PC"), Some(Ipv4Addr::new(100, 64, 0, 2)));
    assert_eq!(map.find_name("pc.a.ts.net"), map.find_name("pc"));
    let other = &map.others[0];
    assert_eq!((other.region, other.places.len()), (4, 1));
    let change = br#"{"PeersChangedPatch": [{"NodeID": 2, "DERPRegion": 9, "Online": true}]}"#;
    map.update(&Json::parse(change).expect("it is fine"), false);
    assert!(map.others[0].is_online && map.others[0].region == 9);
    let change = br#"{"PeersRemoved": [2]}"#;
    map.update(&Json::parse(change).expect("it is fine"), false);
    assert!(map.others.is_empty());
}
