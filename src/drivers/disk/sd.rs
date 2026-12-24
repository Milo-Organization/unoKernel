//! SD cards, on controllers that follow the SD Host Controller (SDHCI) standard.
//!
//! Data is moved through the controller's buffer port (PIO) rather than DMA, so
//! it works on controllers with or without DMA and with memory above 4 GiB.

use super::{Direction, Disk, Driver, Failure, Properties};
use crate::drivers::pci::{Device, Kind, Registers, SharedPage};
use crate::process::task;
use crate::util::text::Text;

/// SD Host Controller without DMA.
pub const KIND_PIO: Kind = [0x08, 0x05, 0x00];
/// SD Host Controller with DMA.
pub const KIND_DMA: Kind = [0x08, 0x05, 0x01];

/// PCI configuration register describing how many slots a controller has.
const SLOT_INFO: u8 = 0x40;

// Slot registers.
const BLOCK_SIZE: u64 = 0x04;
const BLOCK_COUNT: u64 = 0x06;
const ARGUMENT: u64 = 0x08;
const TRANSFER_MODE: u64 = 0x0C;
const COMMAND: u64 = 0x0E;
const RESPONSE: u64 = 0x10;
const BUFFER_DATA: u64 = 0x20;
const PRESENT_STATE: u64 = 0x24;
const POWER_CONTROL: u64 = 0x29;
const CLOCK_CONTROL: u64 = 0x2C;
const TIMEOUT_CONTROL: u64 = 0x2E;
const SOFTWARE_RESET: u64 = 0x2F;
const NORMAL_INT_STATUS: u64 = 0x30;
const ERROR_INT_STATUS: u64 = 0x32;
const NORMAL_INT_ENABLE: u64 = 0x34;
const ERROR_INT_ENABLE: u64 = 0x36;
const NORMAL_INT_SIGNAL: u64 = 0x38;
const ERROR_INT_SIGNAL: u64 = 0x3A;
const CAPABILITIES: u64 = 0x40;
const HOST_VERSION: u64 = 0xFE;

// Bits of `PRESENT_STATE`.
const CMD_INHIBIT: u32 = 1 << 0;
const DAT_INHIBIT: u32 = 1 << 1;
const CARD_INSERTED: u32 = 1 << 16;
const CARD_STATE_STABLE: u32 = 1 << 17;

// Bits of `POWER_CONTROL`.
const SD_BUS_POWER: u8 = 1 << 0;
const VOLTAGE_1_8V: u8 = 0b101 << 1;
const VOLTAGE_3_0V: u8 = 0b110 << 1;
const VOLTAGE_3_3V: u8 = 0b111 << 1;

// Bits of `CLOCK_CONTROL`.
const INTERNAL_CLOCK_ENABLE: u16 = 1 << 0;
const INTERNAL_CLOCK_STABLE: u16 = 1 << 1;
const SD_CLOCK_ENABLE: u16 = 1 << 2;

// Bits of `SOFTWARE_RESET`.
const RESET_ALL: u8 = 1 << 0;
const RESET_CMD: u8 = 1 << 1;
const RESET_DAT: u8 = 1 << 2;

// Bits of `TRANSFER_MODE`.
const BLOCK_COUNT_ENABLE: u16 = 1 << 1;
const DIRECTION_READ: u16 = 1 << 4;
const MULTI_BLOCK: u16 = 1 << 5;

// Bits of `NORMAL_INT_STATUS`.
const CMD_COMPLETE: u16 = 1 << 0;
const TRANSFER_COMPLETE: u16 = 1 << 1;
const BUFFER_WRITE_READY: u16 = 1 << 4;
const BUFFER_READ_READY: u16 = 1 << 5;
const ERROR_INTERRUPT: u16 = 1 << 15;

// Bits of `CAPABILITIES`.
const SUPPORTS_3_3V: u32 = 1 << 24;
const SUPPORTS_3_0V: u32 = 1 << 25;
const SUPPORTS_1_8V: u32 = 1 << 26;

// Bits of `COMMAND`.
const DATA_PRESENT: u16 = 1 << 5;
const INDEX_CHECK: u16 = 1 << 4;
const CRC_CHECK: u16 = 1 << 3;

const SECTOR_SIZE: usize = 512;

#[derive(Clone, Copy)]
enum Response {
    None,
    /// 48-bit response without CRC or index check (R3).
    R3,
    /// 48-bit response with CRC and index check (R1, R6, R7).
    R1,
    /// 48-bit response with busy signal (R1b).
    R1b,
    /// 136-bit response (R2).
    R2,
}

