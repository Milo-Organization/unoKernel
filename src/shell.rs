//! The command prompt.

use crate::abi::{BLOCK_SIZE, Ending, Error};
use crate::boot::acpi::Hardware;
use crate::boot::firmware::{self, Location};
use crate::boot::smbios::Device;
use crate::boot::uefi::BootInfo;
use crate::cpu::processors;
use crate::input::keyboard::{self, Key};
use crate::memory::frames::FRAME_SIZE;
use crate::{
    FRAMES,
    console::log,
    cpu,
    drivers::{disk, ps2, sound, usb},
    network, print, println,
    process::program,
    process::task,
    unofs::{self, Path},
};
use core::fmt;
use core::net::Ipv4Addr;

/// Has commands to run at the start. The one on the unoKernel partition counts
/// before the one on the disk that the kernel starts from.
const AUTOSTART: &str = "/autostart.txt";

const LINE_LENGTH: usize = 200;

/// What the kernel found out about the device while starting.
pub struct System<'a> {
    pub info: &'a BootInfo,
    pub hardware: &'a Hardware,
    pub device: Option<Device>,
}

struct Command {
    name: &'static str,
    argument: &'static str,
    description: &'static str,
    run: fn(&System, &str),
}

const COMMANDS: [Command; 32] = [
    Command {
        name: "help",
        argument: "",
        description: "list the commands",
        run: |_, _| help(),
    },
    Command {
        name: "sysinfo",
        argument: "",
        description: "show information about the device and the kernel",
        run: |system, _| system_information(system),
    },
    Command {
        name: "programs",
        argument: "",
        description: "list the programs",
        run: |_, _| list_programs(),
    },
    Command {
        name: "run",
        argument: "{program}",
        description: "run a program, and stop it with Ctrl+C",
        run: |_, line| run_program(line),
    },
    Command {
        name: "start",
        argument: "{program}",
        description: "run a program in the background",
        run: |_, line| start_program(line),
    },
    Command {
        name: "tasks",
        argument: "",
        description: "list everything that is running",
        run: |_, _| list_tasks(),
    },
    Command {
        name: "stop",
        argument: "{number}",
        description: "stop a program that is in the background",
        run: |_, number| stop_program(number),
    },
    Command {
        name: "disks",
        argument: "",
        description: "list the disks",
        run: |_, _| disk::print_all(),
    },
    Command {
        name: "ls",
        argument: "{folder}",
        description: "list what is in a folder",
        run: |_, path| report(path, list_folder),
    },
    Command {
        name: "cd",
        argument: "{folder}",
        description: "go to a folder, or to the top",
        run: |_, path| report(if path.is_empty() { "/" } else { path }, change_folder),
    },
    Command {
        name: "mkdir",
        argument: "{folder}",
        description: "make a folder",
        run: |_, path| with_path(path, unofs::make_folder),
    },
    Command {
        name: "read",
        argument: "{file}",
        description: "show what is in a file",
        run: |_, path| with_path(path, show_file),
    },
    Command {
        name: "write",
        argument: "{file} {text}",
        description: "replace what is in a file, or make one",
        run: |_, line| write_file(line, true),
    },
    Command {
        name: "append",
        argument: "{file} {text}",
        description: "add a line to a file",
        run: |_, line| write_file(line, false),
    },
    Command {
        name: "copy",
        argument: "{file} {to}",
        description: "copy a file",
        run: |_, line| with_two_paths(line, copy_file),
    },
    Command {
        name: "move",
        argument: "{path} {to}",
        description: "move or rename a file or folder",
        run: |_, line| with_two_paths(line, unofs::move_to),
    },
    Command {
        name: "remove",
        argument: "{path}",
        description: "delete a file or an empty folder",
        run: |_, path| with_path(path, unofs::remove),
    },
    Command {
        name: "format",
        argument: "",
        description: "delete all files on the unoKernel partition",
        run: |_, answer| format_storage(answer),
    },
    Command {
        name: "beep",
        argument: "{frequency}",
        description: "play a tone",
        run: |_, frequency| beep(frequency),
    },
    Command {
        name: "volume",
        argument: "{0-100}",
        description: "show or change how loud sound is",
        run: |_, volume| change_volume(volume),
    },
    Command {
        name: "network",
        argument: "",
        description: "show network cards and addresses",
        run: |_, _| network::print_all(),
    },
    Command {
        name: "lookup",
        argument: "{name}",
        description: "find the address of a name",
        run: |_, name| look_up(name),
    },
    Command {
        name: "ping",
        argument: "{address}",
        description: "check if another device answers",
        run: |_, name| ping(name),
    },
    Command {
        name: "autostart",
        argument: "",
        description: "show what runs when the kernel starts",
        run: |system, _| show_autostart(system),
    },
    Command {
        name: "memory",
        argument: "",
        description: "show how much memory is in use",
        run: |_, _| println!("{}", Memory::now()),
    },
    Command {
        name: "uptime",
        argument: "",
        description: "show how long the kernel has been running",
        run: |_, _| println!("{}", Uptime(cpu::timer::milliseconds() / 1000)),
    },
    Command {
        name: "time",
        argument: "",
        description: "show the date and time",
        run: |_, _| match firmware::time() {
            Some(time) => println!("{time}"),
            None => println!("the device has no clock"),
        },
    },
    Command {
        name: "echo",
        argument: "{text}",
        description: "repeat the text",
        run: |_, text| println!("{text}"),
    },
    Command {
        name: "clear",
        argument: "",
        description: "clear the screen",
        run: |_, _| log::clear_screen(),
    },
    Command {
        name: "crash",
        argument: "",
        description: "crash the kernel, to see what that looks like",
        run: |_, _| cpu::cause_fault(),
    },
    Command {
        name: "reboot",
        argument: "{location}",
        description: "restart to kernel, os, recovery, or bootloader (or uefi)",
        run: |_, location| reboot(location),
    },
    Command {
        name: "poweroff",
        argument: "",
        description: "turn the device off",
        run: |_, _| power_off(),
    },
];

