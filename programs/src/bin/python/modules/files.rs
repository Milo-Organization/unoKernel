//! Open files, and others that work like them.

use crate::running::machine::Machine;
use crate::values::types::{self, Entry};
use crate::values::value::{Given, Outcome, Takes, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::{Cell, RefCell};
use uno::Error;
use uno::files;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Disk,
    /// Only in memory, like `io.StringIO`.
    Memory,
    Input,
    Output,
}

pub struct OpenFile {
    pub kind: FileKind,
    path: String,
    mode: String,
    is_text: bool,
    reads: bool,
    writes: bool,
    appends: bool,
    is_closed: Cell<bool>,
    content: RefCell<Vec<u8>>,
    /// In bytes.
    position: Cell<usize>,
    /// Everything from here on is not on the disk yet.
    changed: Cell<Option<usize>>,
}

/// An exception for something that the kernel could not do.
pub fn system_error(machine: &Machine, error: Error, path: &str) -> Value {
    let (class, number, message) = match error {
        Error::NotFound => ("FileNotFoundError", 2, "No such file or directory"),
        Error::AlreadyExists => ("FileExistsError", 17, "File exists"),
        Error::NotAFolder => ("NotADirectoryError", 20, "Not a directory"),
        Error::IsAFolder => ("IsADirectoryError", 21, "Is a directory"),
        Error::NotEmpty => ("OSError", 39, "Directory not empty"),
        Error::Full => ("OSError", 28, "No space left on device"),
        Error::BadName => ("OSError", 22, "Invalid argument"),
        Error::NotAllowed => ("PermissionError", 13, "Permission denied"),
        Error::ReadOnly => ("OSError", 30, "Read-only file system"),
        Error::TimedOut => ("TimeoutError", 110, "Connection timed out"),
        Error::Refused => ("ConnectionRefusedError", 111, "Connection refused"),
        Error::NoNetwork => ("OSError", 101, "Network is unreachable"),
        _ => ("OSError", 5, "Input/output error"),
    };
    let arguments = vec![Value::Int(number), message.into(), path.into()];
    machine.error_with(class, arguments)
}

/// Reads all of a file.
pub fn read_all(path: &str) -> Result<Vec<u8>, Error> {
    let info = files::describe(path)?;
    if info.is_folder() {
        return Err(Error::IsAFolder);
    }
    let mut content = vec![0; info.size as usize];
    let count = files::read(path, 0, &mut content)?;
    content.truncate(count);
    Ok(content)
}

impl OpenFile {
    pub fn new(kind: FileKind, path: &str, is_text: bool, content: Vec<u8>) -> Self {
        Self {
            kind,
            path: path.into(),
            mode: match kind {
                FileKind::Input => "r".into(),
                FileKind::Output => "w".into(),
                _ => "r+".into(),
            },
            is_text,
            reads: kind != FileKind::Output,
            writes: kind != FileKind::Input,
            appends: false,
            is_closed: Cell::new(false),
            content: RefCell::new(content),
            position: Cell::new(0),
            changed: Cell::new(None),
        }
    }

    fn open(machine: &Machine, path: &str, mode: &str) -> Outcome<Self> {
        let has = |letter: char| mode.contains(letter);
        let ways = mode
            .chars()
            .filter(|letter| "rwax".contains(*letter))
            .count();
        if ways != 1 || !mode.chars().all(|letter| "rwaxbt+".contains(letter)) {
            let message = if mode.chars().all(|letter| "rwaxbt+".contains(letter)) {
                "must have exactly one of create/read/write/append mode".into()
            } else {
                format!("invalid mode: '{mode}'")
            };
            return Err(machine.value_error(message));
        }
        let failed = |error| system_error(machine, error, path);
        let content = match files::describe(path) {
            Ok(info) if info.is_folder() => return Err(failed(Error::IsAFolder)),
            Ok(_) if has('x') => return Err(failed(Error::AlreadyExists)),
            Ok(_) if has('w') => {
                files::write(path, &[]).map_err(failed)?;
                Vec::new()
            }
            Ok(_) => read_all(path).map_err(failed)?,
            Err(Error::NotFound) if !has('r') => {
                files::write(path, &[]).map_err(failed)?;
                Vec::new()
            }
            Err(error) => return Err(failed(error)),
        };
        let mut file = Self::new(FileKind::Disk, path, !has('b'), content);
        file.mode = mode.into();
        file.reads = has('r') || has('+');
        file.writes = !has('r') || has('+');
        file.appends = has('a');
        if has('a') {
            file.position.set(file.content.borrow().len());
        }
        Ok(file)
    }