impl Response {
    fn flags(self) -> u16 {
        match self {
            Self::None => 0,
            Self::R3 => 2,
            Self::R1 => 2 | CRC_CHECK | INDEX_CHECK,
            Self::R1b => 3 | CRC_CHECK | INDEX_CHECK,
            Self::R2 => 1 | CRC_CHECK,
        }
    }
}

pub struct Drive {
    registers: Registers,
    /// SDHC, SDXC and SDUC cards address data by 512-byte sectors instead of bytes.
    high_capacity: bool,
}

/// Finds the SD cards on one controller.
///
/// # Safety
/// No other driver may use this device.
pub unsafe fn find_disks(device: &Device, add: &mut impl FnMut(Result<Disk, &'static str>)) {
    let info = device.read(SLOT_INFO);
    let first_bar = (info & 0x07) as u8;
    let slots = ((info >> 4) & 0x07) as u8 + 1;
    let last_bar = first_bar.saturating_add(slots).min(6);

    for bar in first_bar..last_bar {
        // SAFETY: the caller promises that the device is ours, and each slot
        // has its own register range.
        let result = unsafe {
            let registers = match device.open(bar) {
                Ok(registers) => registers,
                Err(problem) => {
                    add(Err(problem));
                    continue;
                }
            };
            open_slot(registers)
        };
        if let Some(disk) = result.transpose() {
            add(disk);
        }
    }
}

/// Starts the card in a slot. Returns `Ok(None)` if the slot is empty.
///
/// # Safety
/// No other driver may use these registers.
unsafe fn open_slot(registers: Registers) -> Result<Option<Disk>, &'static str> {
    // SAFETY: the caller promises that the registers are ours, and everything
    // written here follows the SDHCI and SD Physical Layer specifications.
    unsafe {
        if !reset(&registers, RESET_ALL) {
            return Err("the controller does not reset");
        }
        let capabilities = registers.read(CAPABILITIES);
        let version = registers.read_part::<u16>(HOST_VERSION) & 0xFF;

        // Turn on bus power at the highest voltage the controller supports.
        let voltage = if capabilities & SUPPORTS_3_3V != 0 {
            VOLTAGE_3_3V
        } else if capabilities & SUPPORTS_3_0V != 0 {
            VOLTAGE_3_0V
        } else if capabilities & SUPPORTS_1_8V != 0 {
            VOLTAGE_1_8V
        } else {
            return Err("the controller does not support a usable voltage");
        };
        registers.write_part::<u8>(POWER_CONTROL, voltage | SD_BUS_POWER);
        task::sleep(10);

        if !task::poll_for(50, || {
            registers.read(PRESENT_STATE) & CARD_STATE_STABLE != 0
        }) || registers.read(PRESENT_STATE) & CARD_INSERTED == 0
        {
            return Ok(None);
        }

        // Start at 400 kHz or slower while identifying the card.
        if !set_clock(&registers, capabilities, version, 400_000) {
            return Err("the clock does not start");
        }
        registers.write_part::<u8>(TIMEOUT_CONTROL, 0x0E);
        // Enable status bits so we can poll them, while keeping PCI interrupts off.
        registers.write_part::<u16>(NORMAL_INT_ENABLE, 0x00FF);
        registers.write_part::<u16>(ERROR_INT_ENABLE, 0xFFFF);
        registers.write_part::<u16>(NORMAL_INT_SIGNAL, 0);
        registers.write_part::<u16>(ERROR_INT_SIGNAL, 0);
        registers.write_part::<u16>(NORMAL_INT_STATUS, 0xFFFF);
        registers.write_part::<u16>(ERROR_INT_STATUS, 0xFFFF);

        let mut drive = Drive {
            registers,
            high_capacity: false,
        };

        // CMD0: reset the card to idle state.
        drive.command(0, 0, Response::None, None)?;

        // CMD8: check whether the card follows SD 2.0 or newer.
        let is_v2 = match drive.command(8, 0x0000_01AA, Response::R1, None) {
            Ok(response) => response[0] & 0xFF == 0xAA,
            Err(_) => {
                drive.reset_lines();
                false
            }
        };

        // Repeat CMD55 + ACMD41 until the card finishes powering up.
        let arg = if is_v2 { 0x40FF_8000 } else { 0x00FF_8000 };
        let mut ready_ocr = None;
        for _ in 0..100 {
            drive.command(55, 0, Response::R1, None)?;
            let ocr = drive.command(41, arg, Response::R3, None)?[0];
            if ocr & (1 << 31) != 0 {
                ready_ocr = Some(ocr);
                break;
            }
            task::sleep(10);
        }
        let ocr = ready_ocr.ok_or("the card does not get ready")?;
        drive.high_capacity = is_v2 && (ocr & (1 << 30) != 0);

        // CMD2: read the card identification (CID) for its product name.
        let cid = drive.command(2, 0, Response::R2, None)?;
        let model = parse_model(&cid);

        // CMD3: ask the card for its relative address (RCA).
        let rca = drive.command(3, 0, Response::R1, None)?[0] & 0xFFFF_0000;

        // CMD9: read the card-specific data (CSD) for its size.
        let csd = drive.command(9, rca, Response::R2, None)?;
        let sectors = parse_sectors(&csd).ok_or("it has an unknown size format")?;

        // Speed up to the standard 25 MHz clock now that identification is done.
        let _ = set_clock(&drive.registers, capabilities, version, 25_000_000);

        // CMD7: select the card so it accepts read and write commands.
        drive.command(7, rca, Response::R1b, None)?;

        // CMD16: set the block length to 512 bytes (needed for SDSC cards).
        if !drive.high_capacity {
            drive.command(16, SECTOR_SIZE as u32, Response::R1, None)?;
        }

        let page = SharedPage::new(true)?;
        let properties = Properties {
            model,
            sectors,
            sector_size: SECTOR_SIZE,
        };
        Disk::new(super::Drive::Sd(drive), properties, page).map(Some)
    }
}