/// Reads and runs commands forever.
pub fn run(system: &System) -> ! {
    /// Shorter than this, the logo would only be a flash.
    const SPLASH_TIME: u64 = 2000;

    if log::is_splashing() && cpu::timer::is_running() {
        keyboard::read_key(Some(SPLASH_TIME));
    }
    log::end_splash();
    autostart(system);
    let mut line = Line::new();
    loop {
        print!("{}", Prompt(task::folder()));
        line.read();
        execute(system, line.as_str());
    }
}

/// Says which folder commands are for, unless that is the top one.
struct Prompt(Path);

impl fmt::Display for Prompt {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        if self.0.is_top() {
            f.write_str("uno: ")
        } else {
            write!(f, "uno {}: ", self.0)
        }
    }
}

/// Gets the commands to run at the start, from wherever they are.
fn read_autostart<'a>(system: &System, buffer: &'a mut [u8; BLOCK_SIZE]) -> &'a str {
    let path = Path::TOP.join(AUTOSTART);
    let count = path.and_then(|path| unofs::read(&path, 0, buffer));
    let count = count.unwrap_or_else(|_| {
        let file = system.info.files.autostart;
        buffer[..file.len()].copy_from_slice(file);
        file.len()
    });
    str::from_utf8(&buffer[..count]).unwrap_or("")
}

/// Splits it into commands. Empty lines and comments do nothing.
fn commands_in(text: &str) -> impl Iterator<Item = &str> {
    // Some editors put this at the start of a file.
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
}