    pub fn attribute(&self, name: &str) -> Option<Value> {
        Some(match name {
            "name" => self.path.as_str().into(),
            "mode" => self.mode.as_str().into(),
            "closed" => self.is_closed.get().into(),
            "encoding" if self.is_text => "utf-8".into(),
            "newlines" if self.is_text => Value::None,
            "errors" if self.is_text => "strict".into(),
            _ => return None,
        })
    }

    pub fn show(&self) -> String {
        if self.kind == FileKind::Memory {
            let name = if self.is_text { "StringIO" } else { "BytesIO" };
            return format!("<_io.{name} object>");
        }
        let name = crate::values::show::quoted(&self.path);
        if !self.is_text {
            return format!("<_io.BufferedReader name={name}>");
        }
        format!(
            "<_io.TextIOWrapper name={name} mode='{}' encoding='utf-8'>",
            self.mode
        )
    }

    fn check(&self, machine: &Machine, can: bool, what: &str) -> Outcome<()> {
        if self.is_closed.get() {
            return Err(machine.value_error("I/O operation on closed file."));
        }
        if !can {
            return Err(machine.error("UnsupportedOperation", format!("not {what}")));
        }
        Ok(())
    }

    /// Writes changes to the disk.
    pub fn save(&self) -> Result<(), Error> {
        if self.kind != FileKind::Disk {
            return Ok(());
        }
        let Some(from) = self.changed.take() else {
            return Ok(());
        };
        let content = self.content.borrow();
        files::write_at(&self.path, from as u64, &content[from.min(content.len())..])
    }

    pub fn write(&self, machine: &Machine, data: &[u8]) -> Outcome<()> {
        self.check(machine, self.writes, "writable")?;
        if self.kind == FileKind::Output {
            machine.write(&String::from_utf8_lossy(data));
            return Ok(());
        }
        let mut content = self.content.borrow_mut();
        let start = if self.appends {
            content.len()
        } else {
            self.position.get()
        };
        if content.len() < start {
            content.resize(start, 0);
        }
        let over = (content.len() - start).min(data.len());
        content[start..start + over].copy_from_slice(&data[..over]);
        content.extend_from_slice(&data[over..]);
        self.position.set(start + data.len());
        let changed = self.changed.get().unwrap_or(start).min(start);
        self.changed.set(Some(changed));
        drop(content);
        // Not everything has to wait until the end.
        if start - changed > 1 << 20 {
            self.save()
                .map_err(|error| system_error(machine, error, &self.path))?;
        }
        Ok(())
    }

    /// The bytes as the program wants them.
    fn value(&self, machine: &Machine, bytes: &[u8]) -> Outcome {
        if self.is_text {
            let text = machine.decode(bytes, "utf-8", "strict")?;
            return Ok(if text.contains('\r') && self.kind == FileKind::Disk {
                text.replace("\r\n", "\n").replace('\r', "\n").into()
            } else {
                text.into()
            });
        }
        Ok(Value::bytes(bytes.to_vec()))
    }

