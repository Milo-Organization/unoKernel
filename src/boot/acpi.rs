//! ACPI tables: how the firmware describes the hardware. The kernel only reads
//! where the interrupt controllers and the power management timer are.

use crate::cpu::processors::MAX_PROCESSORS;
use core::ptr;

/// No table we read is anywhere near this big.
const MAX_LENGTH: u32 = 16 * 1024 * 1024;

/// Turns the signals of devices into interrupts for a CPU.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IoApic {
    pub address: u64,
    /// The number of its first interrupt line.
    pub first_line: u32,
}

/// How a device is wired to the interrupt controllers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub number: u32,
    pub active_low: bool,
    pub level_triggered: bool,
}

pub struct Hardware {
    pub io_apics: [Option<IoApic>; 8],
    pub keyboard: Line,
    pub mouse: Line,
    pub processors: Processors,
    /// I/O port of a clock that always runs at the same speed.
    pub pm_timer: Option<u16>,
}

/// All processors, counting every thread.
#[derive(Clone, Copy)]
pub struct Processors {
    pub count: usize,
    /// The numbers that interrupts for them go to.
    ids: [u32; MAX_PROCESSORS],
}

impl Processors {
    fn add(&mut self, id: u32) {
        // Some devices list the same one in the old and in the new way.
        if self.known().contains(&id) {
            return;
        }
        if let Some(place) = self.ids.get_mut(self.count) {
            *place = id;
        }
        self.count += 1;
    }

    fn known(&self) -> &[u32] {
        &self.ids[..self.count.min(MAX_PROCESSORS)]
    }
}

impl Hardware {
    /// The numbers of the processors that the kernel can use.
    pub fn processors(&self) -> impl Iterator<Item = u32> {
        self.processors.known().iter().copied()
    }
}

/// The old PC interrupt numbers of the PS/2 keyboard and mouse.
const PS2_IRQS: [u8; 2] = [1, 12];

/// # Safety
/// The address must be mapped.
unsafe fn read<T: Copy>(address: u64) -> T {
    unsafe { ptr::read_unaligned(address as *const T) }
}

/// A table that starts with the standard 36-byte header.
#[derive(Clone, Copy)]
struct Table {
    address: u64,
    length: u64,
}

impl Table {
    /// # Safety
    /// `address` must come from the firmware, and ACPI memory must be mapped.
    unsafe fn at(address: u64) -> Result<Self, &'static str> {
        // SAFETY: the caller promises there is a table.
        unsafe {
            let length = read::<u32>(address + 4);
            if !(36..=MAX_LENGTH).contains(&length) {
                return Err("an ACPI table has an impossible length");
            }
            let sum = (0..u64::from(length))
                .fold(0u8, |sum, i| sum.wrapping_add(read::<u8>(address + i)));
            if sum != 0 {
                return Err("an ACPI table is damaged");
            }
            Ok(Self {
                address,
                length: length.into(),
            })
        }
    }

    /// Reads a field, or nothing if the table is too short to have it.
    fn get<T: Copy>(&self, offset: u64) -> Option<T> {
        let end = offset.checked_add(size_of::<T>() as u64)?;
        // SAFETY: `at` checked that this much is there.
        (end <= self.length).then(|| unsafe { read(self.address + offset) })
    }
}

/// # Safety
/// `root` must be the ACPI root pointer from the firmware, and all memory the
/// firmware uses must be mapped.
pub unsafe fn read_hardware(root: u64) -> Result<Hardware, &'static str> {
    // SAFETY: the caller promises that these are the firmware's tables.
    let directory = unsafe { Table::at(read(root + 24))? };
    let find = |name: &[u8; 4]| {
        (36..directory.length)
            .step_by(8)
            .filter_map(|offset| directory.get::<u64>(offset))
            .filter(|&address| address != 0)
            // SAFETY: as above.
            .find(|&address| unsafe { read::<[u8; 4]>(address) } == *name)
    };

    let interrupts = find(b"APIC").ok_or("ACPI does not list interrupt controllers")?;
    // SAFETY: as above.
    let (io_apics, [keyboard, mouse], processors) =
        parse_interrupts(unsafe { Table::at(interrupts)? });
    let pm_timer = find(b"FACP")
        // SAFETY: as above.
        .and_then(|address| unsafe { Table::at(address) }.ok())
        .and_then(parse_pm_timer);
    Ok(Hardware {
        io_apics,
        keyboard,
        mouse,
        processors,
        pm_timer,
    })
}

/// Reads the list of interrupt controllers, how the PS/2 devices are wired, and
/// the number of processors.
fn parse_interrupts(table: Table) -> ([Option<IoApic>; 8], [Line; 2], Processors) {
    let mut io_apics = [None; 8];
    let mut found = 0;
    let mut processors = Processors {
        count: 0,
        ids: [0; MAX_PROCESSORS],
    };
    // The old wiring, unless the table says otherwise.
    let mut lines = PS2_IRQS.map(|number| Line {
        number: number.into(),
        active_low: false,
        level_triggered: false,
    });

    let mut offset = 44;
    while let (Some(kind), Some(length)) = (table.get::<u8>(offset), table.get::<u8>(offset + 1)) {
        if length < 2 {
            break;
        }
        match kind {
            // A processor has one of these, which says whether it works.
            0 if table.get::<u32>(offset + 4).is_some_and(|f| f & 1 != 0) => {
                if let Some(id) = table.get::<u8>(offset + 3) {
                    processors.add(id.into());
                }
            }
            9 if table.get::<u32>(offset + 8).is_some_and(|f| f & 1 != 0) => {
                if let Some(id) = table.get(offset + 4) {
                    processors.add(id);
                }
            }
            1 if found < io_apics.len() => {
                if let (Some(address), Some(first_line)) =
                    (table.get::<u32>(offset + 4), table.get(offset + 8))
                {
                    io_apics[found] = Some(IoApic {
                        address: address.into(),
                        first_line,
                    });
                    found += 1;
                }
            }
            2 => {
                let irq = table.get::<u8>(offset + 3);
                let device = PS2_IRQS.iter().position(|&known| Some(known) == irq);
                if let (Some(device), Some(number), Some(flags)) =
                    (device, table.get(offset + 4), table.get::<u16>(offset + 8))
                {
                    lines[device] = Line {
                        number,
                        active_low: flags & 0b11 == 0b11,
                        level_triggered: flags >> 2 & 0b11 == 0b11,
                    };
                }
            }
            _ => {}
        }
        offset += u64::from(length);
    }
    (io_apics, lines, processors)
}

fn parse_pm_timer(table: Table) -> Option<u16> {
    // Newer tables have a longer field, which says what kind of address it is.
    let port = match (table.get::<u8>(208), table.get::<u64>(212)) {
        (Some(1), Some(port)) if port != 0 => port,
        _ => table.get::<u32>(76)?.into(),
    };
    u16::try_from(port).ok().filter(|&port| port != 0)
}
