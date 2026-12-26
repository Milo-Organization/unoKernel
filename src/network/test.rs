//! Checks the answers of a small network that is not real.

use super::packet::{ARP, EVERYONE, ICMP, Packet, checksum};
use super::{
    ARP_QUESTION, ARP_START, MAX_NEIGHBORS, Network, buffer, dhcp, dns, lock, look_up, own_address,
    packet, ping, tcp, tunnel, wait_for_config, wifi,
};
use crate::abi::Error;
use crate::cpu::timer;
use crate::drivers::network::ax200;
use core::net::Ipv4Addr;

pub fn self_test(wifi_firmware: Option<&[u8]>) {
    packet::self_test();
    dhcp::self_test();
    dns::self_test();
    buffer::self_test();
    tcp::self_test();
    ax200::simulated::self_test(wifi_firmware);
    wifi::self_test();

    // The virtual machine has cards of all kinds, on networks of their own.
    // Each of them has a router that answers, but does not lead anywhere.
    let mut cards = [None; 4];
    let mut count = 0;
    for (place, card) in cards.iter_mut().zip(lock().cards.all()) {
        *place = Some(card.address());
        count += 1;
    }
    assert_eq!(count, 3, "the tests need one card of each kind");
    let router = Ipv4Addr::new(10, 0, 2, 2);
    for card in cards.into_iter().flatten() {
        lock().only_card = Some(card);
        // Notices that the card is another one before anything else.
        lock().update();
        let config = wait_for_config(timer::milliseconds() + 20_000);
        let config = config.expect("the network gives out addresses");
        assert_eq!(config.address, Ipv4Addr::new(10, 0, 2, 15));
        assert_eq!(own_address(), Ok(config.address));
        // More than there are places in any list.
        for round in 0..40 {
            let result = ping(router, 2000);
            assert!(result.is_ok(), "{result:?} in round {round}");
        }
    }
    let nobody = Ipv4Addr::new(10, 0, 2, 99);
    assert_eq!(ping(nobody, 100), Err(Error::TimedOut));
    assert_eq!(ping(Ipv4Addr::LOCALHOST, 100), Ok(0));
    assert_eq!(ping(Ipv4Addr::new(10, 0, 2, 15), 100), Ok(0));
    assert_eq!(ping(Ipv4Addr::BROADCAST, 100), Err(Error::BadArgument));
    assert_eq!(look_up("10.0.2.2"), Ok(router));
    assert_eq!(look_up("not a name"), Err(Error::BadArgument));
    test_answers();
    tunnel::self_test();
    lock().only_card = None;
}

/// Pretends that packets from another device come in.
pub(super) fn test_answers() {
    let mut network = lock();
    let card = network.card.expect("there is a card");
    let own = network.config.expect("there is an address").address;
    let other = ([2, 0, 0, 0, 0, 9], Ipv4Addr::new(10, 0, 2, 77));

    // Asking for our address makes us remember who asked.
    let mut question = Packet::new(EVERYONE, other.0, ARP);
    question.add(&ARP_START);
    question.add(&[ARP_QUESTION]);
    question.add(&other.0);
    question.add(&other.1.octets());
    question.add(&[0; 6]);
    question.add(&own.octets());
    assert_eq!(network.handle(question.as_slice()), Some(()));
    let knows = |network: &Network| {
        let mut neighbors = network.neighbors.iter().flatten();
        neighbors.any(|n| (n.hardware, n.address) == other)
    };
    assert!(knows(&network));
    // They get replaced one after another.
    for i in 0..MAX_NEIGHBORS as u8 {
        network.remember(Ipv4Addr::new(10, 0, 3, i), [2, 0, 0, 0, 1, i]);
    }
    assert!(network.neighbors.iter().all(Option::is_some));

    let mut content = [8, 0, 0, 0, 1, 2, 3, 4, 5];
    let sum = checksum([&content]);
    content[2..4].copy_from_slice(&sum.to_be_bytes());
    let mut ping = Packet::ip(other, own, ICMP, &content);
    ping.set_receiver(card);
    assert_eq!(network.handle(ping.as_slice()), Some(()));
    // Nobody but us may get an answer that is for someone else.
    ping.set_receiver([2; 6]);
    assert_eq!(network.handle(ping.as_slice()), None);
    for length in 0..ping.length {
        let _ = network.handle(&ping.as_slice()[..length]);
    }
    network.neighbors = [None; MAX_NEIGHBORS];
}
