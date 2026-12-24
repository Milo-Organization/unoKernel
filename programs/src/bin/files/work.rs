//! Copies, moves and deletes files and folders in small steps, so that the window
//! keeps working.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use uno::{Error, files};

/// How much gets copied at once.
const STEP: usize = 256 * 1024;

enum Job {
    Copy {
        from: String,
        to: String,
        is_folder: bool,
    },
    /// Deletes a file, or a folder with everything in it.
    Delete(String),
    /// Deletes a folder after everything in it is gone.
    DeleteEmpty(String),
}

/// A file that is being copied.
struct Running {
    from: String,
    to: String,
    size: u64,
    changed: u64,
    done: u64,
}

/// The size of a file, and when it changed. Folders have none.
type State = Option<(u64, u64)>;

pub struct Work {
    /// What is left to do. The last one is next.
    jobs: Vec<Job>,
    running: Option<Running>,
    buffer: Vec<u8>,
    /// For moving: everything that was copied, which goes away at the end.
    moved: Option<Vec<(String, State)>>,
    /// How many files and folders are gone already.
    deleted: usize,
    /// What to choose in the folder afterwards.
    pub name: String,
    /// Like "copy", for messages.
    pub verb: &'static str,
}

pub enum Step {
    Goes,
    Finished,
}

/// The text that says which file to paste. Without the word before it, it is only
/// the path, which makes sense in other programs too.
pub fn to_text(path: &str, moves: bool) -> String {
    format!("{}{path}", if moves { CUT } else { "" })
}

/// The path in the text, and whether to move it.
pub fn from_text(text: &str) -> Option<(&str, bool)> {
    let text = text.trim_end_matches('\n');
    let (path, moves) = match text.strip_prefix(CUT) {
        Some(path) => (path, true),
        None => (text, false),
    };
    let is_path = path.len() > 1 && path.starts_with('/') && !path.contains('\n');
    is_path.then(|| (path.trim_end_matches('/'), moves))
}

const CUT: &str = "cut ";
const DRIVES: &str = "/drives";

/// The stick or card that a path is on, or nothing for the kernel's own disk.
fn drive_of(path: &str) -> Option<&str> {
    let rest = path.strip_prefix(DRIVES)?.strip_prefix('/')?;
    rest.split('/').next()
}

/// Is it a stick itself, or the folder of all sticks? These have to stay.
pub fn is_drive(path: &str) -> bool {
    let path = path.trim_end_matches('/');
    path.eq_ignore_ascii_case(DRIVES)
        || path
            .rsplit_once('/')
            .is_some_and(|(folder, _)| folder.eq_ignore_ascii_case(DRIVES))
}

/// The last part of a path.
fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Finds a name that is free: "photo copy.jpg", then "photo copy 2.jpg".
fn free_name(folder: &str, name: &str) -> Result<String, Error> {
    let (base, ending) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    };
    for number in 0..1000 {
        let addition = match number {
            0 => String::new(),
            1 => " copy".to_string(),
            _ => format!(" copy {number}"),
        };
        let new = format!("{base}{addition}{ending}");
        match files::describe(&format!("{folder}{new}")) {
            Ok(_) => {}
            Err(Error::NotFound) => return Ok(new),
            Err(error) => return Err(error),
        }
    }
    Err(Error::AlreadyExists)
}

/// Is `path` this folder, or something in it? Drives do not care about capital
/// letters, so this does not either.
fn is_inside(path: &str, folder: &str) -> bool {
    path.split_at_checked(folder.len())
        .is_some_and(|(start, rest)| {
            start.eq_ignore_ascii_case(folder) && (rest.is_empty() || rest.starts_with('/'))
        })
}

impl Work {
    fn new(verb: &'static str, name: &str, jobs: Vec<Job>) -> Self {
        Self {
            jobs,
            running: None,
            buffer: Vec::new(),
            moved: None,
            deleted: 0,
            name: name.to_string(),
            verb,
        }
    }

    /// `folder` ends with a slash.
    pub fn copy(from: &str, folder: &str) -> Result<Self, Error> {
        let is_folder = files::describe(from)?.folder != 0;
        // It would copy its own copy, and never end.
        if is_folder && is_inside(folder, from) {
            return Err(Error::BadName);
        }
        let name = free_name(folder, name_of(from))?;
        let first = Job::Copy {
            from: from.to_string(),
            to: format!("{folder}{name}"),
            is_folder,
        };
        Ok(Self {
            buffer: vec![0; STEP],
            ..Self::new("copy", &name, vec![first])
        })
    }