    fn read(&self, machine: &Machine, count: Option<usize>) -> Outcome {
        self.check(machine, self.reads, "readable")?;
        if self.kind == FileKind::Input {
            let mut text = String::new();
            while let Some(line) = machine.read_line("")? {
                text.push_str(&line);
                text.push('\n');
            }
            return Ok(text.into());
        }
        let content = self.content.borrow();
        let start = self.position.get().min(content.len());
        let rest = &content[start..];
        let mut length = count.unwrap_or(rest.len()).min(rest.len());
        if let (true, Some(count)) = (self.is_text, count) {
            // Characters, not bytes.
            let mut left = count;
            let mut at = 0;
            while left > 0 && at < rest.len() {
                at += 1;
                while at < rest.len() && rest[at] & 0xC0 == 0x80 {
                    at += 1;
                }
                left -= 1;
            }
            length = at;
        }
        self.position.set(start + length);
        self.value(machine, &rest[..length])
    }

    pub fn next_line(&self, machine: &Machine) -> Outcome<Option<Value>> {
        self.check(machine, self.reads, "readable")?;
        if self.kind == FileKind::Input {
            let line = machine.read_line("")?;
            return Ok(line.map(|line| format!("{line}\n").into()));
        }
        let content = self.content.borrow();
        let start = self.position.get().min(content.len());
        let rest = &content[start..];
        if rest.is_empty() {
            return Ok(None);
        }
        let end = rest.iter().position(|&byte| byte == b'\n');
        let length = end.map_or(rest.len(), |end| end + 1);
        self.position.set(start + length);
        self.value(machine, &rest[..length]).map(Some)
    }
}

impl Drop for OpenFile {
    fn drop(&mut self) {
        let _ = self.save();
    }
}

/// `open(path, mode)`
pub fn open(machine: &Machine, given: Given) -> Outcome {
    let names = [
        "file",
        "mode",
        "buffering",
        "encoding",
        "errors",
        "newline",
        "closefd",
        "opener",
    ];
    let [path, mode, ..] = given.fixed(machine, "open", names, 1)?;
    let path = path_of(machine, &path)?;
    let mode = if mode.is_missing() {
        "r".into()
    } else {
        machine.string(&mode)?
    };
    let file = OpenFile::open(machine, &path, &mode)?;
    let file = Rc::new(file);
    machine.remember_file(&file);
    Ok(Value::File(file))
}

/// Paths can be text, or objects like those of `pathlib`.
pub fn path_of(machine: &Machine, value: &Value) -> Outcome<String> {
    if let Some(text) = value.as_text() {
        return Ok(text.as_str().into());
    }
    if let Some(text) = machine.call_own(value, &machine.text("__fspath__"), vec![])? {
        return machine.string(&text);
    }
    if let Value::Bytes(bytes) = value {
        return Ok(String::from_utf8_lossy(bytes).into_owned());
    }
    let name = machine.type_name(value);
    Err(machine.type_error(format!(
        "expected str, bytes or os.PathLike object, not {name}"
    )))
}

fn this(machine: &Machine, given: &mut Given) -> Outcome<Rc<OpenFile>> {
    match given.this() {
        Value::File(file) => Ok(file),
        other => Err(types::wrong_object(machine, "file", &other)),
    }
}

fn write(machine: &Machine, file: &OpenFile, value: &Value) -> Outcome {
    if file.is_text {
        let Some(text) = value.as_text() else {
            let name = machine.type_name(value);
            return Err(machine.type_error(format!("write() argument must be str, not {name}")));
        };
        file.write(machine, text.as_str().as_bytes())?;
        return Ok(text.count().into());
    }
    let bytes = types::bytes::bytes_of(machine, value)?;
    file.write(machine, &bytes)?;
    Ok(bytes.len().into())
}

fn close(machine: &Machine, file: &OpenFile) -> Outcome {
    let result = file.save();
    if file.kind != FileKind::Output {
        file.is_closed.set(true);
    }
    result.map_err(|error| system_error(machine, error, &file.path))?;
    Ok(Value::None)
}