/// Runs the commands that someone chose for the start. A key stops that, because
/// they could be a mistake that there would be no way out of.
fn autostart(system: &System) {
    const TIME: u64 = 1000;

    let mut buffer = [0; BLOCK_SIZE];
    let mut commands = commands_in(read_autostart(system, &mut buffer)).peekable();
    if commands.peek().is_none() || !cpu::timer::is_running() {
        return;
    }
    println!("autostart: press a key to skip it");
    if keyboard::read_key(Some(cpu::timer::milliseconds() + TIME)).is_some() {
        println!("autostart: skipped\n");
        return;
    }
    for command in commands {
        println!("{}{command}", Prompt(task::folder()));
        execute(system, command);
    }
}

fn show_autostart(system: &System) {
    let mut buffer = [0; BLOCK_SIZE];
    let mut commands = commands_in(read_autostart(system, &mut buffer)).peekable();
    if commands.peek().is_none() {
        println!("nothing, but this would change that: write {AUTOSTART} run hello");
    }
    commands.for_each(|command| println!("  {command}"));
}

/// Runs one line. Capital letters do not matter in the name of a command.
pub fn execute(system: &System, line: &str) {
    let line = line.trim();
    let (name, argument) = line.split_once(' ').unwrap_or((line, ""));
    if name.is_empty() {
        return;
    }
    match COMMANDS.iter().find(|c| c.name.eq_ignore_ascii_case(name)) {
        Some(command) => (command.run)(system, argument.trim_start()),
        None => println!("there is no command \"{name}\", try \"help\""),
    }
}

/// The text being typed.
struct Line {
    bytes: [u8; LINE_LENGTH],
    length: usize,
}

impl Line {
    const fn new() -> Self {
        Self {
            bytes: [0; LINE_LENGTH],
            length: 0,
        }
    }

    fn as_str(&self) -> &str {
        // The keyboard only types ASCII, so this never fails.
        str::from_utf8(&self.bytes[..self.length]).unwrap_or("")
    }

    /// Handles a key and shows the result. Returns true when the line is done.
    fn press(&mut self, key: Key) -> bool {
        match key {
            Key::Character(character) if character.is_ascii() && self.length < LINE_LENGTH => {
                self.bytes[self.length] = character as u8;
                self.length += 1;
                print!("{character}");
            }
            Key::Backspace if self.length > 0 => {
                self.length -= 1;
                print!("\u{8}");
            }
            Key::Enter => {
                println!();
                return true;
            }
            Key::Character(_) | Key::Backspace | Key::Stop => {}
        }
        false
    }

    /// Lets someone type a line. The CPU sleeps in between.
    fn read(&mut self) {
        self.length = 0;
        loop {
            if keyboard::read_key(None).is_some_and(|key| self.press(key)) {
                return;
            }
        }
    }
}

fn help() {
    for command in &COMMANDS {
        let Command {
            name,
            argument,
            description,
            ..
        } = command;
        // Formatting cannot fill up two pieces of text to one width.
        let width = 21 - name.len();
        println!("  {name} {argument:width$}{description}");
    }
}

fn list_programs() {
    let mut names = program::names().peekable();
    if names.peek().is_none() {
        println!("there is no folder with programs next to the kernel");
    }
    names.for_each(|name| println!("  {name}"));
}

/// Starts a program from a line with its name and argument. Reports problems.
fn begin(line: &str, parent: Option<u64>) -> Option<(&str, u64)> {
    if line.is_empty() {
        println!("which program? try \"programs\" for a list");
        return None;
    }
    let (name, argument) = line.split_once(' ').unwrap_or((line, ""));
    match program::start(name, argument.trim_start(), parent) {
        Ok(id) => Some((name, id)),
        Err(error) => {
            println!("cannot run \"{name}\": {error}");
            None
        }
    }
}

fn run_program(line: &str) {
    let Some((name, id)) = begin(line, Some(task::current_id())) else {
        return;
    };
    match task::wait_for_program(id) {
        Ok(Ending::Exited(code)) if code != 0 => println!("{name} ended with code {code}"),
        Ok(Ending::Stopped) => println!("\n{name} was stopped"),
        // The kernel has reported crashes already.
        _ => {}
    }
}

