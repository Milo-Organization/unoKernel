//! Finds the devices that addresses belong to.

use super::Network;
use super::packet::{ARP, EVERYONE, Packet, address_at};
use crate::cpu::timer;
use crate::drivers::network::HardwareAddress;
use core::net::Ipv4Addr;

/// The hardware address of another device.
#[derive(Clone, Copy)]
pub(super) struct Neighbor {
    pub(super) address: Ipv4Addr,
    pub(super) hardware: HardwareAddress,
    pub(super) seen: u64,
}

/// A packet for a device whose hardware address we do not know yet.
pub(super) struct Waiting {
    pub(super) to: Ipv4Addr,
    pub(super) packet: Packet,
    pub(super) until: u64,
    pub(super) next_question: u64,
}

/// Every question about addresses starts like this: for Ethernet and IPv4, and
/// how long their addresses are.
pub(super) const ARP_START: [u8; 7] = [0, 1, 8, 0, 6, 4, 0];

pub(super) const ARP_QUESTION: u8 = 1;

pub(super) const ARP_ANSWER: u8 = 2;

impl Network {
    /// Asks who has an address, or answers that.
    pub(super) fn send_arp(&mut self, kind: u8, to: (HardwareAddress, Ipv4Addr), own: Ipv4Addr) {
        let Some(card) = self.card else {
            return;
        };
        let receiver = if kind == ARP_QUESTION { EVERYONE } else { to.0 };
        let mut packet = Packet::new(receiver, card, ARP);
        packet.add(&ARP_START);
        packet.add(&[kind]);
        packet.add(&card);
        packet.add(&own.octets());
        packet.add(&to.0);
        packet.add(&to.1.octets());
        self.send(&packet);
    }

    pub(super) fn ask_for_waiting(&mut self, now: u64) {
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        if now >= waiting.until {
            self.waiting = None;
        } else if now >= waiting.next_question {
            waiting.next_question = now + 500;
            let to = waiting.to;
            if let Some(config) = self.config {
                self.send_arp(ARP_QUESTION, ([0; 6], to), config.address);
            }
        }
    }

    pub(super) fn handle_arp(&mut self, data: &[u8]) -> Option<()> {
        if data.get(..7)? != ARP_START {
            return None;
        }
        let kind = *data.get(7)?;
        let hardware: HardwareAddress = data.get(8..14)?.try_into().ok()?;
        let (from, to) = (address_at(data, 14)?, address_at(data, 24)?);
        if let Some(choice) = &self.choice
            && (from == choice.address || (from.is_unspecified() && to == choice.address))
        {
            self.choose_address();
            return Some(());
        }
        let own = self.config?.address;
        if from == own {
            // Two devices cannot share one. If we chose it, choose another one.
            if own.is_link_local() {
                self.config = None;
                self.choose_address();
            }
            return None;
        }
        let is_waited_for = self.waiting.as_ref().is_some_and(|w| w.to == from);
        if to == own || is_waited_for {
            self.remember(from, hardware);
        }
        if let Some(waiting) = self.waiting.take_if(|_| is_waited_for) {
            let mut packet = waiting.packet;
            packet.set_receiver(hardware);
            self.send(&packet);
        }
        if kind == ARP_QUESTION && to == own {
            self.send_arp(ARP_ANSWER, (hardware, from), own);
        }
        Some(())
    }

    /// Remembers a device. It takes the place of the one that was seen the
    /// longest time ago.
    pub(super) fn remember(&mut self, address: Ipv4Addr, hardware: HardwareAddress) {
        if address.is_unspecified() || address.is_broadcast() || hardware[0] & 1 != 0 {
            return;
        }
        let places = self.neighbors.iter_mut();
        let place = places.min_by_key(|place| match place {
            Some(neighbor) if neighbor.address == address => 0,
            None => 1,
            Some(neighbor) => neighbor.seen + 2,
        });
        *place.expect("there are places") = Some(Neighbor {
            address,
            hardware,
            seen: timer::milliseconds(),
        });
    }
}
