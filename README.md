# unoKernel

The kernel used in the miloOS project, by [Milo Organization](https://github.com/Milo-Organization).

unoKernel is written from scratch in Rust for 64-bit x86 PCs with UEFI firmware. It is not based on Linux, GNU or any other kernel, and it uses no third-party libraries.

## Status

Early days, but unoKernel boots to a command prompt and runs programs. So far it can:

- start directly from UEFI firmware, without a separate boot loader
- take over the machine from the firmware
- show a logo and a loading bar while it starts
- print text to the screen, in its own font, and to the serial port
- catch CPU exceptions and report what went wrong
- keep track of free physical memory and hand it out in 4 KiB frames
- run on its own page tables, which stop code from being changed, data from being executed, and stacks from overflowing unnoticed
- keep time with a timer interrupt, 100 times per second
- take input from USB and PS/2 keyboards (US layout) and mice. USB ones also work behind hubs, and can be plugged in later
- run programs that are separate from the kernel, each with its own memory, so that one that crashes does not take anything else with it
- use all cores of the processor, so that programs really run at the same time
- use all memory of the device, and give programs as much as is free
- keep files in nested folders on SATA, NVMe and USB drives, in its own file system, unoFS
- play sound from several programs at once
- find its address in a network, look up names, and ping other devices
- let programs open connections (TCP), wait for some, and send messages (UDP)
- run commands at a prompt, including turning the device off and restarting it
- start programs by itself

It has only been tested in QEMU, not on real hardware. See [Drivers](#drivers) for what it does not support yet.

## Building and running

You need [Rust](https://rustup.rs) and [QEMU](https://www.qemu.org/download/). Rustup downloads the right compiler version by itself. The script below is for Windows PowerShell.

```powershell
git clone https://github.com/Milo-Organization/unoKernel.git
cd unoKernel
powershell -ExecutionPolicy Bypass -File tools\run.ps1
```

Add `-Release` for an optimized build, or `-Test` to run the self tests without a window. To add a program of your own and start it by itself:

```powershell
powershell -ExecutionPolicy Bypass -File tools\run.ps1 -Program C:\path\to\miloOS -Autostart 'run miloOS'
```

Add `-Logo C:\path\to\picture.png` to replace the logo, too.

The virtual machine has a disk and a USB drive of its own, `disk.img` and `usb.img` in `target/boot/debug/run`. It never uses the disks of your PC.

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
| `ls {folder}` | List what is in a folder |
| `cd {folder}` | Go to a folder, or to the top |
| `mkdir {folder}` | Make a folder |
| `read {file}` | Show what is in a file |
| `write {file} {text}` | Replace what is in a file, or make one |
| `append {file} {text}` | Add a line to a file |
| `copy {file} {to}` | Copy a file |
| `move {path} {to}` | Move or rename a file or folder |
| `remove {path}` | Delete a file or an empty folder |
| `format` | Delete all files on the unoKernel partition. It asks first |
| `beep {frequency}` | Play a tone |
| `volume {0-100}` | Show or change how loud sound is |
| `network` | Show network cards and addresses |
| `lookup {name}` | Find the address of a name, such as `example.com` |
| `ping {address}` | Check if another device answers |
| `autostart` | Show what runs when the kernel starts |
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

Anything after the name of a program is passed on to it, as in `run hello Milo`. Paths with spaces need quotes, as in `read "my notes"`.

## Starting programs by itself

The kernel runs the commands in `autostart.txt` when it starts, one per line. This starts miloOS:

```text
# Lines like this one do nothing.
run miloOS
```

There are two places for the file:

- at the top in unoFS. At the prompt, `write /autostart.txt run miloOS` makes one, and `append` adds more lines.
- next to the `EFI` folder on the disk that the kernel starts from. This one only counts if there is none in unoFS.

To skip it, press a key in the first second after the logo.

## The logo

While the kernel starts, it shows a logo and a loading bar. After that, a small version of the logo is above the messages, until they scroll it away. Any key ends the logo early.

To use another one, put a picture with the name `logo.png` next to the `EFI` folder on the disk that the kernel starts from. It can have up to 4096 by 4096 pixels, and see-through parts show the dark background. It must not be interlaced. The kernel makes it smaller to fit the screen, but never larger. If it cannot use the picture, it says why and shows its own logo, which is [`assets/logo.png`](assets/logo.png).

## Programs

Programs are files in the `programs` folder of the disk that the kernel starts from. These come with the kernel:

| Program | What it does |
| --- | --- |
| `hello {name}` | Say hello |
| `count {number}` | Count to a number. Start a few to see them take turns |
| `note {text}` | Keep notes in `/notes.txt`, or show them |
| `tune` | Play a short tune |
| `fetch {address} {file}` | Get a page or file from the web, and show it or put it in a file. Only HTTP, not HTTPS |
| `serve {port}` | Let other devices see the files in the current folder with a web browser |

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

The library in [`programs/src/lib.rs`](programs/src/lib.rs) can also read keys and the mouse, wait, tell the time, start and stop other programs, use files and folders, play sound, and talk to other devices. With `uno::Heap`, programs can use `alloc`, and so `Vec` and `String`. For other languages, [`src/abi.rs`](src/abi.rs) describes the system calls behind it. They can still change between versions.

## Storage

Files are in unoFS, the file system of unoKernel. It keeps checksums of everything, so it notices damaged data. It never writes over data that is still in use, so if the power fails, the files are as they were before or after the last change, not something in between.

- Folders can be nested 16 deep. A name can have up to 96 bytes, and capital letters do not matter in it.
- It uses at most 2 TiB of a partition.
- All programs can use all files.

The kernel only ever writes to a partition that is marked as its own, so other data on a disk is safe. That is a partition with the type `756E6F4B-6572-4E65-AC2D-73746F726167` on a disk with a GUID partition table. The kernel does not make one by itself. If there are several, it uses the first one, and disks inside of the device come before USB drives.

It only sets up unoFS by itself if the partition is empty. If there is something else, such as data that programs stored with unoKernel 0.3.0, it stays there until you type `format yes`.

## Drivers

Each of these is for a standard that devices from many makers follow, so it is not tied to one model:

| Devices | Supported | Not yet |
| --- | --- | --- |
| Drives | NVMe, SATA (AHCI), SD cards (SDHCI), USB drives | RAID |
| USB | xHCI controllers, which most PCs since about 2015 have, and hubs | Older controllers |
| Keyboards and mice | USB and PS/2 | Touchpads that use I2C |
| Sound | Intel HD Audio, which most PCs have | USB and Bluetooth sound, microphones |
| Networks | USB adapters that follow the CDC Ethernet standard | |

There is no such standard for network cards that are built in, so each family needs a driver. "Tested" means in QEMU, which can only imitate some of them:

| Ethernet cards | Speed | Tested |
| --- | --- | --- |
| Intel e1000 and e1000e, in most older PCs with Intel cards | 1 Gbit/s | Yes |
| Intel igb, such as 82576, I210 and I350 | 1 Gbit/s | Only 82576 |
| Intel igc: I225 and I226 | 2.5 Gbit/s | No |
| Realtek RTL8139C+ | 100 Mbit/s | Yes |
| Realtek RTL8168 and its relatives, in most PCs without an Intel card | 1 Gbit/s | No |
| Realtek RTL8125 | 2.5 Gbit/s | No |

**Wi-Fi does not work yet.** The part that is the same for all cards is there: finding and joining networks, WPA2 passwords and encryption. The self tests check it with a simulated access point. What is missing is a driver for a real card.

The kernel gets its address from the router (DHCP), and picks one by itself if there is none. It remembers names that it looked up for as long as the name server allows. It only knows IPv4. There is no encryption for connections (TLS), so programs cannot open `https` addresses.

## Limits

| What | At most |
| --- | --- |
| Processor threads | 64 |
| Programs and kernel tasks at once | 64 |
| Network cards | 8 |
| Connections, listeners and message ports at once | 64 |
| unoFS | 2 TiB |

Programs run on all threads at the same time. The kernel itself runs on one at a time, so programs that ask it for something all the time have to wait for each other.

## Source layout

| Path | What it does |
| --- | --- |
| `src/main.rs` | Startup, self tests and the panic handler |
| `src/shell.rs` | The prompt and its commands |
| `src/abi.rs` | What programs can ask the kernel to do |
| `src/boot/` | Starts from the firmware, takes over from it, and reads what it says about the hardware |
| `src/cpu/` | All processors, page tables, segments, exceptions, interrupts, the timer and I/O ports |
| `src/memory/` | Hands out physical memory |
| `src/process/` | Loads programs, lets them take turns, and answers their system calls |
| `src/console/` | The logo and text on the screen, `print!` and `println!` |
| `src/input/` | Turns what all keyboards and mice send into keys and movements |
| `src/unofs/` | The file system |
| `src/network/` | Addresses, names, ping and connections |
| `src/network/wifi/` | The part of Wi-Fi that does not depend on the card |
| `src/drivers/` | PCI, PS/2 and the serial port |
| `src/drivers/disk/` | Disks and partitions, on NVMe, SATA and USB |
| `src/drivers/usb/` | USB controllers, hubs, keyboards, mice, drives and network adapters |
| `src/drivers/sound/` | Mixes sound, and plays it with HD Audio |
| `src/drivers/network/` | Network cards |
| `src/util/` | Locks, checksums, encryption, short texts and PNG pictures |
| `assets/` | The logo, and pictures for the self tests |
| `programs/` | The library for programs, and the programs themselves |
| `tools/run.ps1`, `tools/disk.ps1` | Build the kernel and boot it in QEMU |

## Making a release

1. Set the new version in `Cargo.toml` and `programs/Cargo.toml`, and build both once so that each `Cargo.lock` follows.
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

eggdogo - Added SD card support