/// # Safety
/// The registers must belong to an SDHCI slot owned by this driver.
unsafe fn reset(registers: &Registers, mask: u8) -> bool {
    // SAFETY: the caller promises ownership of the slot.
    unsafe { registers.write_part::<u8>(SOFTWARE_RESET, mask) };
    task::poll_for(100, || {
        registers.read_part::<u8>(SOFTWARE_RESET) & mask == 0
    })
}

/// Configures the SD clock to at most `target_hz`.
///
/// # Safety
/// The registers must belong to an SDHCI slot owned by this driver.
unsafe fn set_clock(
    registers: &Registers,
    capabilities: u32,
    version: u16,
    target_hz: u32,
) -> bool {
    // SAFETY: the caller promises ownership of the slot.
    unsafe {
        registers.write_part::<u16>(CLOCK_CONTROL, 0);
        let base_mhz = if version >= 2 {
            (capabilities >> 8) & 0xFF
        } else {
            (capabilities >> 8) & 0x3F
        };
        let divider: u16 = if base_mhz == 0 {
            // Fall back to a conservative divider when the controller does not report base clock.
            128
        } else {
            let base_hz = base_mhz * 1_000_000;
            let needed = base_hz.div_ceil(target_hz);
            if version >= 2 {
                // SDHCI v3+ divided clock mode: frequency = base / (2 * N).
                needed.div_ceil(2).clamp(1, 0x3FF) as u16
            } else {
                // SDHCI v1/v2: divider must be a power of two (or 0 for base clock).
                let mut div = 1u32;
                while div < needed && div < 256 {
                    div *= 2;
                }
                (div / 2) as u16
            }
        };

        let value = (divider & 0xFF) << 8 | ((divider >> 8) & 0x03) << 6 | INTERNAL_CLOCK_ENABLE;
        registers.write_part::<u16>(CLOCK_CONTROL, value);
        if !task::poll_for(100, || {
            registers.read_part::<u16>(CLOCK_CONTROL) & INTERNAL_CLOCK_STABLE != 0
        }) {
            return false;
        }
        registers.write_part::<u16>(CLOCK_CONTROL, value | SD_CLOCK_ENABLE);
        true
    }
}

/// Extracts bits `[high:low]` from a 136-bit SDHCI R2 response.
///
/// SDHCI omits the trailing CRC7 and end bit, so bit `i` of the SD response sits
/// at bit `i - 8` of the four response registers.
fn r2_bits(response: &[u32; 4], low: u32, high: u32) -> u64 {
    let mut value = 0u64;
    for bit in (low..=high).rev() {
        let shifted = bit - 8;
        let word = (shifted / 32) as usize;
        let offset = shifted % 32;
        value = (value << 1) | u64::from((response[word] >> offset) & 1);
    }
    value
}

