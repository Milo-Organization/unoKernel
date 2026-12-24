# unoKernel 0.4.0

unoKernel now has files and folders, sound, mice and networks, and can start programs by itself.

This is still an early version for developers.

## What's new

- **unoFS**, a file system of its own, with nested folders. It notices damaged data, and survives power failures. Try `ls`, `cd`, `mkdir`, `read` and `write`.
- **A logo and a loading bar** while the kernel starts. Systems can use their own logo by adding a `logo.png`.
- **Autostart.** The commands in `autostart.txt` run when the kernel starts. A key press skips them.
- **USB drives**, next to SATA and NVMe disks. They can be plugged in at any time.
- **Mice**, on USB and PS/2.
- **Sound** with Intel HD Audio, which most PCs have. Several programs can play at once. Try `beep` and `volume`.
- **Networks.** `ping` checks if another device answers, by address or name. This works with many cards by Intel, and with USB adapters that follow the CDC Ethernet standard.

There is a new program, too: `tune` plays a short tune.

## For developers

- **Programs have to be built again.** The system calls for numbered storage blocks are gone, and files replace them. The `uno` library has the new modules `files`, `sound`, `mouse` and `network`.
- `tools/run.ps1` can add programs with `-Program`, start them with `-Autostart`, and replace the logo with `-Logo`.
- The source is sorted into folders.

## Known limits

- Tested only in QEMU, not on real hardware.
- USB needs an xHCI controller, which most PCs since about 2015 have.
- There is no Wi-Fi, and no driver for built-in network cards by other makers, such as Realtek.
- Networks are only for ping and looking up names so far. There is no TCP.
- All programs can use all files.
- unoFS uses at most 4 GiB of a partition.
- Uses one CPU core.
- Support for 5-level page tables, which some newer PCs use, has never been run.

## Coming from 0.3.0

Data that programs stored with 0.3.0 stays on the disk, but 0.4.0 cannot read it. To use the partition for files, type `format yes`. That deletes the old data.

## Try it

**In QEMU:** install [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/), then run:

    git clone --branch 0.4.0 https://github.com/Milo-Organization/unoKernel.git
    cd unoKernel
    powershell -ExecutionPolicy Bypass -File tools\run.ps1

**On a PC, at your own risk:** unpack `unokernel-0.4.0.zip` onto an empty USB stick formatted as FAT32, turn off Secure Boot, and start from the stick. Type `poweroff` when you are done.

unoKernel only writes to partitions that are marked as its own, so other data on your disks is not touched. Without such a partition, everything but files works.

`SHA256SUMS` lists the checksums of the attached files.

## License

Apache License 2.0. If you share unoKernel or something based on it, keep the credit in `NOTICE`.

## Contributors

- @rigatoni534: main developer
- @WeWaffles: secondary developer