    /// Moves something. On the same disk, that is done right away.
    pub fn move_to(from: &str, folder: &str) -> Result<Self, Error> {
        if is_drive(from) {
            return Err(Error::BadName);
        }
        if drive_of(from) != drive_of(folder) {
            return Ok(Self {
                moved: Some(Vec::new()),
                verb: "move",
                ..Self::copy(from, folder)?
            });
        }
        let is_folder = files::describe(from)?.folder != 0;
        if is_folder && is_inside(folder, from) {
            return Err(Error::BadName);
        }
        let name = free_name(folder, name_of(from))?;
        files::move_to(from, &format!("{folder}{name}"))?;
        Ok(Self::new("move", &name, Vec::new()))
    }

    /// Deletes a file, or a folder with everything in it.
    pub fn delete(path: &str) -> Result<Self, Error> {
        if is_drive(path) {
            return Err(Error::BadName);
        }
        let job = Job::Delete(path.to_string());
        Ok(Self::new("delete", name_of(path), vec![job]))
    }

    /// Does the next part.
    pub fn step(&mut self) -> Result<Step, Error> {
        let result = self.try_step();
        if result.is_err() {
            self.stop();
        }
        result
    }

    fn try_step(&mut self) -> Result<Step, Error> {
        if self.running.is_some() {
            return self.go_on_copying();
        }
        let Some(job) = self.jobs.pop() else {
            // Everything has arrived, so the old ones can go. The last ones go
            // first, because they are inside of the others. A folder that got
            // something new in the meantime stays.
            let Some((old, before)) = self.moved.as_mut().and_then(Vec::pop) else {
                return Ok(Step::Finished);
            };
            if let Some(before) = before {
                let info = files::describe(&old)?;
                // The copy does not have what is new.
                if (info.size, info.changed) != before {
                    return Err(Error::AlreadyInUse);
                }
            }
            return self.remove(&old);
        };
        match job {
            Job::Copy {
                from,
                to,
                is_folder: true,
            } => {
                files::make_folder(&to)?;
                for info in files::list(&from) {
                    let info = info?;
                    self.jobs.push(Job::Copy {
                        from: format!("{from}/{}", info.name()),
                        to: format!("{to}/{}", info.name()),
                        is_folder: info.folder != 0,
                    });
                }
                self.has_copied(from, None);
            }
            Job::Copy { from, to, .. } => {
                let info = files::describe(&from)?;
                files::write(&to, &[])?;
                self.running = Some(Running {
                    from,
                    to,
                    size: info.size,
                    changed: info.changed,
                    done: 0,
                });
            }
            Job::Delete(path) => {
                if files::describe(&path)?.folder == 0 {
                    return self.remove(&path);
                }
                let place = self.jobs.len();
                for info in files::list(&path) {
                    let inside = format!("{path}/{}", info?.name());
                    self.jobs.push(Job::Delete(inside));
                }
                self.jobs.insert(place, Job::DeleteEmpty(path));
            }
            Job::DeleteEmpty(path) => return self.remove(&path),
        }
        Ok(Step::Goes)
    }

    fn go_on_copying(&mut self) -> Result<Step, Error> {
        let Some(running) = &mut self.running else {
            return Ok(Step::Goes);
        };
        let count = files::read(&running.from, running.done, &mut self.buffer)?;
        if count > 0 {
            files::write_at(&running.to, running.done, &self.buffer[..count])?;
            running.done += count as u64;
        }
        // Asking again only to hear that there is no more can be left out.
        if count == 0 || running.done == running.size {
            // Part of it would be lost if the old one went away now.
            if running.done < running.size {
                return Err(Error::NotFound);
            }
            if let Some(running) = self.running.take() {
                self.has_copied(running.from, Some((running.size, running.changed)));
            }
        }
        Ok(Step::Goes)
    }

    fn has_copied(&mut self, from: String, state: State) {
        if let Some(moved) = &mut self.moved {
            moved.push((from, state));
        }
    }

    fn remove(&mut self, path: &str) -> Result<Step, Error> {
        files::remove(path)?;
        self.deleted += 1;
        Ok(Step::Goes)
    }

    /// Half a file would look like a whole one, so it goes away.
    pub fn stop(&mut self) {
        if let Some(running) = self.running.take() {
            let _ = files::remove(&running.to);
        }
        self.jobs.clear();
        self.moved = None;
    }

    pub fn status(&self) -> String {
        if let Some(running) = &self.running {
            let percent = (running.done * 100).checked_div(running.size);
            let percent = percent.unwrap_or(100);
            let name = name_of(&running.from);
            return format!("Copying {name}, {percent}%. Escape stops it.");
        }
        match self.deleted {
            0 => "Working…".to_string(),
            count => format!("Deleted {count} so far. Escape stops it."),
        }
    }
}
