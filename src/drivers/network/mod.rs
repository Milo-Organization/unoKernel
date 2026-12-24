//! Network cards. What goes through them is up to `crate::network`.

pub mod ax200;
mod intel;
mod realtek;

use crate::drivers::pci::{self, SharedPage};
use crate::drivers::usb::network as usb;
use crate::network::wifi;
use crate::util::text::Text;

/// The longest packet, without the checksum that cards add by themselves.
pub const FRAME_CAPACITY: usize = 1514;

/// The number that every network card has from the factory.
pub type HardwareAddress = [u8; 6];

/// What a driver has to offer. None of this may wait.
trait Driver {
    fn name(&self) -> Text;
    fn address(&self) -> HardwareAddress;
    /// Is there a cable, and something at the other end of it?
    fn is_connected(&self) -> bool;
    /// Returns false if there is no room for the packet right now.
    fn send(&mut self, packet: &[u8]) -> bool;
    /// Returns the length of the next packet.
    fn receive(&mut self, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize>;
}

/// The longest packet of Wi-Fi, with everything that it adds.
pub const RADIO_CAPACITY: usize = 1600;

/// An access point that we want to talk with.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub address: HardwareAddress,
    pub channel: u8,
    /// The time between beacons, in units of 1024 microseconds.
    pub interval: u16,
}

/// What the driver of a Wi-Fi card has to offer. `crate::network::wifi` does the
/// rest. A few of these need some milliseconds, but none may wait for longer.
pub trait Radio {
    fn address(&self) -> HardwareAddress;
    /// Why the card does not work any more, if that is so.
    fn problem(&self) -> Option<&'static str>;
    /// Listens on every channel for a bit. The beacons of access points come in
    /// like all other packets.
    fn search(&mut self);
    fn is_searching(&mut self) -> bool;
    /// Goes to the channel of an access point, and gets ready to talk with it.
    fn prepare(&mut self, target: Target) -> bool;
    /// The access point let us in, and gave us this number.
    fn join(&mut self, number: u16);
    /// Ends what `prepare` started, if it did.
    fn leave(&mut self);
    /// Sends a packet, without the checksum. The card repeats it until the
    /// receiver confirms it.
    fn send(&mut self, packet: &[u8]) -> bool;
    /// Returns the length of the next packet.
    fn receive(&mut self, buffer: &mut [u8; RADIO_CAPACITY]) -> Option<usize>;
    /// How strong the last packet was, in dBm. Anything over -60 is good.
    fn signal(&self) -> i8;
}

#[allow(
    clippy::large_enum_variant,
    reason = "there are only a few, and they never move"
)]
pub enum Card {
    Intel(intel::Card),
    Realtek(realtek::Card),
    Usb(usb::Properties),
    Wifi(wifi::Adapter),
}

impl Card {
    fn driver(&self) -> &dyn Driver {
        match self {
            Self::Intel(card) => card,
            Self::Realtek(card) => card,
            Self::Usb(adapter) => adapter,
            Self::Wifi(adapter) => adapter,
        }
    }

    fn driver_mut(&mut self) -> &mut dyn Driver {
        match self {
            Self::Intel(card) => card,
            Self::Realtek(card) => card,
            Self::Usb(adapter) => adapter,
            Self::Wifi(adapter) => adapter,
        }
    }

    pub fn name(&self) -> Text {
        self.driver().name()
    }

    pub fn address(&self) -> HardwareAddress {
        self.driver().address()
    }

    pub fn is_connected(&self) -> bool {
        self.driver().is_connected()
    }

    pub fn send(&mut self, packet: &[u8]) -> bool {
        self.driver_mut().send(packet)
    }

    pub fn receive(&mut self, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
        self.driver_mut().receive(buffer)
    }
}

/// Memory for packets.
fn new_pages<const N: usize>(long_addresses: bool) -> Result<[SharedPage; N], &'static str> {
    let mut pages = [const { None }; N];
    for page in &mut pages {
        *page = Some(SharedPage::new(long_addresses)?);
    }
    Ok(pages.map(|page| page.expect("all of them were just filled")))
}

const MAX_CARDS: usize = 8;

/// All cards. The built-in ones stay, and adapters come and go.
pub struct Cards([Option<Card>; MAX_CARDS]);

impl Cards {
    pub const NONE: Self = Self([const { None }; MAX_CARDS]);

    /// Starts the built-in cards. Reports what went wrong.
    ///
    /// # Safety
    /// Must be called once, with tasks and the timer running.
    pub unsafe fn find(mut report: impl FnMut(&'static str)) -> Self {
        let mut cards = Self::NONE;
        for device in pci::devices() {
            // SAFETY: at most one of the drivers uses a device.
            let card = unsafe {
                if intel::is_supported(&device) {
                    intel::Card::open(&device).map(Card::Intel)
                } else if realtek::is_supported(&device) {
                    realtek::Card::open(&device).map(Card::Realtek)
                } else {
                    continue;
                }
            };
            match card {
                Ok(card) => cards.add(card),
                Err(problem) => report(problem),
            }
        }
        cards.update();
        cards
    }

    fn add(&mut self, card: Card) {
        if let Some(place) = self.0.iter_mut().find(|place| place.is_none()) {
            *place = Some(card);
        }
    }

    /// Notices adapters that are new, or gone.
    pub fn update(&mut self) {
        let adapters = usb::adapters();
        for place in &mut self.0 {
            if matches!(place, Some(Card::Usb(adapter)) if !adapters.contains(&Some(*adapter))) {
                *place = None;
            }
        }
        for adapter in adapters.into_iter().flatten() {
            let is_known = |card: &Card| matches!(card, Card::Usb(known) if *known == adapter);
            if !self.0.iter().flatten().any(is_known) {
                self.add(Card::Usb(adapter));
            }
        }
        // It is not there while it starts, or if it does not work.
        let wifi = wifi::adapter();
        for place in &mut self.0 {
            place.take_if(|card| matches!(card, Card::Wifi(known) if Some(*known) != wifi));
        }
        if let Some(wifi) = wifi
            && !self.all().any(|card| matches!(card, Card::Wifi(_)))
        {
            self.add(Card::Wifi(wifi));
        }
    }

    pub fn all(&self) -> impl Iterator<Item = &Card> {
        self.0.iter().flatten()
    }

    pub fn all_mut(&mut self) -> impl Iterator<Item = &mut Card> {
        self.0.iter_mut().flatten()
    }
}

impl Driver for usb::Properties {
    fn name(&self) -> Text {
        Text::new("USB adapter".chars())
    }

    fn address(&self) -> HardwareAddress {
        self.address
    }

    /// The driver does not ask, so the network has to find out by trying.
    fn is_connected(&self) -> bool {
        true
    }

    fn send(&mut self, packet: &[u8]) -> bool {
        usb::send(self.id, packet)
    }

    fn receive(&mut self, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
        usb::receive(self.id, buffer)
    }
}

impl Driver for wifi::Adapter {
    fn name(&self) -> Text {
        Text::new("Intel AX200 Wi-Fi".chars())
    }

    fn address(&self) -> HardwareAddress {
        self.address
    }

    /// In a network, with the keys to use it.
    fn is_connected(&self) -> bool {
        wifi::is_connected()
    }

    fn send(&mut self, packet: &[u8]) -> bool {
        wifi::send(packet)
    }

    fn receive(&mut self, buffer: &mut [u8; FRAME_CAPACITY]) -> Option<usize> {
        wifi::receive(buffer)
    }
}
