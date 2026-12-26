//! Hubs, and the devices that come and go there.

use super::{Device, Hub, Place, PortState, Speed};
use crate::cpu::timer;
use crate::drivers::usb::controller::{CONFIGURE, Controller, Failure, MAX_DEVICES};
use crate::process::task;

/// How often to look for changes on hubs, in milliseconds. The tests need a lot
/// of traffic.
pub(super) const HUB_INTERVAL: u64 = if cfg!(feature = "self-test") { 10 } else { 250 };

// The state of a hub's port. The changes use the same bits.
pub(super) const CONNECTED: u16 = 1 << 0;

pub(super) const ENABLED: u16 = 1 << 1;

pub(super) const RESETTING: u16 = 1 << 4;

pub(super) const LOW_SPEED: u16 = 1 << 9;

pub(super) const HIGH_SPEED: u16 = 1 << 10;

// What to set or clear about a hub's port.
pub(super) const PORT_RESET: u8 = 4;

pub(super) const PORT_POWER: u8 = 8;

pub(super) const CHANGED_CONNECTION: u8 = 16;

pub(super) const CHANGED_RESET: u8 = 20;

impl Controller {
    pub(super) fn set_up_hub(&mut self, number: u8) -> Result<(), Failure> {
        const IS_HUB: u32 = 1 << 26;
        const MAX_DEPTH: u8 = 5;

        self.request(number, [0xA0, 6, 0, 0x29, 0, 0, 9, 0])?;
        let description: [u8; 9] = self.device(number)?.buffer.read(0);
        // The route to a device only has room for this many.
        let port_count = description[2].min(15);
        let think_time = u32::from(description[3] >> 5 & 0b11);
        let power_delay = u64::from(description[5]) * 2;

        self.begin_changes(number, 1, 1)?;
        let size = self.context_size;
        let device = self.device(number)?;
        if device.place.depth >= MAX_DEPTH {
            return Err(Failure::Nonsense);
        }
        let [a, b, c]: [u32; 3] = device.input.read(size);
        let think_time = match device.place.speed {
            Speed::High => think_time << 16,
            _ => 0,
        };
        device.input.write(
            size,
            [a | IS_HUB, b | u32::from(port_count) << 24, c | think_time],
        );
        self.describe_device(CONFIGURE, number)?;

        for port in 1..=port_count {
            self.set_port(number, port, PORT_POWER)?;
        }
        self.device(number)?.hub = Some(Hub {
            port_count,
            ports: [PortState::Empty; 16],
            // The devices need some time after that.
            next_check: timer::milliseconds() + power_delay + 100,
            was_checked: false,
        });
        Ok(())
    }

    pub(super) fn set_port(&mut self, hub: u8, port: u8, feature: u8) -> Result<(), Failure> {
        self.request(hub, [0x23, 3, feature, 0, port, 0, 0, 0])
    }

    pub(super) fn clear_port(&mut self, hub: u8, port: u8, feature: u8) -> Result<(), Failure> {
        self.request(hub, [0x23, 1, feature, 0, port, 0, 0, 0])
    }

    /// Returns the state of a hub's port, and what has changed about it.
    pub(super) fn read_hub_port(&mut self, hub: u8, port: u8) -> Result<(u16, u16), Failure> {
        self.request(hub, [0xA3, 0, 0, 0, port, 0, 4, 0])?;
        let [a, b, c, d]: [u8; 4] = self.device(hub)?.buffer.read(0);
        Ok((u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d])))
    }

    /// Looks for new devices on all hubs, and for ones that are gone. Returns
    /// whether that is still going on.
    pub fn check_hubs(&mut self) -> bool {
        let mut is_busy = false;
        for number in 1..=MAX_DEVICES as u8 {
            let Ok(Device { hub: Some(hub), .. }) = self.device(number) else {
                continue;
            };
            let now = timer::milliseconds();
            if now < hub.next_check {
                is_busy |= !hub.was_checked;
                continue;
            }
            hub.next_check = now + HUB_INTERVAL;
            hub.was_checked = true;
            for port in 1..=hub.port_count {
                // It can fail when the hub itself is gone, which shows elsewhere.
                match self.check_hub_port(number, port) {
                    Ok(changed) => is_busy |= changed,
                    Err(_) => break,
                }
            }
        }
        is_busy
    }

    pub(super) fn port_state(&mut self, hub: u8, port: u8) -> Result<&mut PortState, Failure> {
        let hub = self.device(hub)?.hub.as_mut().ok_or(Failure::Refused)?;
        Ok(&mut hub.ports[usize::from(port)])
    }

    pub(super) fn check_hub_port(&mut self, hub: u8, port: u8) -> Result<bool, Failure> {
        let (state, changes) = self.read_hub_port(hub, port)?;
        let root_port = self.device(hub)?.place.root_port;
        if changes & CONNECTED != 0 {
            self.clear_port(hub, port, CHANGED_CONNECTION)?;
            self.detach_from(root_port, Some(hub), port);
            *self.port_state(hub, port)? = PortState::Empty;
        }
        let known = *self.port_state(hub, port)?;
        if state & CONNECTED == 0 || known == PortState::Done {
            return Ok(changes & CONNECTED != 0);
        }
        // Wait until the plug is all the way in.
        task::sleep(100);
        let result = self
            .reset_hub_port(hub, port)
            .and_then(|place| self.attach(place));
        *self.port_state(hub, port)? = known.after(result);
        Ok(true)
    }

    /// Prepares a new device on a hub.
    pub(super) fn reset_hub_port(&mut self, hub: u8, port: u8) -> Result<Place, Failure> {
        self.set_port(hub, port, PORT_RESET)?;
        let until = timer::milliseconds() + 1000;
        let state = loop {
            task::sleep(20);
            let (state, changes) = self.read_hub_port(hub, port)?;
            if changes & RESETTING != 0 && state & RESETTING == 0 {
                break state;
            }
            if timer::milliseconds() > until {
                return Err(Failure::NoAnswer);
            }
        };
        self.clear_port(hub, port, CHANGED_RESET)?;
        if state & ENABLED == 0 {
            return Err(Failure::Refused);
        }
        task::sleep(20);

        let speed = match (state & LOW_SPEED != 0, state & HIGH_SPEED != 0) {
            (true, _) => Speed::Low,
            (_, true) => Speed::High,
            _ => Speed::Full,
        };
        let parent = self.device(hub)?.place;
        Ok(Place {
            root_port: parent.root_port,
            hub: Some(hub),
            port,
            depth: parent.depth + 1,
            route: parent.route | u32::from(port) << (4 * parent.depth),
            speed,
            speed_number: speed as u32,
            translator: match (speed, parent.speed) {
                (Speed::High, _) => None,
                (_, Speed::High) => Some((hub, port)),
                _ => parent.translator,
            },
        })
    }
}
