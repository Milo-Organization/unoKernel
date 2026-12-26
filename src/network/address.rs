//! Gets an address for this device from the network.

use super::dhcp::{Answer, Lease};
use super::packet::Packet;
use super::{ARP_QUESTION, Config, MAX_NEIGHBORS, Network, dhcp};
use crate::cpu::timer;
use crate::process::task;
use core::net::Ipv4Addr;

/// How far we are with getting an address from the network.
#[derive(Clone, Copy)]
pub(super) enum Search {
    /// Counts how often we asked.
    Asking(u32),
    /// Someone offered this, and we want it.
    Accepting(Lease, u32),
    /// It is ours until then.
    Done(Lease, u64),
}

/// How far we are with choosing an address ourselves. That is for networks where
/// nobody gives them out, like a cable between two devices.
#[derive(Clone, Copy)]
pub(super) struct Choice {
    pub(super) address: Ipv4Addr,
    /// How often we asked if someone else has it.
    pub(super) questions: u32,
    pub(super) next_question: u64,
}

impl Network {
    pub(super) fn go_on_with_search(&mut self, now: u64) {
        /// After asking this often, chances are that nobody gives out addresses.
        const PATIENCE: u32 = 3;

        let (offer, tries) = match self.search {
            Search::Asking(tries) => (None, tries),
            Search::Accepting(offer, tries) => (Some(offer), tries),
            Search::Done(_, until) if now >= until => {
                self.config = None;
                (None, 0)
            }
            Search::Done(lease, _) => (Some(lease), 0),
        };
        self.search = match self.search {
            Search::Done(_, until) if now < until => self.search,
            Search::Accepting(offer, tries) if tries < PATIENCE => {
                Search::Accepting(offer, tries + 1)
            }
            Search::Accepting(..) => Search::Asking(0),
            _ => Search::Asking(tries + 1),
        };
        self.next_step = now
            + match (self.search, tries) {
                (Search::Done(..), _) => 60_000,
                (_, 0) => 1000,
                (_, 1) => 2000,
                (_, 2..5) => 4000,
                _ => 30_000,
            };
        if tries == PATIENCE && self.config.is_none() && self.choice.is_none() {
            self.choose_address();
        }

        let Some(card) = self.card else {
            return;
        };
        let message = dhcp::Message::new(self.search_number, card, offer.as_ref());
        let from = (card, Ipv4Addr::UNSPECIFIED);
        let packet = Packet::udp(from, Ipv4Addr::BROADCAST, dhcp::PORTS, message.as_slice());
        self.send(&packet);
    }

    pub(super) fn choose_address(&mut self) {
        // The first and the last 256 of these are for other uses.
        let [_, _, low, high] = self.random().to_be_bytes();
        self.choice = Some(Choice {
            address: Ipv4Addr::new(169, 254, high.clamp(1, 254), low),
            questions: 0,
            next_question: 0,
        });
    }

    pub(super) fn go_on_with_choice(&mut self, now: u64) {
        let Some(choice) = &mut self.choice else {
            return;
        };
        if now < choice.next_question {
            return;
        }
        let address = choice.address;
        if choice.questions == 3 {
            self.choice = None;
            self.set_config(Config {
                address,
                mask: Ipv4Addr::new(255, 255, 0, 0),
                router: None,
                name_servers: [None; 2],
            });
            return;
        }
        choice.questions += 1;
        choice.next_question = now + 500;
        self.send_arp(ARP_QUESTION, ([0; 6], address), Ipv4Addr::UNSPECIFIED);
    }

    pub(super) fn set_config(&mut self, config: Config) {
        if self.config != Some(config) {
            if let Some(old) = self.config.filter(|old| old.address != config.address) {
                self.sockets.leave_address(old.address);
            }
            self.forget_names();
            self.config = Some(config);
            self.neighbors = [None; MAX_NEIGHBORS];
            self.waiting = None;
            // Tells others whose address this is now.
            self.send_arp(ARP_QUESTION, ([0; 6], config.address), config.address);
            task::notify();
        }
    }

    pub(super) fn handle_lease(&mut self, answer: Answer) {
        let now = timer::milliseconds();
        match (answer, self.search) {
            (Answer::Offer(lease), Search::Asking(_)) => {
                self.search = Search::Accepting(lease, 0);
                self.next_step = 0;
            }
            (Answer::Accepted(lease), Search::Accepting(offer, _) | Search::Done(offer, _))
                if lease.address == offer.address =>
            {
                let time = u64::from(lease.time) * 1000;
                self.search = Search::Done(lease, now + time);
                self.next_step = now + time / 2;
                self.choice = None;
                self.set_config(Config {
                    address: lease.address,
                    mask: lease.mask,
                    router: lease.router,
                    name_servers: lease.name_servers,
                });
            }
            (Answer::Refused, Search::Accepting(..) | Search::Done(..)) => {
                self.config = None;
                self.search = Search::Asking(0);
                self.next_step = now + 1000;
            }
            _ => {}
        }
    }
}
