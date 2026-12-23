# unoKernel 0.2.0

unoKernel now runs on its own page tables instead of the ones the firmware left behind. That gives it real memory protection, and more memory to use.

This is still an early version for developers. It boots and reports what it finds, but it cannot run programs or take keyboard input yet.

## What's new

- **Memory protection.** Kernel code cannot be overwritten, and data cannot be run as code.
- **Null pointers are caught.** Nothing is mapped at address 0, so using a null pointer is always an error.
- **Stack overflows are caught.** The kernel stops with `the kernel stack is full` instead of silently overwriting other memory.
- **More usable memory.** The kernel takes back what the firmware was using. In a virtual machine with 256 MiB, 248 MiB is now usable instead of 201 MiB.
- **Clearer crash reports.** A page fault now says what was attempted, where, and why it was not allowed.
- **Faster drawing on real hardware, in theory.** Screen memory now uses write combining. QEMU cannot show the difference.

## For developers

- The self tests now try forbidden reads, writes and code, to check that the CPU blocks them.
- `tools/run.ps1` also runs on Linux.
- GitHub tests every push, and drafts a release when a commit asks for one.

## Known limits

- Tested only in QEMU, not on real hardware.
- Support for 5-level page tables, which some newer PCs use, has never been run.
- Uses one CPU core, with interrupts turned off.

## Try it

**In QEMU:** install [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/), then run:

    git clone --branch 0.2.0 https://github.com/Milo-Organization/unoKernel.git
    cd unoKernel
    powershell -ExecutionPolicy Bypass -File tools\run.ps1

**On a PC, at your own risk:** unpack `unokernel-0.2.0.zip` onto an empty USB stick formatted as FAT32, turn off Secure Boot, and start from the stick. unoKernel has no disk drivers, so it does not touch your drives. Hold the power button to turn the PC off afterwards.

`SHA256SUMS` lists the checksums of the attached files.

## License

Apache License 2.0. If you share unoKernel or something based on it, keep the credit in `NOTICE`.

## Contributors

- @rigatoni534: main developer
- @WeWaffles: secondary developer
