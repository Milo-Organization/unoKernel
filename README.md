# unoKernel

The kernel used in the miloOS project, by [Milo Organization](https://github.com/Milo-Organization).

unoKernel is written from scratch in Rust for 64-bit x86 PCs with UEFI firmware. It is not based on Linux, GNU or any other kernel, and it uses no third-party libraries.

## Status

Early days, but unoKernel boots to a command prompt and runs programs. So far it can:

- start directly from UEFI firmware, without a separate boot loader
- take over the machine from the firmware
- print text to the screen, in its own font, and to the serial port
- catch CPU exceptions and report what went wrong
- keep track of free physical memory and hand it out in 4 KiB frames
- run on its own page tables, which stop code from being changed, data from being executed, and stacks from overflowing unnoticed
- keep time with a timer interrupt, 100 times per second
- take input from USB keyboards, also behind hubs or plugged in later, and from PS/2 ones (US layout)
- run programs that are separate from the kernel, each with its own memory, so that one that crashes does not take anything else with it
- run several programs at once, by letting them take turns
- store data for programs on SATA and NVMe disks
- run commands at a prompt, including turning the device off and restarting it

It has only been tested in QEMU, not on real hardware. It uses one processor, and it has no drivers for USB drives, mice, sound or networks yet.

## Building and running

You need [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/). Rustup downloads the right compiler version by itself. The script below is for Windows PowerShell.

```powershell
git clone https://github.com/Milo-Organization/unoKernel.git
cd unoKernel
powershell -ExecutionPolicy Bypass -File tools\run.ps1
```

Add `-Release` for an optimized build, or `-Test` to run the self tests without a window.

The virtual machine has a disk of its own, which is in `target/boot/debug/run/disk.img`. It never uses the disks of your PC.

The script also runs on Linux with PowerShell 7. On Ubuntu, install `qemu-system-x86` and `ovmf`.

## Commands

Type these after `uno:`. Capital letters do not matter in the name of a command.

| Command | What it does |
| --- | --- |
| `help` | List the commands |
| `sysinfo` | Show information about the device and the kernel |
| `programs` | List the programs |
| `run {program}` | Run a program. Stop it with Ctrl+C |
| `start {program}` | Run a program in the background |
| `tasks` | List everything that is running |
| `stop {number}` | Stop a program that is in the background |
| `disks` | List the disks |
| `memory` | Show how much memory is in use |
| `uptime` | Show how long the kernel has been running |
| `time` | Show the date and time of the device's clock |
| `echo {text}` | Repeat the text |
| `clear` | Clear the screen |
| `crash` | Crash the kernel, to see what that looks like |
| `reboot {location}` | Restart the device |
| `poweroff` | Turn the device off |

The location for `reboot` can be:

- `kernel`: unoKernel again. This is what happens without a location, too.
- `os`: another operating system, if one is installed.
- `recovery`: a recovery system, if one is installed.
- `bootloader` or `uefi`: the settings of the firmware.

Anything after the name of a program is passed on to it, as in `run hello Milo`.

## Programs

Programs are files in the `programs` folder of the disk that the kernel starts from. These come with the kernel:

| Program | What it does |
| --- | --- |
| `hello {name}` | Say hello |
| `count {number}` | Count to a number. Start a few to see them take turns |
| `note {text}` | Keep a note on the disk, or show it |

To write your own in Rust, make a new project with this in `Cargo.toml`:

```toml
[dependencies]
uno = { git = "https://github.com/Milo-Organization/unoKernel" }

[profile.dev]
panic = "abort"
```

This is a whole program:

```rust
#![no_std]
#![no_main]

uno::program!(main);

fn main(argument: &str) {
    uno::println!("Hello, {argument}!");
}
```

Build it with `cargo build --target x86_64-unknown-none`. To try it, put the file from `target/x86_64-unknown-none/debug` into `target/boot/debug/run/esp/programs` of the kernel and start `tools\run.ps1`.

The library in [`programs/src/lib.rs`](programs/src/lib.rs) can also read keys, wait, tell the time, add memory, start and stop other programs, and use the storage. For other languages, [`src/abi.rs`](src/abi.rs) describes the system calls behind it. They can still change between versions.

## Storage

The kernel only ever writes to a partition that is marked as its own, so other data on a disk is safe. That is a partition with the type `756E6F4B-6572-4E65-AC2D-73746F726167` on a disk with a GUID partition table. The kernel does not make one by itself. If there are several, it uses the first one.

Programs see it as numbered blocks of 4 KiB. All programs share it, and nothing keeps them from changing each other's data yet.

## Source layout

| Path | What it does |
| --- | --- |
| `src/main.rs` | Startup, self tests and the panic handler |
| `src/shell.rs` | The prompt and its commands |
| `src/uefi.rs` | Starts from the firmware and takes over from it |
| `src/firmware.rs` | Firmware services that keep working: power, clock and what to boot |
| `src/task.rs` | Lets the kernel and programs take turns on the CPU |
| `src/program.rs`, `src/uefi/files.rs` | Load programs |
| `src/abi.rs`, `src/syscall.rs` | What programs can ask the kernel to do |
| `src/cpu/` | Page tables, segments, exceptions, interrupts, the timer and I/O ports |
| `src/acpi.rs`, `src/smbios.rs` | Read what the firmware says about the hardware |
| `src/pci.rs` | Finds devices |
| `src/disk.rs`, `src/disk/` | Disks, partitions and the storage for programs |
| `src/usb.rs`, `src/usb/` | USB controllers, hubs and keyboards |
| `src/keyboard.rs` | Turns codes from all keyboards into keys, and the PS/2 keyboard |
| `src/frames.rs` | Physical memory allocator |
| `src/screen.rs`, `src/screen/font.rs` | Text on the screen |
| `src/serial.rs`, `src/log.rs` | Serial port, `print!` and `println!` |
| `src/sync.rs`, `src/text.rs` | Locks, boot-time globals and short texts |
| `programs/` | The library for programs, and the programs themselves |
| `tools/run.ps1`, `tools/disk.ps1` | Build the kernel and boot it in QEMU |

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
