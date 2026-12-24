//! Finds touchpads. They sit on a bus where nobody can look for them, so only the
//! programs in the ACPI tables know where they are.

use super::Firmware;
use super::aml::{NodeId, Value};
use super::resources::{self, Resource};
use crate::drivers::i2c::{MOST_PLACES, Place};

/// What Microsoft calls input devices on I2C.
const INPUT_DEVICE: &str = "PNP0C50";

/// Everything that a device uses.
struct Resources {
    data: [u8; 512],
    length: usize,
}

impl Resources {
    fn of(firmware: &mut Firmware, id: NodeId) -> Option<Self> {
        let mut data = [0; 512];
        let value = firmware.get(id, "_CRS").ok()?;
        let length = firmware.copy_bytes(value, &mut data)?;
        Some(Self { data, length })
    }

    fn list(&self) -> impl Iterator<Item = Resource<'_>> {
        resources::list(&self.data[..self.length])
    }

    fn registers(&self) -> Option<u64> {
        self.list().find_map(|resource| match resource {
            Resource::Memory(address, _) => Some(address.into()),
            _ => None,
        })
    }
}

/// Turns the devices on, and returns where they are.
pub fn find(firmware: &mut Firmware) -> [Option<Place>; MOST_PLACES] {
    let mut places = [None; MOST_PLACES];
    let mut free = places.iter_mut();
    for id in firmware.all() {
        if firmware.is_device(id, INPUT_DEVICE)
            && firmware.is_present(id)
            && let Some(place) = locate(firmware, id)
        {
            let Some(free) = free.next() else {
                break;
            };
            *free = Some(place);
        }
    }
    places
}

fn locate(firmware: &mut Firmware, id: NodeId) -> Option<Place> {
    let resources = Resources::of(firmware, id)?;
    let (address, controller) = resources.list().find_map(|resource| match resource {
        Resource::I2c {
            address,
            controller,
            ..
        } => Some((address, controller)),
        _ => None,
    })?;
    let controller = firmware.find(id, controller)?;
    for device in [controller, id] {
        if let Some(method) = firmware.find(device, "_PS0") {
            // Most have nothing to do here.
            let _ = firmware.evaluate(method, &[]);
        }
    }
    Some(Place {
        controller: Resources::of(firmware, controller)?.registers()?,
        address,
        description: description_register(firmware, id)?,
        pin: resources
            .list()
            .find_map(|resource| locate_pin(firmware, id, resource)),
    })
}

fn description_register(firmware: &mut Firmware, id: NodeId) -> Option<u16> {
    /// 3cdff6f7-4267-4555-ad05-b30a3d8938de, in the order of the tables.
    const IDENTIFIER: [u8; 16] = [
        0xF7, 0xF6, 0xDF, 0x3C, 0x67, 0x42, 0x55, 0x45, 0xAD, 0x05, 0xB3, 0x0A, 0x3D, 0x89, 0x38,
        0xDE,
    ];
    match firmware.run_special(id, &IDENTIFIER, 1, 1).ok()? {
        Value::Integer(register) => register.try_into().ok(),
        _ => None,
    }
}

/// Finds the register that shows the state of a pin. That is only known for AMD;
/// without it, the driver asks the device itself all the time.
fn locate_pin(firmware: &mut Firmware, id: NodeId, resource: Resource) -> Option<(u64, bool)> {
    /// The controller has some for itself after this.
    const PIN_COUNT: u16 = 184;

    let Resource::Pin {
        number,
        active_low,
        controller,
    } = resource
    else {
        return None;
    };
    let controller = firmware.find(id, controller)?;
    let is_known = ["AMDI0030", "AMD0030"]
        .into_iter()
        .any(|kind| firmware.is_device(controller, kind));
    if !is_known || number >= PIN_COUNT {
        return None;
    }
    let registers = Resources::of(firmware, controller)?.registers()?;
    Some((registers + u64::from(number) * 4, active_low))
}
