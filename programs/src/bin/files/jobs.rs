//! What the window does to start, watch and stop longer work.

use super::Browser;
use super::work::{self, Step, Work};
use alloc::format;
use alloc::string::ToString;
use alloc::vec;
use uno::Error;
use uno::windows::CopiedText;

/// No path is longer, not even with something before it.
const MOST: usize = 4096;

impl Browser {
    /// Chooses what "paste" copies or moves, in this window or another one.
    pub fn remember(&mut self, moves: bool) {
        let name = self.chosen_name();
        if name.is_empty() || self.work.is_some() {
            return;
        }
        let path = self.view.folder.clone() + &name;
        if moves && work::is_drive(&path) {
            self.complain("a stick cannot be moved".to_string());
            return;
        }
        if let Err(error) = self.window.copy(&work::to_text(&path, moves)) {
            self.complain(error.to_string());
            return;
        }
        self.needs_space = false;
        self.view.status = if moves {
            format!("{name} moves to where you paste it")
        } else {
            format!("{name} is ready to paste into any folder. Control and X moves it instead")
        };
        self.view.is_problem = false;
        self.is_dirty = true;
    }

    /// Asks the desktop for what was copied. The answer comes as an event.
    pub fn ask_for_copied(&mut self) {
        // One after the other.
        if self.work.is_some() {
            return;
        }
        if let Err(error) = self.window.paste() {
            self.complain(error.to_string());
        }
    }

    pub fn paste(&mut self, length: u32, secret: u64) -> Result<(), Error> {
        if self.work.is_some() || self.view.asking.is_some() {
            return Ok(());
        }
        let text = CopiedText::new(length, secret)?;
        let mut bytes = vec![0; text.len().min(MOST)];
        let length = text.read(&mut bytes);
        let found = str::from_utf8(&bytes[..length]).ok();
        let Some((from, moves)) = found.and_then(work::from_text) else {
            self.complain("what was copied last is not a file".to_string());
            return Ok(());
        };
        let folder = &self.view.folder;
        let is_here = from.rsplit_once('/').map(|(old, _)| old) == folder.strip_suffix('/');
        if moves && is_here {
            self.complain("it is in this folder already".to_string());
            return Ok(());
        }
        let work = if moves {
            Work::move_to(from, folder)
        } else {
            Work::copy(from, folder)
        };
        if matches!(work, Err(Error::BadName)) {
            self.complain("a folder cannot go into itself".to_string());
        } else {
            self.start(work);
        }
        Ok(())
    }

    pub fn start(&mut self, work: Result<Work, Error>) {
        match work {
            Ok(work) => self.work = Some(work),
            Err(error) => self.complain(error.to_string()),
        }
    }

    pub fn go_on_working(&mut self) {
        let Some(work) = &mut self.work else {
            return;
        };
        let result = work.step();
        if matches!(result, Ok(Step::Goes)) {
            let status = work.status();
            self.is_dirty |= self.view.status != status;
            self.view.status = status;
            self.view.is_problem = false;
            return;
        }
        if let Some(work) = self.work.take() {
            self.show_result(&work);
            if let Err(error) = result {
                self.complain(format!("cannot {} {}: {error}", work.verb, work.name));
            }
        }
    }

    pub fn stop_working(&mut self) {
        if let Some(mut work) = self.work.take() {
            work.stop();
            self.show_result(&work);
            self.complain("this was stopped, and only a part of it is done".to_string());
        }
    }

    /// Chooses what is new, or what comes after something that is gone.
    fn show_result(&mut self, work: &Work) {
        let place = self.view.chosen;
        self.refresh(&work.name);
        if self.chosen_name() != work.name {
            let last = self.view.entries.len().saturating_sub(1);
            self.view.chosen = place.min(last);
            self.show_chosen();
        }
    }
}
