# unoKernel 0.3.0

unoKernel now has a command prompt, runs programs and can store data on disks.

This is still an early version for developers.

## What's new

- **A command prompt.** Type `help` for a list. `sysinfo` describes the device, `poweroff` turns it off, and `reboot` can restart the kernel, another system, its recovery or the UEFI settings.
- **Programs.** Each one has its own memory and cannot reach the kernel's. If a program crashes, everything else keeps running. Ctrl+C stops one.
- **Multitasking.** Programs take turns, and can run in the background.
- **Storage.** Programs can keep data on SATA and NVMe disks.
- **USB keyboards.** They also work behind hubs, and can be plugged in at any time. PS/2 keyboards work too.
- **A clock and a timer**, for the time, waiting and taking turns.

Three small programs are included: `hello`, `count` and `note`.

## For developers

- The `uno` library makes it easy to write programs in Rust. The README shows how.
- `src/abi.rs` describes the system calls. They can still change between versions.
- `tools/run.ps1` gives the virtual machine a disk of its own for storage.

## Known limits

- Tested only in QEMU, not on real hardware.
- USB needs an xHCI controller, which most PCs since about 2015 have.
- There are no drivers for USB drives, mice, sound or networks yet.
- All programs share the storage, and nothing keeps them from changing each other's data.
- Uses one CPU core.
- Support for 5-level page tables, which some newer PCs use, has never been run.

## Try it

**In QEMU:** install [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/), then run:

    git clone --branch 0.3.0 https://github.com/Milo-Organization/unoKernel.git
    cd unoKernel
    powershell -ExecutionPolicy Bypass -File tools\run.ps1

**On a PC, at your own risk:** unpack `unokernel-0.3.0.zip` onto an empty USB stick formatted as FAT32, turn off Secure Boot, and start from the stick. Type `poweroff` when you are done.

unoKernel only writes to partitions that are marked as its own, so other data on your disks is not touched. Without such a partition, everything but storage works.

`SHA256SUMS` lists the checksums of the attached files.

## License

Apache License 2.0. If you share unoKernel or something based on it, keep the credit in `NOTICE`.

## Contributors

- @rigatoni534: main developer
- @WeWaffles: secondary developer
