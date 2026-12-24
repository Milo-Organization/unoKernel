//! Network cards. What goes through them is up to `crate::network`.

mod intel;
mod realtek;

use crate::drivers::pci::{self, SharedPage};
use crate::drivers::usb::network as usb;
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

#[allow(
    clippy::large_enum_variant,
    reason = "there are only a few, and they never move"
)]
pub enum Card {
    Intel(intel::Card),
    Realtek(realtek::Card),
    Usb(usb::Properties),
}

impl Card {
    fn driver(&self) -> &dyn Driver {
        match self {
            Self::Intel(card) => card,
            Self::Realtek(card) => card,
            Self::Usb(adapter) => adapter,
        }
    }

    fn driver_mut(&mut self) -> &mut dyn Driver {
        match self {
            Self::Intel(card) => card,
            Self::Realtek(card) => card,
            Self::Usb(adapter) => adapter,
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
