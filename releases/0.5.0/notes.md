# unoKernel 0.5.0

unoKernel now uses all cores and all memory of a PC, works with many more Ethernet cards, and lets programs use the internet.

This is still an early version for developers.

## What's new

- **All cores.** Programs run at the same time on up to 64 processor threads.
- **More memory.** Programs can use all memory that is free, and give it back. unoFS can use 2 TiB of a partition instead of 4 GiB, and up to 64 tasks can run instead of 16.
- **More Ethernet cards.** There are new drivers for Realtek cards (RTL8139C+, RTL8168 and RTL8125) and for newer ones by Intel (igb, I225 and I226).
- **Names.** `lookup` finds the address of a name. The kernel remembers answers, and asks a second name server if the first one is silent.
- **Connections.** Programs can connect to other devices with TCP, wait for others to connect, and send messages with UDP.

There are two new programs: `fetch` gets pages and files from the web, and `serve` lets other devices see your files with a web browser.

## For developers

- Programs for 0.4.0 still work.
- The `uno` library has `Connection`, `Listener` and `Port` in its `network` module.
- `uno::Heap` lets programs use `Vec`, `String` and everything else from `alloc`.
- The part of Wi-Fi that does not depend on the card is there and tested with a simulated access point, including WPA2. There is no driver for a real card yet.

## Known limits

- Tested only in QEMU, not on real hardware. QEMU cannot imitate RTL8168, RTL8125, I210, I225 and I226, so their drivers have never run.
- Wi-Fi does not work yet.
- No `https`, and no IPv6.
- The kernel itself runs on one core at a time.
- USB needs an xHCI controller, which most PCs since about 2015 have.
- All programs can use all files.
- Support for 5-level page tables, which some newer PCs use, has never been run.

## Coming from 0.4.0

Files stay where they are. If the partition is larger than 4 GiB, unoFS uses the rest of it from now on. Version 0.4.0 may call such a partition damaged after that, so do not go back.

## Try it

**In QEMU:** install [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/), then run:

    git clone --branch 0.5.0 https://github.com/Milo-Organization/unoKernel.git
    cd unoKernel
    powershell -ExecutionPolicy Bypass -File tools\run.ps1

**On a PC, at your own risk:** unpack `unokernel-0.5.0.zip` onto an empty USB stick formatted as FAT32, turn off Secure Boot, and start from the stick. Type `poweroff` when you are done.

unoKernel only writes to partitions that are marked as its own, so other data on your disks is not touched. Without such a partition, everything but files works.

`SHA256SUMS` lists the checksums of the attached files.

## License

Apache License 2.0. If you share unoKernel or something based on it, keep the credit in `NOTICE`.

## Contributors

- @rigatoni534: main developer
- @WeWaffles: secondary developer
