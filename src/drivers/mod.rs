//! Drivers for devices.
//!
//! They are for whole kinds of devices that follow a standard, not for certain
//! models. The rest of the kernel only sees disks, keys, a pointer, sound and
//! network cards, no matter which driver is behind them.

pub mod disk;
pub mod hid;
pub mod i2c;
pub mod network;
pub mod pci;
pub mod ps2;
pub mod serial;
pub mod sound;
pub mod usb;