fn start_program(line: &str) {
    if let Some((name, id)) = begin(line, None) {
        println!("{name} is task {id}");
    }
}

fn list_tasks() {
    for task in task::describe_all().into_iter().flatten() {
        let kind = if task.is_program { "program" } else { "kernel" };
        print!("  {:<5}{kind:<9}{:<9}{}", task.id, task.state, task.name);
        match task.processor {
            Some(processor) if processors::count() > 1 => println!(" (on thread {processor})"),
            _ => println!(),
        }
    }
}

fn stop_program(number: &str) {
    let result = number.parse().map(|id| task::stop(id, None));
    if result != Ok(Ok(())) {
        println!("there is no program with this number, try \"tasks\"");
    }
}

/// Splits off the first part. It can have spaces if it is in quotes.
fn split_path(line: &str) -> (&str, &str) {
    let split = match line.strip_prefix('"') {
        Some(rest) => rest.split_once('"'),
        None => line.split_once(' '),
    };
    let (path, rest) = split.unwrap_or((line, ""));
    (path, rest.trim_start())
}

/// Does something with a path that someone typed, and says if it did not work.
fn report(path: &str, action: impl FnOnce(&Path) -> Result<(), Error>) {
    let path = path
        .strip_prefix('"')
        .and_then(|path| path.strip_suffix('"'))
        .unwrap_or(path);
    if let Err(error) = task::folder().join(path).and_then(|path| action(&path)) {
        println!("this did not work: {error}");
    }
}

/// The same, but no path does not mean the current folder.
fn with_path(path: &str, action: impl FnOnce(&Path) -> Result<(), Error>) {
    if path.is_empty() {
        println!("which file or folder?");
    } else {
        report(path, action);
    }
}

fn with_two_paths(line: &str, action: impl FnOnce(&Path, &Path) -> Result<(), Error>) {
    let (from, to) = split_path(line);
    if from.is_empty() || to.is_empty() {
        println!("this needs two paths, with \"quotes\" if there are spaces in them");
        return;
    }
    report(to, |to| action(&task::folder().join(from)?, to));
}

fn list_folder(path: &Path) -> Result<(), Error> {
    let mut place = 0;
    while let Some((next, entry)) = unofs::list(path, place)? {
        if entry.is_folder() {
            println!("  {:>12}  {}", "folder", entry.name());
        } else {
            println!("  {:>12}  {}", entry.size, entry.name());
        }
        place = next;
    }
    if place == 0 {
        println!("it is empty");
    }
    Ok(())
}

fn change_folder(path: &Path) -> Result<(), Error> {
    if !unofs::describe(path)?.is_folder() {
        return Err(Error::NotAFolder);
    }
    task::set_folder(*path);
    Ok(())
}

fn show_file(path: &Path) -> Result<(), Error> {
    let mut buffer = [0; BLOCK_SIZE];
    let (mut offset, mut last) = (0, b'\n');
    loop {
        let count = unofs::read(path, offset, &mut buffer)?;
        if count == 0 || keyboard::take_key() == Some(Key::Stop) {
            break;
        }
        for chunk in buffer[..count].utf8_chunks() {
            print!("{}", chunk.valid());
            if !chunk.invalid().is_empty() {
                print!("?");
            }
        }
        offset += count as u64;
        last = buffer[count - 1];
        // Big files take a while.
        task::give_way();
    }
    if last != b'\n' {
        println!();
    }
    Ok(())
}

fn write_file(line: &str, is_new: bool) {
    let (path, text) = split_path(line);
    if path.is_empty() {
        println!("which file?");
        return;
    }
    let mut data = [0; LINE_LENGTH + 1];
    data[..text.len()].copy_from_slice(text.as_bytes());
    data[text.len()] = b'\n';
    let data = &data[..text.len() + 1];
    report(path, |path| {
        let (length, mut source) = (data.len() as u64, unofs::from_slice(data));
        if is_new {
            unofs::replace(path, length, &mut source)
        } else {
            unofs::write(path, None, length, &mut source)
        }
    });
}

