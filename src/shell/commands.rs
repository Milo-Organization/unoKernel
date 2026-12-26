//! All commands, and what they do in a few words.

use super::{
    Memory, System, Uptime, beep, change_folder, change_volume, format_storage, list_folder,
    list_programs, list_tasks, look_up, people, ping, power_off, reboot, report, run_program,
    show_autostart, show_file, start_program, stop_program, system_information, wifi, with_path,
    with_two_paths, write_file,
};
use crate::clock;
use crate::storage::files;
use crate::{console::log, cpu, drivers::disk, network, power, println};

pub(super) struct Command {
    pub(super) name: &'static str,
    pub(super) argument: &'static str,
    pub(super) description: &'static str,
    pub(super) run: fn(&System, &str),
}

pub(super) const COMMANDS: [Command; 39] = [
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
        run: |_, path| with_path(path, files::make_folder),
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
        run: |_, line| with_two_paths(line, files::copy),
    },
    Command {
        name: "move",
        argument: "{path} {to}",
        description: "move or rename a file or folder",
        run: |_, line| with_two_paths(line, files::move_to),
    },
    Command {
        name: "remove",
        argument: "{path}",
        description: "delete a file or an empty folder",
        run: |_, path| with_path(path, files::remove),
    },
    Command {
        name: "format",
        argument: "",
        description: "delete all files on the unoKernel partition",
        run: |_, answer| format_storage(answer),
    },
    Command {
        name: "sudo",
        argument: "{command}",
        description: "run a command as root, who may do everything",
        run: |system, line| people::run_as_root(system, line),
    },
    Command {
        name: "users",
        argument: "{change} {name}",
        description: "list the users, or add, remove, password",
        run: |_, line| people::list_or_change(line),
    },
    Command {
        name: "signin",
        argument: "",
        description: "let someone else use the device",
        run: |_, _| people::change_user(),
    },
    Command {
        name: "signout",
        argument: "",
        description: "stop all programs of this user",
        run: |_, _| people::sign_out(),
    },
    Command {
        name: "name",
        argument: "{name}",
        description: "show or change what the device is called",
        run: |_, name| people::name_device(name),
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
        name: "battery",
        argument: "",
        description: "show the battery and the lid of a laptop",
        run: |_, _| power::print_state(),
    },
    Command {
        name: "wifi",
        argument: "{join} {network}",
        description: "show or join Wi-Fi networks, or leave, forget, restart",
        run: |_, line| wifi::run(line),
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
        run: |_, _| match clock::time() {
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

pub(super) fn help() {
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
