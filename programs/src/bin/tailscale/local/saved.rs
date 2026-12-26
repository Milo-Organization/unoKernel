//! What has to stay after a restart: the keys that say who this device is, and whether
//! it should connect. The file is only for root.

use crate::server::stream::Server;
use crate::tunnel::noise::{Digits, Pair, parse_key};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use uno::users::{self, rights};
use uno::{Error, files};

const FILE: &str = "/tailscale.txt";
/// Where people sign in, unless they have a server of their own.
pub const USUAL_SERVER: &str = "https://controlplane.tailscale.com";

pub struct Saved {
    pub machine: Pair,
    pub node: Pair,
    pub server: String,
    /// Stands for this device in reports, which we do not send.
    pub log: Pair,
    /// Only root can read this, so whoever knows it has root.
    pub proof: String,
    pub is_on: bool,
}

/// Makes up a text that nobody can guess.
fn new_proof() -> String {
    let mut bytes = [0; 16];
    uno::fill_with_random(&mut bytes);
    format!("{}", Digits(&bytes))
}

fn read_file() -> Option<String> {
    let (mut data, mut buffer) = (Vec::new(), [0; 1024]);
    while let Ok(count @ 1..) = files::read(FILE, data.len() as u64, &mut buffer) {
        data.extend_from_slice(&buffer[..count]);
    }
    String::from_utf8(data).ok()
}

fn field<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let mut lines = text.lines();
    lines.find_map(|line| line.strip_prefix(name)?.strip_prefix(' '))
}

/// The proof of having root, for the program that a person uses.
pub fn read_proof() -> Option<String> {
    field(&read_file()?, "proof").map(Into::into)
}

impl Saved {
    /// Reads the file. What is missing there gets made up.
    pub fn load() -> Self {
        let text = read_file().unwrap_or_default();
        let pair = |name| {
            let secret = field(&text, name).and_then(|text| parse_key(text, ""));
            secret.map_or_else(Pair::new, Pair::from_secret)
        };
        let server = field(&text, "server").filter(|server| Server::parse(server).is_some());
        Self {
            machine: pair("machine"),
            node: pair("node"),
            log: pair("log"),
            server: server.unwrap_or(USUAL_SERVER).into(),
            proof: field(&text, "proof").map_or_else(new_proof, Into::into),
            is_on: field(&text, "on") == Some("yes"),
        }
    }

    pub fn store(&self) -> Result<(), Error> {
        let secret = |pair: &Pair| format!("{}", Digits(&pair.secret));
        let text = format!(
            "machine {}\nnode {}\nlog {}\nserver {}\nproof {}\non {}\n",
            secret(&self.machine),
            secret(&self.node),
            secret(&self.log),
            self.server,
            self.proof,
            if self.is_on { "yes" } else { "no" },
        );
        // Nobody else may read it, not even for a moment.
        if files::describe(FILE).is_err() {
            files::write(FILE, b"")?;
        }
        users::set_rights(FILE, None, rights::PRIVATE)?;
        files::write(FILE, text.as_bytes())
    }
}
