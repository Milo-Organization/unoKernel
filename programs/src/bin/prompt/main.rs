//! A command prompt for terminals. It knows most of the commands that the kernel
//! has, and everything else is the name of a program.

#![no_std]
#![no_main]

extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use uno::calendar::Date;
use uno::files::{self, MAX_PATH};
use uno::{Ending, Error, Program, keys, network, print, println, sound, system};

mod people;

uno::program!(main);

#[global_allocator]
static HEAP: uno::Heap = uno::Heap::new();

const FOLDER: &str = "/programs";

fn main(argument: &str) {
    if !argument.is_empty() {
        run(argument, &mut Vec::new());
        return;
    }
    println!("unoKernel, type \"help\" for a list of commands");
    let mut background: Vec<Program> = Vec::new();
    let mut history: Vec<String> = Vec::new();
    loop {
        // Programs that ended stay in the list of tasks until someone asks.
        let mut place = 0;
        while place < background.len() {
            if uno::screen::Wait::any(&[background[place].ended()], 0).is_ok() {
                let _ = background.swap_remove(place).wait();
            } else {
                place += 1;
            }
        }
        let line = read_line(&history);
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if history.last().is_none_or(|last| last != line) {
            history.push(line.to_string());
        }
        if line == "exit" {
            return;
        }
        run(line, &mut background);
    }
}

/// Shows the folder, and lets someone type a line. The arrow keys work.
fn read_line(history: &[String]) -> String {
    let mut buffer = [0; MAX_PATH];
    let folder = files::folder(&mut buffer);
    // Whoever types here should know that it counts for everything.
    let root = if uno::users::who().has_root {
        "root "
    } else {
        ""
    };
    print!("{root}{folder}> ");
    let mut line: Vec<char> = Vec::new();
    let mut cursor = 0;
    let mut place = history.len();
    // Only the end of a line can change, so everything after the cursor has to be
    // shown again.
    let show_from = |old: usize, line: &[char], from: usize| {
        let mut text = String::new();
        text.extend(core::iter::repeat_n('\u{8}', old - from));
        text.extend(&line[from..]);
        print!("{text}");
    };
    loop {
        let (old, was) = (line.len(), cursor);
        match uno::read_key() {
            '\n' => {
                println!();
                return line.into_iter().collect();
            }
            '\u{8}' if cursor > 0 => {
                cursor -= 1;
                line.remove(cursor);
                show_from(old, &line, cursor);
            }
            keys::TYPED_DELETE if cursor < old => {
                line.remove(cursor);
                show_from(old, &line, cursor);
            }
            keys::TYPED_STOP => {
                println!();
                print!("{root}{folder}> ");
                line.clear();
                cursor = 0;
            }
            keys::TYPED_LEFT => cursor = cursor.saturating_sub(1),
            keys::TYPED_RIGHT => cursor = (cursor + 1).min(old),
            keys::TYPED_HOME => cursor = 0,
            keys::TYPED_END => cursor = old,
            key @ (keys::TYPED_UP | keys::TYPED_DOWN) => {
                place = if key == keys::TYPED_UP {
                    place.saturating_sub(1)
                } else {
                    (place + 1).min(history.len())
                };
                line = history
                    .get(place)
                    .map_or(Vec::new(), |line| line.chars().collect());
                cursor = line.len();
                show_from(old, &line, 0);
            }
            key if !key.is_control() && !('\u{F700}'..'\u{F800}').contains(&key) => {
                line.insert(cursor, key);
                show_from(old, &line, cursor);
                cursor += 1;
            }
            _ => {}
        }
        if cursor < line.len() || old != line.len() || was != cursor {
            print!("{}", keys::cursor_back(line.len() - cursor));
        }
    }
}

const HELP: &str = "  \
  ls, cd, mkdir             look into folders, go there, make one
  read, write, append       show or change a file: write {file} {text}
  copy, move, remove        for files, and move and remove for folders
  install {file}            add a program from a file
  programs                  list the programs, type a name to run one
  start {program}           run a program in the background
  tasks, stop {number}      list everything that is running, or stop one
  sudo {command}            run a command as root, who may do everything
  users, who                list everyone, or users add/remove/password {name}
  rights {path}             whose a file is, or make it private/read/shared
  limit {program} {what}    keep a program from network, sound, files or sudo,
                            and allow gives that back
  name                      show or change what the device is called
  wifi                      list networks, or wifi join {name} {password}
  network, lookup, ping     addresses, and if other devices answer
  volume {0-100}            show or change how loud sound is
  memory, uptime, time      about the device
  echo, clear, exit
  reboot, poweroff
