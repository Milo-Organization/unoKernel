# unoKernel 1.6.0

unoKernel now runs Android apps, takes care of the battery of a laptop, and is a lot faster. The desktop, [miloExperience Philly](https://github.com/Milo-Organization/miloExperienceDE), makes use of all of this.

This is still an early version for developers. It has never run on real hardware.

## What's new

- **Android apps.** The kernel starts `.apk` files like other programs. A new runtime, written from scratch, runs their code and draws their screens, without a copy of Android. Simple apps work, but no apps yet that need Google Play services, Jetpack Compose or code for ARM processors.
- **Battery.** The settings have a page for it: how long it lasts, the last day, and how worn it is. A power saver makes the processors slower and turns on by itself at 20%. At 2%, the kernel turns the device off, so that the files are safe.
- **Speed.** Text, soft shapes, copying memory and numbers with a point use the vector registers of the processor, which makes them several times faster. Programs wake up on the millisecond instead of with the next tick, answers from the network arrive sooner, and processors sleep longer when there is nothing to do.
- **Typing.** There are 44 keyboard layouts instead of 15, also for Cyrillic, Greek, Hebrew, Arabic, Persian, Thai, Armenian and Georgian letters. Windows+Space goes from one to another.
- **Languages.** Windows show text in most languages of Europe, and in Chinese, Japanese, Korean, Arabic, Persian, Hebrew, Thai, Vietnamese and more. Hebrew and Arabic go from right to left.

## For developers

- The system calls of 1.5.0 are all still there, unchanged.
- `uno::system` has the batteries, the last day of the battery, and the power saver.
- Threads of one program can play sound at the same time, and find out how much of it is still to be heard.
- The code has a new order. `shared` is what the kernel and programs both use, and `shared/src/abi/` describes the system calls.

## Known limits

- Tested only in QEMU, not on real hardware. Batteries, touchpads and the AX200 were only simulated, and the installer has only met virtual disks.
- The encryption (TLS, Wi-Fi, passwords and Tailscale) is new, and no expert has looked at it yet. Do not trust it with anything important.
- Files on the disk are not encrypted.
- No TLS 1.2, and no IPv6.
- Nothing to write Chinese, Japanese, Korean or Vietnamese with, only to read them. No Indian scripts and no colored emoji.
- Tailscale has only been tested with a simulated network, and with the real server up to the link for signing in.
- Wi-Fi needs Intel's firmware, which is not included. The README says where it goes. Hidden networks and those with only WPA3 do not work.
- No real sleep (S3), no graphics acceleration, and no control over the brightness of the screen.
- The kernel itself runs on one core at a time.

## Try it

**In QEMU:** install [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/), then run:

    git clone --branch 1.6.0 https://github.com/Milo-Organization/unoKernel.git
    cd unoKernel
    powershell -ExecutionPolicy Bypass -File tools\run.ps1

**On a PC, at your own risk:** unpack `unokernel-1.6.0.zip` onto an empty USB stick formatted as FAT32, turn off Secure Boot, and start from the stick. Type `poweroff` when you are done.

For the desktop, build miloExperienceDE and follow its README.

unoKernel only writes to partitions that are marked as its own, to USB sticks and SD cards when you change files on them, and to free space when you install it. `SHA256SUMS` lists the checksums of the attached files.

## License

Apache License 2.0. If you share unoKernel or something based on it, keep the credit in `NOTICE`.

## Contributors

- @rigatoni534: main developer
- @eggdogo: SD card support
