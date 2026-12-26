//! How other programs on this device talk to the part in the background. They send one
//! line, and get some lines back.

use alloc::string::String;
use alloc::vec::Vec;
use uno::channels::{Channel, Offer};
use uno::screen::Wait;
use uno::tailscale::NAME;
use uno::{Error, uptime};

const MAX_COMMAND: usize = 512;
/// How long a program may take for its line, in milliseconds.
const PATIENCE: u64 = 2000;
const MAX_VISITORS: usize = 16;

struct Visitor {
    channel: Channel,
    command: Vec<u8>,
    since: u64,
}

pub struct Door {
    offer: Offer,
    visitors: Vec<Visitor>,
}

impl Door {
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            offer: Offer::new(NAME)?,
            visitors: Vec::new(),
        })
    }

    pub fn add_inputs<'a>(&'a self, waits: &mut Vec<Wait<'a>>) {
        waits.push(self.offer.input());
        waits.extend(self.visitors.iter().map(|visitor| visitor.channel.input()));
    }

    /// Calls `answer` with each line that has come in.
    pub fn update(&mut self, mut answer: impl FnMut(&str) -> String) {
        while let Ok(channel) = self.offer.accept(0) {
            if self.visitors.len() == MAX_VISITORS {
                self.visitors.remove(0);
            }
            self.visitors.push(Visitor {
                channel,
                command: Vec::new(),
                since: uptime(),
            });
        }
        self.visitors.retain_mut(|visitor| {
            let mut buffer = [0; MAX_COMMAND];
            match visitor.channel.receive(&mut buffer, 0) {
                Ok(count @ 1..) => visitor.command.extend_from_slice(&buffer[..count]),
                Err(Error::TimedOut) => {}
                _ => return false,
            }
            let mut lines = visitor.command.split(|&byte| byte == b'\n');
            let line = lines.next().unwrap_or(&[]);
            if line.len() == visitor.command.len() {
                let is_fine = line.len() <= MAX_COMMAND && uptime() - visitor.since < PATIENCE;
                return is_fine;
            }
            let text = answer(str::from_utf8(line).unwrap_or(""));
            for part in text.as_bytes().chunks(4096) {
                // Whoever does not read it misses the rest.
                if visitor.channel.send_now(part).is_err() {
                    break;
                }
            }
            false
        });
    }
}