Put quotes around names with spaces. Ctrl+C stops a program.";

/// Takes a word from the start of a line. It can be in quotes.
fn split(line: &str) -> (&str, &str) {
    let line = line.trim_start();
    let parts = match line.strip_prefix('"') {
        Some(rest) => rest.split_once('"'),
        None => line.split_once(' '),
    };
    let (word, rest) = parts.unwrap_or((line.trim_matches('"'), ""));
    (word, rest.trim_start())
}

fn run(line: &str, background: &mut Vec<Program>) {
    let (command, rest) = split(line);
    let (first, second) = split(rest);
    let result = match command {
        "help" => {
            println!("{HELP}");
            Ok(())
        }
        "ls" => list(if first.is_empty() { "." } else { first }),
        "cd" => files::set_folder(if first.is_empty() { "/" } else { first }),
        "mkdir" => files::make_folder(first),
        "read" => show(first),
        "write" => files::write(first, (second.to_string() + "\n").as_bytes()),
        "append" => files::append(first, (second.to_string() + "\n").as_bytes()),
        "copy" => copy(first, split(second).0),
        "move" => files::move_to(first, split(second).0),
        "remove" => files::remove(first),
        "install" => install(first),
        "programs" => {
            list_programs();
            Ok(())
        }
        "start" => match Program::start(first, second) {
            Ok(program) => {
                println!("{first} is task {}", program.id());
                background.push(program);
                Ok(())
            }
            Err(error) => Err(error),
        },
        "tasks" => {
            for task in system::tasks() {
                let kind = if task.is_program != 0 {
                    "program"
                } else {
                    "kernel"
                };
                println!("  {:<6}{kind:<9}{}", task.id, task.name());
            }
            Ok(())
        }
        "stop" => stop(first),
        "sudo" => people::sudo(rest),
        "users" => people::change_users(first, split_name(first, second)),
        "who" => people::who(),
        "rights" => people::change_rights(first, split(second).0),
        "limit" => people::limit(first, split(second).0, false),
        "allow" => people::limit(first, split(second).0, true),
        "name" => people::name_device(first),
        "wifi" => wifi(first, second),
        "network" => network::own_address().map(|address| println!("  {address}")),
        "lookup" => network::look_up(first).map(|address| println!("  {address}")),
        "ping" => ping(first),
        "volume" => volume(first),
        "memory" => {
            let (total, free) = uno::memory();
            println!("  {} KiB used of {} MiB", (total - free) >> 10, total >> 20);
            Ok(())
        }
        "uptime" => {
            let seconds = uno::uptime() / 1000;
            let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
            println!("  {hours:02}:{minutes:02}:{:02}", seconds % 60);
            Ok(())
        }
        "time" => uno::time().map(|time| println!("  {}", Date::from_seconds(time))),
        "echo" => {
            println!("{rest}");
            Ok(())
        }
        "clear" => {
            uno::clear_screen();
            Ok(())
        }
        "reboot" => Err(system::restart()),
        "poweroff" => Err(system::turn_off()),
        "run" => run_program(first, second),
        _ => run_program(command, rest),
    };
    if let Err(error) = result {
        println!("{command}: {error}");
        if error == Error::NotAllowed && !uno::users::who().has_root {
            println!("  root may do it, with: sudo {line}");
        }
    }
}

/// Two names if one is for changing the other, and one without its quotes if not.
fn split_name<'a>(action: &str, names: &'a str) -> &'a str {
    match action {
        "rename" => names,
        _ => split(names).0,
    }
}

fn run_program(name: &str, argument: &str) -> Result<(), Error> {
    let program = match Program::start(name, argument) {
        Err(Error::NotFound) => {
            println!("there is no command or program \"{name}\", try \"help\"");
            return Ok(());
        }
        program => program?,
    };
    match program.wait()? {
        Ending::Exited(0) => {}
        Ending::Exited(code) => println!("{name} ended with code {code}"),
        Ending::Crashed => println!("{name} crashed"),
        Ending::Stopped => println!("\n{name} was stopped"),
    }
    Ok(())
}

fn stop(number: &str) -> Result<(), Error> {
    system::stop(number.parse().map_err(|_| Error::BadArgument)?)
}

