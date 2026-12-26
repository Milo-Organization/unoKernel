//! The command prompt.

mod commands;
mod connect;
mod device;
mod folders;
mod programs;
mod test;
use commands::COMMANDS;
use connect::{look_up, ping};
use device::{
    Memory, Uptime, beep, change_volume, find_location, power_off, reboot, system_information,
};
use folders::{
    change_folder, format_storage, list_folder, report, show_file, split_path, with_path,
    with_two_paths, write_file,
};
use programs::{list_programs, list_tasks, run_program, start_program, stop_program};
pub use test::self_test;

mod people;
mod wifi;

use crate::abi::BLOCK_SIZE;
use crate::boot::acpi::Hardware;
use crate::boot::smbios::Device;
use crate::boot::uefi::BootInfo;
use crate::input::keyboard::{self, Key};
use crate::process::background;
use crate::storage::{files, unofs::Path};
use crate::{
    console::log,
    cpu, print, println,
    process::task,
    users::{self, User},
};
use core::fmt;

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

/// Reads and runs commands forever.
pub fn run(system: &System) -> ! {
    /// Shorter than this, the logo would only be a flash.
    const SPLASH_TIME: u64 = 2000;

    if log::is_splashing() && cpu::timer::is_running() {
        keyboard::read_key(Some(SPLASH_TIME));
    }
    log::end_splash();
    if let Err(error) = users::init() {
        println!("the folders of the users are not complete: {error}");
    }
    background::start_all();
    // Until someone has signed in, the commands may not change anything. The
    // desktop lets people do that.
    let user = users::only_user().unwrap_or(User::NOBODY);
    if let Err(error) = users::sign_in(user, "") {
        println!("{error}");
    }
    autostart(system);
    let mut line = Line::new();
    loop {
        if task::account() == User::NOBODY {
            people::sign_in();
        }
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
    let count = path.and_then(|path| files::read(&path, 0, buffer));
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
    /// Shows stars instead of the text.
    is_secret: bool,
}

impl Line {
    const fn new() -> Self {
        Self {
            bytes: [0; LINE_LENGTH],
            length: 0,
            is_secret: false,
        }
    }

    fn secret() -> Self {
        Self {
            is_secret: true,
            ..Self::new()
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
                print!("{}", if self.is_secret { '*' } else { character });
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