/// Reads the 5-character product name from a card's CID response.
fn parse_model(cid: &[u32; 4]) -> Text {
    let chars = (0..5).map(|i| {
        let low = 103 - (i * 8 + 7);
        let high = 103 - (i * 8);
        r2_bits(cid, low, high) as u8 as char
    });
    let text = Text::new(chars);
    if text.is_empty() {
        Text::new("SD Card".chars())
    } else {
        text
    }
}

/// Computes the number of 512-byte sectors from a card's CSD response.
fn parse_sectors(csd: &[u32; 4]) -> Option<u64> {
    let structure = r2_bits(csd, 126, 127);
    match structure {
        // CSD v1.0 (SDSC).
        0 => {
            let read_bl_len = r2_bits(csd, 80, 83);
            let c_size = r2_bits(csd, 62, 73);
            let c_size_mult = r2_bits(csd, 47, 49);
            let bytes = (c_size + 1)
                .checked_shl(u32::try_from(c_size_mult + 2).ok()?)?
                .checked_shl(u32::try_from(read_bl_len).ok()?)?;
            Some(bytes / SECTOR_SIZE as u64)
        }
        // CSD v2.0 (SDHC/SDXC).
        1 => {
            let c_size = r2_bits(csd, 48, 69);
            c_size.checked_add(1)?.checked_mul(1024)
        }
        // CSD v3.0 (SDUC).
        2 => {
            let c_size = r2_bits(csd, 48, 75);
            c_size.checked_add(1)?.checked_mul(1024)
        }
        _ => None,
    }
}

impl Drive {
    fn reset_lines(&self) {
        // SAFETY: the registers belong to this drive.
        unsafe {
            reset(&self.registers, RESET_CMD | RESET_DAT);
            self.registers.write_part::<u16>(NORMAL_INT_STATUS, 0xFFFF);
            self.registers.write_part::<u16>(ERROR_INT_STATUS, 0xFFFF);
        }
    }

    fn wait_ready(&self, mask: u32) -> Result<(), Failure> {
        task::poll_for(1000, || self.registers.read(PRESENT_STATE) & mask == 0)
            .then_some(())
            .ok_or(Failure::NoAnswer)
    }

    fn command(
        &self,
        index: u16,
        argument: u32,
        response: Response,
        transfer_mode: Option<u16>,
    ) -> Result<[u32; 4], Failure> {
        let wait_mask = if transfer_mode.is_some() || matches!(response, Response::R1b) {
            CMD_INHIBIT | DAT_INHIBIT
        } else {
            CMD_INHIBIT
        };
        self.wait_ready(wait_mask)?;

        // SAFETY: the caller ensures command parameters are valid for the SD protocol.
        unsafe {
            self.registers.write_part::<u16>(NORMAL_INT_STATUS, 0xFFFF);
            self.registers.write_part::<u16>(ERROR_INT_STATUS, 0xFFFF);
            self.registers.write(ARGUMENT, argument);
            if let Some(mode) = transfer_mode {
                self.registers.write_part::<u16>(TRANSFER_MODE, mode);
            }
            let data_bit = if transfer_mode.is_some() {
                DATA_PRESENT
            } else {
                0
            };
            let cmd = (index & 0x3F) << 8 | data_bit | response.flags();
            self.registers.write_part::<u16>(COMMAND, cmd);
        }

        let done = task::poll_for(5000, || {
            let status = self.registers.read_part::<u16>(NORMAL_INT_STATUS);
            status & (CMD_COMPLETE | ERROR_INTERRUPT) != 0
        });
        if !done {
            self.reset_lines();
            return Err(Failure::NoAnswer);
        }
        let status = self.registers.read_part::<u16>(NORMAL_INT_STATUS);
        if status & ERROR_INTERRUPT != 0 {
            self.reset_lines();
            return Err(Failure::Refused);
        }
        // SAFETY: clears the latched completion flag.
        unsafe {
            self.registers
                .write_part::<u16>(NORMAL_INT_STATUS, CMD_COMPLETE)
        };

        let result = [
            self.registers.read(RESPONSE),
            self.registers.read(RESPONSE + 4),
            self.registers.read(RESPONSE + 8),
            self.registers.read(RESPONSE + 12),
        ];

        // For R1b commands without data (e.g. CMD7, CMD12), wait for transfer complete.
        if matches!(response, Response::R1b) && transfer_mode.is_none() {
            let finished = task::poll_for(5000, || {
                let status = self.registers.read_part::<u16>(NORMAL_INT_STATUS);
                status & (TRANSFER_COMPLETE | ERROR_INTERRUPT) != 0
            });
            if !finished {
                self.reset_lines();
                return Err(Failure::NoAnswer);
            }
            let status = self.registers.read_part::<u16>(NORMAL_INT_STATUS);
            if status & ERROR_INTERRUPT != 0 {
                self.reset_lines();
                return Err(Failure::Refused);
            }
            // SAFETY: clears the latched transfer completion flag.
            unsafe {
                self.registers
                    .write_part::<u16>(NORMAL_INT_STATUS, TRANSFER_COMPLETE);
            }
        }

        Ok(result)
    }

