# unoKernel

The kernel used in the miloOS project, by [Milo Organization](https://github.com/Milo-Organization).

unoKernel is written from scratch in Rust for 64-bit x86 PCs with UEFI firmware. It is not based on Linux, GNU or any other kernel, and it uses no third-party libraries.

## Status

Early days. unoKernel boots, but it cannot run programs yet. So far it can:

- start directly from UEFI firmware, without a separate boot loader
- take over the machine from the firmware
- print text to the screen, in its own font, and to the serial port
- catch CPU exceptions and report what went wrong
- keep track of free physical memory and hand it out in 4 KiB frames
- run on its own page tables, which stop code from being changed, data from being executed, and stacks from overflowing unnoticed
- keep time with a timer interrupt, 100 times per second
- take input from a PS/2 keyboard and show what you type (US layout)

It has only been tested in QEMU, not on real hardware. USB keyboards do not work yet, unless the firmware makes them look like PS/2 ones.

## Building and running

You need [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/). Rustup downloads the right compiler version by itself. The script below is for Windows PowerShell.

```powershell
git clone https://github.com/Milo-Organization/unoKernel.git
cd unoKernel
powershell -ExecutionPolicy Bypass -File tools\run.ps1
```

Add `-Release` for an optimized build, or `-Test` to run the self tests without a window.

The script also runs on Linux with PowerShell 7. On Ubuntu, install `qemu-system-x86` and `ovmf`.

## Source layout

| Path | What it does |
| --- | --- |
| `src/main.rs` | Startup, self tests and the panic handler |
| `src/uefi.rs` | Talks to the firmware and shuts it down |
| `src/cpu/` | Page tables, segments, exceptions, interrupts, the timer and I/O ports |
| `src/acpi.rs` | Finds the interrupt controllers and clocks |
| `src/keyboard.rs` | PS/2 keyboard |
| `src/frames.rs` | Physical memory allocator |
| `src/screen.rs`, `src/screen/font.rs` | Text on the screen |
| `src/serial.rs`, `src/log.rs` | Serial port, `print!` and `println!` |
| `src/sync.rs` | Locks and boot-time globals |
| `tools/run.ps1` | Builds the kernel and boots it in QEMU |

## Making a release

1. Set the new version in `Cargo.toml`, and build once so that `Cargo.lock` follows.
2. Write the notes in `releases/<version>/notes.md`. Any other file in that folder is attached to the release.
3. Commit with a line like this in the commit message, and push to `main`:

   ```text
   Release: 0.2.0
   ```

GitHub then tests the kernel, builds it, and drafts the release. Look it over on the [releases page](https://github.com/Milo-Organization/unoKernel/releases) and publish it from there.

## License

unoKernel is licensed under the [Apache License 2.0](LICENSE). You can use, change and share it, including commercially. If you distribute it or something based on it, include the license, keep the existing copyright notices, state which files you changed, and carry over the credit in [NOTICE](NOTICE).

## Contributors
rigatoni534 - Main developer

WeWaffles - Secondary developer