fn list(path: &str) -> Result<(), Error> {
    let mut all = files::list(path).collect::<Result<Vec<_>, _>>()?;
    all.sort_by(|a, b| (b.folder, a.name()).cmp(&(a.folder, b.name())));
    for info in &all {
        if info.folder != 0 {
            println!("  {:>10}  {}/", "", info.name());
        } else {
            println!("  {:>10}  {}", info.size, info.name());
        }
    }
    if all.is_empty() {
        println!("  nothing is in there");
    }
    Ok(())
}

fn show(path: &str) -> Result<(), Error> {
    let mut buffer = vec![0; 4096];
    let mut offset = 0;
    let mut last = b'\n';
    loop {
        let count = files::read(path, offset, &mut buffer)?;
        if count == 0 {
            break;
        }
        // Characters should not be cut in half at the end of a piece.
        let text = &buffer[..count];
        let end = match str::from_utf8(text) {
            Err(error) if error.error_len().is_none() && error.valid_up_to() > 0 => {
                error.valid_up_to()
            }
            _ => count,
        };
        print!("{}", String::from_utf8_lossy(&text[..end]));
        last = text[end - 1];
        offset += end as u64;
    }
    if last != b'\n' {
        println!();
    }
    Ok(())
}

fn copy(from: &str, to: &str) -> Result<(), Error> {
    if files::describe(to).is_ok() {
        return Err(Error::AlreadyExists);
    }
    let size = files::describe(from)?.size;
    let mut buffer = vec![0; 64 * 1024];
    let mut offset = 0;
    files::write(to, &[])?;
    while offset < size {
        let result = files::read(from, offset, &mut buffer)
            .and_then(|count| files::write_at(to, offset, &buffer[..count]).map(|()| count));
        match result {
            Ok(0) => break,
            Ok(count) => offset += count as u64,
            Err(error) => {
                // Half of a file is worse than none.
                let _ = files::remove(to);
                return Err(error);
            }
        }
    }
    Ok(())
}

fn install(path: &str) -> Result<(), Error> {
    let mut start = [0; 4];
    if files::read(path, 0, &mut start)? < 4 || &start != b"\x7FELF" {
        return Err(Error::BadProgram);
    }
    match files::make_folder(FOLDER) {
        Ok(()) | Err(Error::AlreadyExists) => {}
        Err(error) => return Err(error),
    }
    let name = path.rsplit('/').next().unwrap_or(path);
    let to = String::from(FOLDER) + "/" + name;
    copy(path, &to)?;
    println!("  type \"{name}\" to run it");
    Ok(())
}

fn list_programs() {
    let mut place = 0;
    while let Some(name) = system::program_name(place, &mut [0; 64]) {
        println!("  {name}");
        place += 1;
    }
    for info in files::list(FOLDER).flatten() {
        println!("  {} (installed)", info.name());
    }
}

fn ping(name: &str) -> Result<(), Error> {
    let address = network::look_up(name)?;
    for _ in 0..4 {
        match network::ping(address, 1000) {
            Ok(time) => println!(
                "  {address} answers after {}.{:02} ms",
                time / 1000,
                time / 10 % 100
            ),
            Err(Error::TimedOut) => println!("  no answer from {address}"),
            Err(error) => return Err(error),
        }
        uno::sleep(300);
    }
    Ok(())
}

fn volume(text: &str) -> Result<(), Error> {
    if !text.is_empty() {
        sound::set_volume(text.parse().map_err(|_| Error::BadArgument)?)?;
    }
    println!("  {}", sound::volume()?);
    Ok(())
}

fn wifi(action: &str, rest: &str) -> Result<(), Error> {
    let (name, password) = split(rest);
    match action {
        "" => {
            for network in system::wifi::networks() {
                let name = String::from_utf8_lossy(network.name_bytes());
                println!("  {:>4} dBm  {name}", network.signal);
            }
            Ok(())
        }
        "join" => {
            system::wifi::join(name.as_bytes(), password)?;
            for _ in 0..60 {
                uno::sleep(500);
                if system::wifi::current()?.state == system::WifiInfo::CONNECTED {
                    println!("  connected");
                    return system::wifi::remember();
                }
            }
            Err(Error::TimedOut)
        }
        "leave" => system::wifi::leave(),
        "forget" => system::wifi::forget(name.as_bytes()),
        _ => Err(Error::BadArgument),
    }
}