    fn wait_for_buffer(&self, flag: u16) -> Result<(), Failure> {
        let ready = task::poll_for(5000, || {
            let status = self.registers.read_part::<u16>(NORMAL_INT_STATUS);
            status & (flag | ERROR_INTERRUPT) != 0
        });
        if !ready {
            self.reset_lines();
            return Err(Failure::NoAnswer);
        }
        let status = self.registers.read_part::<u16>(NORMAL_INT_STATUS);
        if status & ERROR_INTERRUPT != 0 {
            self.reset_lines();
            return Err(Failure::Refused);
        }
        // SAFETY: clears the buffer ready flag before reading or writing the port.
        unsafe { self.registers.write_part::<u16>(NORMAL_INT_STATUS, flag) };
        Ok(())
    }

    fn wait_transfer_complete(&self) -> Result<(), Failure> {
        let done = task::poll_for(5000, || {
            let status = self.registers.read_part::<u16>(NORMAL_INT_STATUS);
            status & (TRANSFER_COMPLETE | ERROR_INTERRUPT) != 0
        });
        if !done {
            self.reset_lines();
            return Err(Failure::NoAnswer);
        }
        let status = self.registers.read_part::<u16>(NORMAL_INT_STATUS);
        if status & ERROR_INTERRUPT != 0 {
            self.reset_lines();
            return Err(Failure::Refused);
        }
        // SAFETY: clears the latched transfer completion flag.
        unsafe {
            self.registers
                .write_part::<u16>(NORMAL_INT_STATUS, TRANSFER_COMPLETE);
        }
        Ok(())
    }
}

impl Driver for Drive {
    fn kind(&self) -> &'static str {
        "SD  "
    }

    fn transfer(
        &mut self,
        sector: u64,
        sectors: u16,
        page: &SharedPage,
        direction: Direction,
    ) -> Result<(), Failure> {
        let address = if self.high_capacity {
            u32::try_from(sector).map_err(|_| Failure::Refused)?
        } else {
            let bytes = sector
                .checked_mul(SECTOR_SIZE as u64)
                .ok_or(Failure::Refused)?;
            u32::try_from(bytes).map_err(|_| Failure::Refused)?
        };

        let multi = sectors > 1;
        let cmd_index = match (direction, multi) {
            (Direction::Read, false) => 17,
            (Direction::Read, true) => 18,
            (Direction::Write, false) => 24,
            (Direction::Write, true) => 25,
        };
        let mut mode = match direction {
            Direction::Read => DIRECTION_READ,
            Direction::Write => 0,
        };
        if multi {
            mode |= MULTI_BLOCK | BLOCK_COUNT_ENABLE;
        }

        // SAFETY: the registers belong to this drive and `sectors` fits inside `page`.
        unsafe {
            self.registers
                .write_part::<u16>(BLOCK_SIZE, SECTOR_SIZE as u16);
            self.registers.write_part::<u16>(BLOCK_COUNT, sectors);
        }

        self.command(cmd_index, address, Response::R1, Some(mode))?;

        let words_per_sector = SECTOR_SIZE / 4;
        for block in 0..usize::from(sectors) {
            let base = block * SECTOR_SIZE;
            match direction {
                Direction::Read => {
                    self.wait_for_buffer(BUFFER_READ_READY)?;
                    for i in 0..words_per_sector {
                        let word = self.registers.read(BUFFER_DATA);
                        page.write::<u32>(base + i * 4, word);
                    }
                }
                Direction::Write => {
                    self.wait_for_buffer(BUFFER_WRITE_READY)?;
                    for i in 0..words_per_sector {
                        let word = page.read::<u32>(base + i * 4);
                        // SAFETY: writing to the data port transfers the next 4 bytes to the card.
                        unsafe { self.registers.write(BUFFER_DATA, word) };
                    }
                }
            }
        }

        self.wait_transfer_complete()?;
        if multi {
            self.command(12, 0, Response::R1b, None)?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<(), Failure> {
        self.wait_ready(DAT_INHIBIT)
    }
}