fn copy_file(from: &Path, to: &Path) -> Result<(), Error> {
    if unofs::describe(from)?.is_folder() {
        return Err(Error::IsAFolder);
    }
    match unofs::describe(to) {
        Ok(_) => return Err(Error::AlreadyExists),
        Err(Error::NotFound) => {}
        Err(error) => return Err(error),
    }
    unofs::write(to, None, 0, &mut unofs::from_slice(&[]))?;
    let mut buffer = [0; BLOCK_SIZE];
    let mut offset = 0;
    loop {
        let result = unofs::read(from, offset, &mut buffer).and_then(|count| {
            let mut source = unofs::from_slice(&buffer[..count]);
            unofs::write(to, Some(offset), count as u64, &mut source).map(|()| count)
        });
        match result {
            Ok(0) => return Ok(()),
            Ok(count) => offset += count as u64,
            Err(error) => {
                // Half a copy would look like a whole one.
                let _ = unofs::remove(to);
                return Err(error);
            }
        }
    }
}

fn format_storage(answer: &str) {
    if unofs::state() == unofs::State::Missing {
        println!("{}", Error::NoStorage);
    } else if answer != "yes" {
        println!("this deletes everything on the unoKernel partition, for good");
        println!("if that is what you want, type \"format yes\"");
    } else {
        match unofs::format() {
            Ok(()) => {
                task::set_folder(Path::TOP);
                println!("done");
            }
            Err(error) => println!("this did not work: {error}"),
        }
    }
}

fn beep(frequency: &str) {
    let frequency = if frequency.is_empty() {
        Some(880)
    } else {
        frequency.parse().ok().filter(|f| (20..=20_000).contains(f))
    };
    match frequency.map(|frequency| sound::beep(frequency, 300)) {
        Some(Ok(())) => {}
        Some(Err(error)) => println!("cannot play sound: {error}"),
        None => println!("the frequency has to be from 20 to 20000"),
    }
}

fn change_volume(volume: &str) {
    if !volume.is_empty() {
        let volume = volume.parse().ok();
        let Some(volume) = volume.filter(|&volume| volume <= sound::MAX_VOLUME) else {
            println!("the volume has to be from 0 to {}", sound::MAX_VOLUME);
            return;
        };
        if let Err(error) = sound::set_volume(volume) {
            println!("cannot play sound: {error}");
            return;
        }
    }
    match sound::volume() {
        Some(volume) => println!("the volume is {volume}"),
        None => println!("there is no sound card"),
    }
}

fn look_up(name: &str) {
    if name.is_empty() {
        println!("which name? for example \"lookup example.com\"");
        return;
    }
    let start = cpu::timer::microseconds();
    if let Some(address) = address_of(name) {
        let time = cpu::timer::microseconds() - start;
        println!(
            "{name} has the address {address}, found in {}.{:03} ms",
            time / 1000,
            time % 1000
        );
    }
}

/// Finds the address of a name, or says why that does not work.
fn address_of(name: &str) -> Option<Ipv4Addr> {
    match network::look_up(name) {
        Ok(address) => return Some(address),
        Err(Error::NotFound) => println!("there is no \"{name}\""),
        Err(Error::DeviceFailed) => println!("the name server cannot find \"{name}\""),
        Err(error) => println!("cannot find \"{name}\": {error}"),
    }
    None
}

fn ping(name: &str) {
    const ROUNDS: usize = 4;
    const TIMEOUT: u64 = 2000;

    if name.is_empty() {
        println!("which address? try \"network\" for the one of the router");
        return;
    }
    let Some(address) = address_of(name) else {
        return;
    };
    for round in 0..ROUNDS {
        if round > 0 {
            let until = Some(cpu::timer::milliseconds() + 500);
            if keyboard::read_key(until) == Some(Key::Stop) {
                return;
            }
        }
        match network::ping(address, TIMEOUT) {
            Ok(time) => println!(
                "answer from {address} after {}.{:03} ms",
                time / 1000,
                time % 1000
            ),
            Err(Error::TimedOut) => println!("no answer from {address}"),
            Err(error) => {
                println!("cannot reach {address}: {error}");
                return;
            }
        }
    }
}

