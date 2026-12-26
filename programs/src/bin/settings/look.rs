//! Finds out what a page shows.

use super::view::{Allowed, Model, Network, Page, Person, Task};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use uno::system::{self, WifiInfo, wifi};
use uno::{files, network, sound, users};

pub fn name_of(network: &WifiInfo) -> String {
    String::from_utf8_lossy(network.name_bytes()).into_owned()
}

/// Finds out what the page that is open shows.
pub fn look_around(page: Page) -> Model {
    let mut model = Model::default();
    match page {
        Page::Network => {
            model.address = Some(match network::own_address() {
                Ok(address) => Ok(address.octets()),
                Err(error) => Err(error.to_string()),
            });
            model.wifi = wifi::current()
                .ok()
                .map(|current| (current.state, name_of(&current)));
            model.networks = wifi::networks()
                .map(|network| Network {
                    name: name_of(&network),
                    security: network.security,
                    signal: network.signal,
                })
                .collect();
        }
        Page::Sound => {
            model.volume = Some(sound::volume().map_err(|error| error.to_string()));
        }
        Page::Keyboard => {
            model.layouts = system::layouts()
                .map(|name| name.as_str().to_string())
                .collect();
            model.layout = system::layout().unwrap_or(0);
            model.chosen_layouts = system::chosen_layouts().unwrap_or_default();
        }
        Page::Clock => {
            // Only whole minutes, so that it does not change all the time.
            let time = uno::time().map(|time| time - time % 60);
            model.clock = Some(time.map_err(|error| error.to_string()));
            model.shift = system::clock_shift().unwrap_or(0);
        }
        Page::Accounts => {
            let me = users::who().user;
            model.accounts = users::accounts()
                .map(|account| Person {
                    number: account.number as u16,
                    name: account.name().to_string(),
                    is_safe: account.has_password != 0,
                    is_me: account.number == u32::from(me),
                })
                .collect();
        }
        Page::Programs => model.programs = programs(),
        Page::Device => {
            model.device_name = users::device_name(&mut [0; _]).to_string();
            model.memory = uno::memory();
            model.screen = uno::screen_size();
            model.running = uno::uptime() / 60_000;
            model.files = Some(files::space().map_err(|error| error.to_string()));
            // Only whole minutes, so that it does not change all the time.
            let time = uno::time().map(|time| time - time % 60);
            model.clock = Some(time.map_err(|error| error.to_string()));
            let power = system::power();
            model.power = (power.state, power.percent, power.minutes);
        }
        Page::Tasks => {
            model.tasks = system::tasks()
                .map(|task| Task {
                    id: task.id,
                    name: task.name().to_string(),
                    is_program: task.is_program != 0,
                    threads: task.threads,
                    is_running: task.is_running != 0,
                })
                .collect();
        }
    }
    model
}

/// The folder for programs that did not come with the system.
const FOLDER: &str = "/programs/";
/// Everything that people start comes from this one, so it has no limits.
const DESKTOP: &str = "desktop";

/// All programs that can have limits: those that came with the system, those that
/// someone has added, and those that have limits already.
fn programs() -> Vec<Allowed> {
    let mut all: Vec<Allowed> = Vec::new();
    let mut add = |path: &str, limits| {
        let mut same = all.iter_mut();
        if let Some(same) = same.find(|other| other.path.eq_ignore_ascii_case(path)) {
            same.limits |= limits;
            return;
        }
        let name = path.rsplit('/').next().unwrap_or(path);
        all.push(Allowed {
            path: path.to_string(),
            name: name.to_string(),
            is_added: path.contains('/'),
            limits,
        });
    };
    for place in 0.. {
        match system::program_name(place, &mut [0; 64]) {
            Some(DESKTOP) => {}
            Some(name) => add(name, 0),
            None => break,
        }
    }
    for entry in files::list(FOLDER).map_while(Result::ok) {
        if entry.folder == 0 {
            add(&(FOLDER.to_string() + entry.name()), 0);
        }
    }
    for info in users::all_limits() {
        add(info.program(), info.what);
    }
    all.sort_by_cached_key(|program| (program.name.to_lowercase(), program.is_added));
    all
}
