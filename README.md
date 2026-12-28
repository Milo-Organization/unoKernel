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
- keep time, wake up programs on the millisecond, and let processors sleep when there is nothing to do
- take input from USB and PS/2 keyboards and mice. USB ones also work behind hubs, and can be plugged in later
- run programs that are separate from the kernel, each with its own memory, so that one that crashes does not take anything else with it
- use all cores of the processor, so that programs really run at the same time
- use all memory of the device, and give programs as much as is free
- keep files in nested folders on SATA, NVMe and USB drives, in its own file system, unoFS
- open USB sticks and SD cards from other systems, with FAT or exFAT
- keep the files of several people apart, with passwords, and only let programs do what they are allowed to
- install itself on a built-in disk, next to other systems
- play sound from several programs at once
- find its address in a network, look up names, and ping other devices
- let programs open connections (TCP), wait for some, and send messages (UDP)
- join a Tailscale network, to reach your other devices wherever they are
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
| `sudo {command}` | Run a command as root, who may do everything. See [Users](#users-and-sudo) |
| `users` | List the users. `sudo users add {name}`, `remove` and `password` change them |
| `signin`, `signout` | Let someone else sign in |
| `name {name}` | Show what the device is called, or change it with `sudo` |
| `format` | Delete all files on the unoKernel partition, with `sudo`. It asks first |
| `beep {frequency}` | Play a tone |
| `volume {0-100}` | Show or change how loud sound is |
| `network` | Show network cards and addresses |
| `lookup {name}` | Find the address of a name, such as `example.com` |
| `ping {address}` | Check if another device answers |
| `battery` | Show the battery and the lid of a laptop |
| `autostart` | Show what runs when the kernel starts |
| `memory` | Show how much memory is in use |
| `uptime` | Show how long the kernel has been running |
| `time` | Show the date and time |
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

- at the top in unoFS. At the prompt, `sudo write /autostart.txt run miloOS` makes one, and `sudo append` adds more lines.
- next to the `EFI` folder on the disk that the kernel starts from. This one only counts if there is none in unoFS.

To skip it, press a key in the first second after the logo.

If there is one user without a password, the commands run for that user. Otherwise they run for nobody, and cannot do much: a desktop can still start and let someone sign in. The line `signin` waits for that at the prompt.

Programs with root can also stay in the background from the start, whoever signs in, with `uno::system::keep_running`. They are in `/background.txt`, which only root can change.

## The logo

While the kernel starts, it shows a logo and a loading bar. After that, a small version of the logo is above the messages, until they scroll it away. Any key ends the logo early.

To use another one, put a picture with the name `logo.png` next to the `EFI` folder on the disk that the kernel starts from. It can have up to 4096 by 4096 pixels, and see-through parts show the dark background. It must not be interlaced. The kernel makes it smaller to fit the screen, but never larger. If it cannot use the picture, it says why and shows its own logo, which is [`assets/logo.png`](assets/logo.png).

## Programs

Programs are files in the `programs` folder of the disk that the kernel starts from. These come with the kernel:

| Program | What it does |
| --- | --- |
| `hello {name}` | Say hello |
| `count {number}` | Count to a number. Start a few to see them take turns |
| `note {text}` | Keep notes in `notes.txt` in your folder, or show them |
| `tune` | Play a short tune |
| `fetch {address} {file}` | Get a page or file from the web, and show it or put it in a file. Secure with `https://` before it |
| `serve {port}` | Let other devices see the files in the current folder with a web browser |
| `android {app}` | Open an Android app. See [Android apps](#android-apps) |
| `python {file}` | Run a program written in Python, or let you type one. See [Python](#python) |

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

The library in [`programs/src/lib.rs`](programs/src/lib.rs) can also read keys and the mouse, wait, tell the time, start and stop other programs, use files and folders, play sound, ask for root, and talk to other devices. Programs with windows get smooth text, icons, soft shapes, colors that go together, springs for movement, and buttons, lists and other widgets, all without a heap. The desktop tells them which colors to use. With `uno::Heap`, programs can use `alloc`, and so `Vec` and `String`. For programming languages other than Rust, [`shared/src/abi/`](shared/src/abi/mod.rs) describes the system calls behind it. They can still change between versions.

### Letters of other languages

Text in windows can be in most languages with a Latin, Greek or Cyrillic alphabet, and in Vietnamese, Chinese, Japanese, Korean, Hebrew, Arabic, Persian, Thai, Armenian and Georgian. Hebrew and Arabic go from right to left, also next to other text.

The letters are in the file `fonts/letters.bin`, next to the folder `programs`. `tools\run.ps1`, the release and the installer put it there. Without it, everything still works, but shows boxes instead of these letters.

- Indian and some other scripts are missing, and so are colored emoji.
- Chinese characters always have the shapes that are usual in China, also in Japanese text.
- The screen of the kernel itself, without a desktop, only knows western European letters.

### Python

`run python` lets you type Python and see what it does, `run python file.py` runs a file, `-c "code"` runs what comes after it, and `-m module` runs a module. Files can import others from the same folder. Ctrl+C raises `KeyboardInterrupt`, so it stops a loop and not the prompt.

This is not the usual Python but a new one, written for this kernel after the language of Python 3.15. It has its own parser, compiler and machine, and about 70 of the common modules, such as `math`, `random`, `re`, `json`, `csv`, `datetime`, `decimal`, `pathlib`, `collections`, `itertools`, `dataclasses`, `typing`, `argparse`, `logging`, `unittest`, `socket` and `urllib.request`, which also knows `https://`. These are different or missing:

- No `async`, `except*`, t-strings or `__del__`, and no `pip` or modules that need C.
- No `subprocess`, `asyncio`, `sqlite3` or `tkinter`.
- A `Thread` runs from start to end as soon as it starts, not at the same time as others.
- `zlib` and `gzip` can unpack everything, but do not make data smaller.

### Android apps

The kernel starts Android apps like its own programs: `run notes.apk` opens one in a window, as long as a desktop runs. `run android manage notes.apk` installs an app for the user who has signed in, and `run android manage` shows the installed ones. Files offers to install an app when you open an `.apk` file.

There is no copy of Android in here. The program `android` reads the file, runs its code, and draws its screens with the colors of the desktop. It is written from scratch, and so are the classes of Android that apps find on it. Only their names are the same.

Every app is a program of its own. It only gets to see its own folder in `Apps`, and you can take the network, sound or files from it as from other programs. This keeps ordinary apps in their place, but it has not been tested against apps that try to break out. Only install those that you trust.

So far, this is for simple apps with the usual buttons, lists, menus and dialogs. When you install an app, you see whether it needs something that is not there. These parts are missing:

- code for ARM processors, as in most big apps and games, and Jetpack Compose
- Google Play services
- connections to the internet, databases, sound, video, the camera and Bluetooth
- pictures in JPEG and WebP, and fonts that apps bring along
- notifications outside of the app's own window
- a check that an update comes from the same people as the app

The Java classes and the resources are in `programs/android`. After a change there, `python tools/make-android.py` packs them into `programs/assets/android.apk`. It needs a JDK and the Android SDK, but nothing else here does.

### Tailscale

`run tailscale up` connects the device to your [Tailscale](https://tailscale.com/) network. The first time, it shows a link and a code for phones. Open one of them on any device and sign in there. After that, the other devices have names here, so `ping laptop` works, and so do links like `http://laptop:8000`. They can reach this one the same way, as far as the rules of the network allow it.

| Command | What it does |
| --- | --- |
| `tailscale` | Show the devices, and how each one is reached |
| `tailscale up` | Turn it on. It stays on, also after a restart |
| `tailscale down` | Turn it off |
| `tailscale sign-out` | Leave the network |
| `tailscale server {link}` | Use another control server, such as your own |
| `tailscale remove` | Stop the part that runs in the background |

This is not Tailscale's own program but a new, smaller one for the same network, and it does not come from Tailscale. Packets go directly between two devices if there is a way, and otherwise through Tailscale's relays. Both are encrypted, so relays cannot read them. The keys are in `/tailscale.txt`, which only root can read.

These parts are missing: IPv6, using another device as the way to the internet or to its local network, sending files with Taildrop, Tailscale SSH, name servers that the network sets for other names, and signatures for new devices (tailnet lock). So far it has only talked to a simulated network, and to Tailscale's server up to the link for signing in. No expert has looked at its encryption yet.

A part of it runs in the background with root. Other programs can ask it things with `uno::tailscale`, and programs of your own can carry the packets of such a network with `uno::network::Tunnel`.

## Storage

Files are in unoFS, the file system of unoKernel. It keeps checksums of everything, so it notices damaged data. It never writes over data that is still in use, so if the power fails, the files are as they were before or after the last change, not something in between.

- Folders can be nested 16 deep. A name can have up to 96 bytes, and capital letters do not matter in it.
- It uses at most 2 TiB of a partition.
- Every file belongs to someone, see [Users](#users-and-sudo).

The kernel only ever writes to a partition that is marked as its own, so other data on a disk is safe. The two exceptions are the files on USB sticks and SD cards, and installing, see below. Its own partition is a partition with the type `756E6F4B-6572-4E65-AC2D-73746F726167` on a disk with a GUID partition table. Only the installer makes one. If there are several, it uses the first one, and disks inside of the device come before USB drives.

It only sets up unoFS by itself if the partition is empty. If there is something else, such as data that programs stored with unoKernel 0.3.0, it stays there until you type `sudo format yes`.

### USB sticks and SD cards

Each stick or card with FAT12, FAT16, FAT32 or exFAT is a folder in `/drives`, with the name that it has in other systems, such as `/drives/HOLIDAY`. The folder `/drives` is only there while something is plugged in.

- FAT can be read and written. exFAT, which most cards with more than 32 GB have, can only be read.
- Everything is on the stick when a command or program says that it is done, so there is no need to eject it first. If someone pulls it out before that, files that were there stay whole, except one that was being written to in the middle or that was being moved, which can be in both places.
- Partitions that a device starts from can only be read.
- Partitions of other systems on built-in disks do not show up, and the kernel does not change them.

### Installing it on a disk

The program `setup` puts the kernel on an NVMe or SATA disk inside of the device, so that it starts without a USB stick. It takes the programs along that the kernel started with, `autostart.txt`, the logo and the Wi-Fi firmware, but not your files and settings.

- It only uses space that belongs to no partition, at least 1 GiB, or a disk with nothing on it. It never changes, moves or deletes a partition of another system. If there is no such space, it stops.
- To make space next to Windows, shrink the partition of Windows first, in its own Disk Management.
- The disk needs a GUID partition table, which every PC has that came with Windows 10 or 11. With an older or a damaged table, it stops.
- It makes a partition of 300 MiB to start from and one for files, and adds itself to the boot menu of the firmware. You choose if it starts by itself.
- If it is on the disk already, it replaces only the partition to start from. The files stay.

Have a copy of everything that matters to you before you install it. So far, this has only been tried on virtual disks. The kernel does not start with Secure Boot on, and Windows can ask for its BitLocker recovery key after you turn that off, so have the key at hand.

## Users and sudo

A new device is called `miloOS` and has one user, `User`, without a password. Everyone has a folder in `/users` that no other user can look into. Files from a version without users move into the folder of the first one.

Every program works for the user who started it:

- It can change what belongs to that user, and what is on USB sticks and SD cards.
- It can read what others have not made private, such as the programs in `/programs`, but not change it.
- It cannot stop programs of others, change users, format or install anything.

`root` may do everything, but nobody signs in as root. Programs and commands ask for it instead:

- `sudo {command}` runs one command as root.
- A program that needs root calls `uno::users::sudo`, and says what for. The person in front of the device gets a question, which shows where the program really comes from, and only a yes gives it root until it ends. After three times no, the program does not get to ask again, and neither does what it starts.

With `sudo users password root`, a yes takes that password. After four wrong passwords in a row, the kernel waits before it takes the next one, and longer each time.

The question comes from the desktop or from the prompt of the kernel, never from the program that asks. The one that may do this is the guard: a program that came with the system, was started by the kernel's prompt, and has the screen. It also lets people sign in. When it ends, whoever has a password has to sign in again.

**This does not protect a disk that someone takes out.** The files on it are not encrypted, so anyone who takes it out, or starts another system on the device, can read them. Passwords are not in the files, only what is left of them after PBKDF2 with a random salt.

The pages "Accounts", "Programs" and "Device" in the settings program do most of this without commands.

### Limits for single programs

Someone can take four things from a program: the network, sound, files (everything in `/users` and `/drives`), and asking for root. The page "Programs" has switches for that, and in a terminal it is `sudo limit {program} {what}`, or `allow` to give it back. `limit` lists them.

- It counts when the program starts the next time, for all users, and also for what the program starts.
- A limit belongs to the name of a program that came with the system, or to the path of any other. A copy in another place does not have it, so programs that should stay limited are best in `/programs`, where only root can move them.
- A program that gets root may do everything, no matter what its limits are.
- The desktop has no limits, because all others come from it.

In a terminal, `rights {path}` shows whose a file is. With `private`, `read` or `shared` behind it, others can do nothing with it, read it, or change it.

## Drivers

Each of these is for a standard that devices from many makers follow, so it is not tied to one model:

| Devices | Supported | Not yet |
| --- | --- | --- |
| Drives | NVMe, SATA (AHCI), SD cards (SDHCI), USB drives | RAID |
| USB | xHCI controllers, which most PCs since about 2015 have, and hubs | Older controllers |
| Keyboards and mice | USB and PS/2, with 44 keyboard layouts | Writing Chinese, Japanese, Korean and Vietnamese, which needs more than a layout |
| Touchpads | Precision touchpads on I2C in laptops with AMD processors, and any that look like a PS/2 mouse. Only tested with a simulated one | The same on I2C in laptops with Intel processors |
| Sound | Intel HD Audio, which most PCs have | USB and Bluetooth sound, microphones |
| Networks | USB adapters that follow the CDC Ethernet standard | |

Keyboards do not say what is printed on them. The page "Keyboard" in the settings program has 44 layouts, for most of Europe and America, and for Arabic, Armenian, Georgian, Greek, Hebrew, Kazakh, Persian and Thai. Someone can choose two of them, and Windows+Space goes from one to the other. The kernel remembers the choice in `/keyboard.txt` on its partition.

- If neither of the two has Latin letters, English (US) takes part as well, because commands and many passwords need them. After a start, the first layout with Latin letters is the one that counts.
- Shortcuts are the same on all layouts. Ctrl+C is the key where C is on the layout with Latin letters.
- The prompt of the kernel itself only takes ASCII characters, but windows show the others too.

While someone types, and for half a second after that, a short touch of the touchpad is not a click.

Devices do not say which time zone their clock is in. The page "Clock" in the settings program changes how far it is off, and the kernel remembers that in `/clock.txt` on its partition.

There is no such standard for network cards that are built in, so each family needs a driver. "Tested" means in QEMU, which can only imitate some of them:

| Ethernet cards | Speed | Tested |
| --- | --- | --- |
| Intel e1000 and e1000e, in most older PCs with Intel cards | 1 Gbit/s | Yes |
| Intel igb, such as 82576, I210 and I350 | 1 Gbit/s | Only 82576 |
| Intel igc: I225 and I226 | 2.5 Gbit/s | No |
| Realtek RTL8139C+ | 100 Mbit/s | Yes |
| Realtek RTL8168 and its relatives, in most PCs without an Intel card | 1 Gbit/s | No |
| Realtek RTL8125 | 2.5 Gbit/s | No |

**Wi-Fi has never run on a real card.** There is a driver for the Intel AX200, but so far only a simulated card has tested it. It needs Intel's firmware, which is not part of unoKernel: put `iwlwifi-cc-a0-77.ucode` from the linux-firmware collection into the folder `firmware` on the boot disk. The command `wifi` lists networks, `wifi join {network}` joins one, and `wifi leave`, `wifi forget {network}` and `wifi restart` do what they say. Networks with a WPA2 password and open ones work, but not hidden ones or those that only have WPA3. The kernel remembers networks in `/wifi.txt` on its partition, which only root can read.

The kernel gets its address from the router (DHCP), and picks one by itself if there is none. It remembers names that it looked up for as long as the name server allows. It only knows IPv4.

Programs can make a connection secure with `uno::tls`, which is TLS 1.3. The server has to prove its name with a certificate, and `programs/assets/roots.bin` has everyone who may vouch for it. Servers that only know TLS 1.2 or older do not work, and nothing tells the kernel when someone takes a certificate back early. The clock of the device has to be right. To update the list, get `cacert.pem` from [curl](https://curl.se/docs/caextract.html) and run `python tools/make-roots.py cacert.pem`. This encryption is new, and no expert has looked at it yet.

### Battery

The kernel reads the battery of a laptop through ACPI: how full it is, how much power goes in or out, how long that lasts, and how much of its first size is left. Two batteries count as one. The page "Battery" in the settings program shows this, with a line of the last day.

The power saver makes the processors slower and the desktop simpler. It turns on by itself at 20%, and the page can change that. The kernel remembers the choice in `/power.txt` on its partition. At 2%, the kernel stops all programs and turns the device off, so that the files are safe. What is not in a file is lost then.

So far, only simulated batteries have tested this.

### Resting

When the lid closes, or a program asks for it, the screen gets black, all programs stop where they are, and the timers slow down. Opening the lid, a key, a button of the mouse or the power button goes on at once. While the lid is closed, only the power button does. If the battery falls to 4% in the meantime, the kernel turns the device off, and what is not in a file is lost.

This is not the sleep that ACPI calls S3. The memory, the processors and the light of the screen stay on, unless the firmware turns the light off with the lid. So it uses more of the battery than sleeping does in other systems, and for a night it is better to turn the device off.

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
| `src/shell/` | The prompt and its commands |
| `src/boot/` | Starts from the firmware, takes over from it, and reads what it says about the hardware |
| `src/power/` | The battery, the power saver, the lid, and turning the device off |
| `src/cpu/` | All processors, page tables, segments, exceptions, interrupts, the timer and I/O ports |
| `src/memory/` | Hands out physical memory |
| `src/process/` | Loads programs, lets them take turns, and answers their system calls |
| `src/console/` | The logo and text on the screen, `print!` and `println!` |
| `src/input/` | Turns what all keyboards and mice send into keys and movements |
| `src/users/` | Users, passwords, sudo, and who may ask for them |
| `src/storage/files.rs` | Files and folders, on the disk and on USB sticks |
| `src/storage/unofs/` | The file system |
| `src/storage/fat/` | FAT and exFAT, for USB sticks and SD cards |
| `src/storage/install/` | Puts the kernel on a built-in disk |
| `src/network/` | Addresses, names, ping and connections |
| `src/network/wifi/` | The part of Wi-Fi that does not depend on the card |
| `src/drivers/network/ax200/` | The driver for the Intel AX200 Wi-Fi card |
| `src/drivers/` | PCI, PS/2 and the serial port |
| `src/drivers/disk/` | Disks and partitions, on NVMe, SATA and USB |
| `src/drivers/usb/` | USB controllers, hubs, keyboards, mice, drives and network adapters |
| `src/drivers/sound/` | Mixes sound, and plays it with HD Audio |
| `src/drivers/network/` | Network cards |
| `src/util/` | Locks and short texts |
| `shared/src/abi/` | What programs can ask the kernel to do |
| `shared/src/` | What the kernel and programs both use: checksums, encryption, the calendar and PNG pictures |
| `assets/` | The logo, and pictures for the self tests |
| `programs/` | The library for programs, and the programs themselves |
| `programs/src/processor/` | What programs do most, written for the processor: copying memory, mixing pixels, and numbers with a point |
| `programs/src/bin/python/` | Python, with the modules that are written in Python in `library/` |
| `programs/src/bin/android/` | Runs Android apps |
| `programs/android/` | The classes and resources that Android apps find on every device |
| `programs/src/bin/tailscale/` | The client for Tailscale networks |
| `tools/run.ps1`, `tools/disk.ps1` | Build the kernel and boot it in QEMU |

## Making a release

1. Set the new version in `Cargo.toml`, `programs/Cargo.toml` and `shared/Cargo.toml`, and build the first two once so that each `Cargo.lock` follows.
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

eggdogo - Added SD card support