fn system_information(system: &System) {
    let System {
        info,
        hardware,
        device,
    } = system;
    let build = if cfg!(debug_assertions) {
        "debug"
    } else {
        "optimized"
    };
    println!(
        "  kernel     unoKernel {}, {build}",
        env!("CARGO_PKG_VERSION")
    );
    match device {
        Some(device) if !device.product.is_empty() => {
            println!("  device     {} {}", device.manufacturer, device.product);
        }
        _ => println!("  device     unknown"),
    }
    println!("  processor  {}", cpu::name());
    println!(
        "  threads    {}, of which {} in use",
        hardware.processors.count,
        processors::count()
    );
    println!("  memory     {}", Memory::now());
    match info.framebuffer {
        Some(screen) => println!("  screen     {}x{}", screen.width, screen.height),
        None => println!("  screen     none"),
    }
    println!("  keyboards  {} on USB", usb::keyboards());
    let ps2_mouse = if ps2::has_mouse() { ", and PS/2" } else { "" };
    println!("  mice       {} on USB{ps2_mouse}", usb::mice());
    match sound::name() {
        Some(name) => println!("  sound      {name}"),
        None => println!("  sound      none"),
    }
    match network::own_address() {
        Ok(address) => println!("  network    {address}"),
        Err(error) => println!("  network    none, {error}"),
    }
    match unofs::space() {
        Ok((total, free)) => {
            println!(
                "  files      {} KiB used of {} KiB",
                (total - free) / 1024,
                total / 1024
            );
        }
        Err(error) => println!("  files      none, {error}"),
    }
    println!("  firmware   {}", info.firmware);
    println!("  uefi       {}", info.uefi_version);
    if let Some(time) = firmware::time() {
        println!("  time       {time}");
    }
    let uptime = Uptime(cpu::timer::milliseconds() / 1000);
    println!("  uptime     {uptime}");
}

struct Memory {
    free: usize,
    total: usize,
}

impl Memory {
    fn now() -> Self {
        let frames = FRAMES.lock();
        Self {
            free: frames.free_frames(),
            total: frames.total_frames(),
        }
    }
}

impl fmt::Display for Memory {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let kib = |frames: usize| frames * FRAME_SIZE as usize / 1024;
        write!(
            f,
            "{} KiB used of {} MiB",
            kib(self.total - self.free),
            kib(self.total) / 1024
        )
    }
}

/// A number of seconds.
struct Uptime(u64);

impl fmt::Display for Uptime {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let (days, hours, minutes, seconds) = (
            self.0 / 86400,
            self.0 / 3600 % 24,
            self.0 / 60 % 60,
            self.0 % 60,
        );
        if days > 0 {
            write!(f, "{days}d ")?;
        }
        write!(f, "{hours:02}:{minutes:02}:{seconds:02}")
    }
}

/// Where each name leads. The first one is used if there is no name.
const LOCATIONS: [(&str, Location); 5] = [
    ("kernel", Location::Kernel),
    ("os", Location::Os),
    ("recovery", Location::Recovery),
    ("bootloader", Location::Settings),
    ("uefi", Location::Settings),
];

fn find_location(name: &str) -> Option<Location> {
    LOCATIONS
        .iter()
        .find(|(known, _)| name.is_empty() || known.eq_ignore_ascii_case(name))
        .map(|&(_, location)| location)
}

fn reboot(name: &str) {
    let Some(location) = find_location(name) else {
        println!("cannot restart to \"{name}\", only to kernel, os, recovery, bootloader or uefi");
        return;
    };
    match firmware::choose_next(location) {
        Ok(target) => {
            println!("restarting to {target}");
            firmware::restart();
            println!("the firmware did not restart the device");
        }
        Err(problem) => println!("cannot restart there: {problem}"),
    }
}

