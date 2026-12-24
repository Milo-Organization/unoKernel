//! The command prompt.

use crate::abi::{Ending, Error};
use crate::acpi::Hardware;
use crate::firmware::{self, Location};
use crate::frames::FRAME_SIZE;
use crate::keyboard::{self, Key};
use crate::smbios::Device;
use crate::uefi::BootInfo;
use crate::{FRAMES, cpu, disk, log, print, println, program, task, usb};
use core::fmt;

const PROMPT: &str = "uno: ";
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

const COMMANDS: [Command; 16] = [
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
    let mut line = Line::new();
    loop {
        print!("{PROMPT}");
        line.read();
        execute(system, line.as_str());
    }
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
        let width = 20 - name.len();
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

fn explain(error: Error) -> &'static str {
    match error {
        Error::NotFound => "there is no program with this name",
        Error::OutOfMemory => "there is not enough memory",
        Error::TooManyTasks => "too many are running",
        Error::BadProgram => "it is not a program for this kernel",
        _ => "the kernel cannot run it",
    }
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
            println!("cannot run \"{name}\": {}", explain(error));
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
        println!("  {:<5}{kind:<9}{:<9}{}", task.id, task.state, task.name);
    }
}

fn stop_program(number: &str) {
    let result = number.parse().map(|id| task::stop(id, None));
    if result != Ok(Ok(())) {
        println!("there is no program with this number, try \"tasks\"");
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
    println!("  threads    {}, of which 1 in use", hardware.processors);
    println!("  memory     {}", Memory::now());
    match info.framebuffer {
        Some(screen) => println!("  screen     {}x{}", screen.width, screen.height),
        None => println!("  screen     none"),
    }
    println!("  usb        keyboards: {}", usb::keyboards());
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
            .all(|c| c.name.len() + c.argument.len() < 20)
    );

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
    ] {
        execute(system, line);
    }
    execute(system, "reboot mars");
    execute(system, "nonsense");
}
