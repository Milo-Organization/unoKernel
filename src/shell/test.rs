//! Checks the prompt, and files with it.

use super::{
    COMMANDS, LINE_LENGTH, Line, System, commands_in, execute, find_location, read_autostart,
    split_path,
};
use crate::abi::{BLOCK_SIZE, Error};
use crate::boot::firmware::Location;
use crate::input::keyboard::Key;
use crate::storage::{files, unofs::Path};
use crate::{println, process::task};

pub(super) fn test_files(system: &System) {
    let is = |path: &str, expected: &[u8]| {
        let mut buffer = [0; 100];
        let path = Path::TOP.join(path).expect("the path is fine");
        files::read(&path, 0, &mut buffer).is_ok_and(|count| &buffer[..count] == expected)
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
    assert_eq!(files::describe(&path).err(), Some(Error::NotFound));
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
        "wifi",
        "wifi join",
        "wifi join 1",
        "wifi forget nowhere",
        "wifi leave",
        "wifi restart",
        "wifi dance",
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