fn power_off() {
    println!("turning off");
    firmware::power_off();
    println!("the firmware did not turn the device off");
}

fn test_files(system: &System) {
    let is = |path: &str, expected: &[u8]| {
        let mut buffer = [0; 100];
        let path = Path::TOP.join(path).expect("the path is fine");
        unofs::read(&path, 0, &mut buffer).is_ok_and(|count| &buffer[..count] == expected)
    };
    for line in [
        "mkdir /shell",
        "cd shell",
        "mkdir \"two words\"",
        "cd two words",
        "write ../note first",
        "append ../note second",
        "copy ../note \"a copy\"",
        "move \"a copy\" /shell/b",
        "ls ..",
        "ls",
        "read ../note",
        "read /shell",
        "cd nowhere",
        "remove",
    ] {
        execute(system, line);
    }
    assert_eq!(task::folder().as_str(), "/shell/two words");
    assert!(is("/shell/note", b"first\nsecond\n"));
    assert!(is("/shell/b", b"first\nsecond\n"));
    for line in [
        "remove ../note",
        "remove ../b",
        "cd",
        "remove \"/shell/two words\"",
        "remove shell",
    ] {
        execute(system, line);
    }
    let path = Path::TOP.join("shell").expect("the path is fine");
    assert_eq!(unofs::describe(&path).err(), Some(Error::NotFound));
}

pub fn self_test(system: &System) {
    let mut line = Line::new();
    for character in "helq".chars() {
        assert!(!line.press(Key::Character(character)));
    }
    line.press(Key::Backspace);
    line.press(Key::Character('p'));
    assert_eq!(line.as_str(), "help");
    assert!(line.press(Key::Enter));

    // Neither end of the line can be passed.
    line.length = 0;
    line.press(Key::Backspace);
    assert_eq!(line.as_str(), "");
    line.length = LINE_LENGTH - 1;
    for _ in 0..3 {
        line.press(Key::Character('x'));
    }
    assert_eq!(line.length, LINE_LENGTH);
    println!();

    assert_eq!(find_location(""), Some(Location::Kernel));
    assert_eq!(find_location("OS"), Some(Location::Os));
    assert_eq!(find_location("uefi"), find_location("bootloader"));
    assert_eq!(find_location("mars"), None);
    assert!(
        COMMANDS
            .iter()
            .all(|c| c.name.len() + c.argument.len() < 21)
    );

    assert_eq!(split_path("a b c"), ("a", "b c"));
    assert_eq!(split_path("\"a b\"  c"), ("a b", "c"));
    assert_eq!(split_path("\"a b"), ("\"a b", ""));
    let text = "\u{FEFF}# comment\r\n\r\n run hello \r\nbeep\n";
    assert!(commands_in(text).eq(["run hello", "beep"]));
    // Something on the unoKernel partition counts more than the boot disk.
    let mut buffer = [0; BLOCK_SIZE];
    assert!(commands_in(read_autostart(system, &mut buffer)).eq(["run hello autostart"]));
    execute(system, "write /autostart.txt run count 1");
    assert!(commands_in(read_autostart(system, &mut buffer)).eq(["run count 1"]));
    execute(system, "autostart");
    execute(system, "remove /autostart.txt");
    test_files(system);

    // Everything that comes back.
    for line in [
        "",
        "  ",
        "help",
        "SysInfo",
        "programs",
        "run hello",
        "run",
        "tasks",
        "stop 1",
        "stop",
        "disks",
        "memory",
        "uptime",
        "time",
        "echo  hi  there ",
        "format",
        "beep",
        "beep 1",
        "volume 40",
        "volume 101",
        "network",
        "ping",
        "ping 10.0.2.2",
        "lookup",
        "lookup localhost",
        "lookup not a name",
        "autostart",
    ] {
        execute(system, line);
    }
    execute(system, "reboot mars");
    execute(system, "nonsense");
}