const METHODS: &[Entry] = &[
    ("read", |m, mut g| {
        let file = this(m, &mut g)?;
        let [count] = g.fixed(m, "read", ["size"], 0)?;
        let count = match &count {
            Value::Missing | Value::None => None,
            count => usize::try_from(m.index(count)?).ok(),
        };
        file.read(m, count)
    }),
    ("readline", |m, mut g| {
        let file = this(m, &mut g)?;
        match file.next_line(m)? {
            Some(line) => Ok(line),
            None if file.is_text => Ok("".into()),
            None => Ok(Value::bytes(vec![])),
        }
    }),
    ("readlines", |m, mut g| {
        let file = this(m, &mut g)?;
        let mut lines = Vec::new();
        while let Some(line) = file.next_line(m)? {
            lines.push(line);
        }
        Ok(Value::list(lines))
    }),
    ("write", |m, mut g| {
        let file = this(m, &mut g)?;
        let [value] = g.fixed(m, "write", ["text"], 1)?;
        write(m, &file, &value)
    }),
    ("writelines", |m, mut g| {
        let file = this(m, &mut g)?;
        let [lines] = g.fixed(m, "writelines", ["lines"], 1)?;
        m.each(&lines, |line| write(m, &file, &line).map(|_| true))?;
        Ok(Value::None)
    }),
    ("flush", |m, mut g| {
        let file = this(m, &mut g)?;
        if file.kind == FileKind::Output {
            m.flush();
        }
        file.save()
            .map_err(|error| system_error(m, error, &file.path))?;
        Ok(Value::None)
    }),
    ("close", |m, mut g| close(m, &*this(m, &mut g)?)),
    ("__enter__", |m, mut g| {
        let file = this(m, &mut g)?;
        file.check(m, true, "")?;
        Ok(Value::File(file))
    }),
    ("__exit__", |m, mut g| close(m, &*this(m, &mut g)?)),
    ("seek", |m, mut g| {
        let file = this(m, &mut g)?;
        let [offset, whence] = g.fixed(m, "seek", ["offset", "whence"], 1)?;
        file.check(m, true, "")?;
        let start = match if whence.is_missing() {
            0
        } else {
            m.index(&whence)?
        } {
            0 => 0,
            1 => file.position.get() as i64,
            _ => file.content.borrow().len() as i64,
        };
        let place = start + m.index(&offset)?;
        if place < 0 {
            return Err(m.value_error(format!("negative seek position {place}")));
        }
        file.position.set(place as usize);
        Ok(Value::Int(place))
    }),
    ("tell", |m, mut g| {
        Ok(this(m, &mut g)?.position.get().into())
    }),
    ("truncate", |m, mut g| {
        let file = this(m, &mut g)?;
        let [size] = g.fixed(m, "truncate", ["size"], 0)?;
        file.check(m, file.writes, "writable")?;
        let size = if size.is_missing() {
            file.position.get()
        } else {
            m.index(&size)? as usize
        };
        file.content.borrow_mut().resize(size, 0);
        if file.kind == FileKind::Disk {
            file.changed.set(None);
            let content = file.content.borrow();
            files::write(&file.path, &content)
                .map_err(|error| system_error(m, error, &file.path))?;
        }
        Ok(size.into())
    }),
    ("getvalue", |m, mut g| {
        let file = this(m, &mut g)?;
        let content = file.content.borrow();
        file.value(m, &content)
    }),
    ("readable", |m, mut g| Ok(this(m, &mut g)?.reads.into())),
    ("writable", |m, mut g| Ok(this(m, &mut g)?.writes.into())),
    ("seekable", |m, mut g| {
        let kind = this(m, &mut g)?.kind;
        Ok(matches!(kind, FileKind::Disk | FileKind::Memory).into())
    }),
    ("isatty", |m, mut g| {
        let kind = this(m, &mut g)?.kind;
        Ok(matches!(kind, FileKind::Input | FileKind::Output).into())
    }),
    ("__iter__", |m, mut g| Ok(Value::File(this(m, &mut g)?))),
    ("__next__", |m, mut g| m.next_or_stop(&g.this())),
];

pub fn prepare(machine: &Machine) {
    types::add(machine, &machine.types.file, Takes::Object, METHODS);
}
