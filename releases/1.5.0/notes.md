# unoKernel 1.5.0

This is the biggest release so far. unoKernel now has everything that a desktop needs: windows, users, USB sticks, secure connections, and an installer. The desktop itself is [miloExperience Philly](https://github.com/Milo-Organization/miloExperienceDE), which runs on top of it.

This is still an early version for developers. It has never run on real hardware.

## What's new

- **Windows.** Programs can open windows, and the library gives them smooth text, icons, soft shapes, colors and widgets. A terminal, a file manager, a text editor and settings come with the kernel.
- **Users and sudo.** Everyone has a folder and can have a password. Programs may only do what their user may do, and have to ask for root. You can also take the network, sound or files away from single programs.
- **USB sticks and SD cards** with FAT or exFAT open in `/drives`. exFAT can only be read. There is a new driver for SD card readers, by @eggdogo.
- **An installer.** `setup` puts the kernel on a built-in disk, next to other systems. It only uses space that belongs to no partition.
- **Python.** `python` runs programs in Python. It is written from scratch for this kernel, with about 70 of the common modules.
- **Android apps.** The kernel starts `.apk` files like other programs. A new runtime, written from scratch, runs their code and draws their screens, without a copy of Android. Simple apps work, but no apps yet that need Google Play services, Jetpack Compose or code for ARM processors.
- **Tailscale.** `tailscale up` connects the device to your Tailscale network.
- **Secure connections.** Programs can use TLS 1.3, and `fetch` knows `https://`.
- **Laptops.** The settings have a page for the battery: how long it lasts, the last day, and how worn it is. A power saver turns on by itself at 20%, and an empty battery turns the device off before anything breaks. The kernel reacts to the power button and the lid, and has a light sleep. There are drivers for precision touchpads and for the Intel AX200 Wi-Fi card.
- **Speed.** Text, soft shapes, copying memory and numbers with a point use the vector registers of the processor, which makes them several times faster. Programs wake up on the millisecond instead of with the next tick, answers from the network arrive sooner, and processors sleep longer when there is nothing to do.
- **Typing.** There are 44 keyboard layouts, also for Cyrillic, Greek, Hebrew, Arabic, Persian, Thai, Armenian and Georgian letters. Windows+Space goes from one to another.
- **Languages.** Windows show text in most languages of Europe, and in Chinese, Japanese, Korean, Arabic, Persian, Hebrew, Thai, Vietnamese and more. Hebrew and Arabic go from right to left.

## For developers

- The system calls of 0.5.0 are still there, but programs now work for a user. What needed no permission before can fail, such as changing files at the top.
- The `uno` library has new modules for windows, drawing, text, widgets, threads, TLS, users, settings of the system, and network tunnels. Threads of one program can play sound at the same time, and find out how much of it is still to be heard.
- `src/abi.rs` describes the new system calls.

## Known limits

- Tested only in QEMU, not on real hardware. The drivers for the AX200 and for touchpads have only met simulated devices, and the installer only virtual disks.
- The encryption (TLS, Wi-Fi, passwords and Tailscale) is new, and no expert has looked at it yet. Do not trust it with anything important.
- Files on the disk are not encrypted.
- No TLS 1.2, and no IPv6.
- Nothing to write Chinese, Japanese, Korean or Vietnamese with, only to read them. No Indian scripts and no colored emoji.
- Tailscale has only been tested with a simulated network, and with the real server up to the link for signing in.
- Wi-Fi needs Intel's firmware, which is not included. The README says where it goes. Hidden networks and those with only WPA3 do not work.
- No real sleep (S3), no graphics acceleration, and no control over the brightness of the screen.
- The kernel itself runs on one core at a time.

## Coming from 0.5.0

Your files move into the folder of the first user, `/users/User`. Version 0.5.0 knows nothing about users, so do not go back after that.

`format` and changes to `autostart.txt` now need `sudo`.

## Try it

**In QEMU:** install [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/), then run:

    git clone --branch 1.5.0 https://github.com/Milo-Organization/unoKernel.git
    cd unoKernel
    powershell -ExecutionPolicy Bypass -File tools\run.ps1

**On a PC, at your own risk:** unpack `unokernel-1.5.0.zip` onto an empty USB stick formatted as FAT32, turn off Secure Boot, and start from the stick. Type `poweroff` when you are done.

For the desktop, build miloExperienceDE and follow its README.

unoKernel only writes to partitions that are marked as its own, to USB sticks and SD cards when you change files on them, and to free space when you install it. `SHA256SUMS` lists the checksums of the attached files.

## License

Apache License 2.0. If you share unoKernel or something based on it, keep the credit in `NOTICE`.

## Contributors

- @rigatoni534: main developer
- @WeWaffles: secondary developer
- @eggdogo: SD card support
