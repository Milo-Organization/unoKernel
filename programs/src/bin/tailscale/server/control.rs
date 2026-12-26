//! Signing in to the network, and hearing about everything that changes in it.

use crate::local::saved::Saved;
use crate::server::control_stream::{ControlStream, VERSION, ask_for_key};
use crate::server::http::Http;
use crate::server::json::{Json, Quoted};
use crate::server::stream::{Problem, Server};
use crate::tunnel::noise::{Digits, Key, Pair};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use uno::network::Place;
use uno::screen::Wait;
use uno::threads::{self, Thread};

/// The server says something at least this often, in milliseconds.
const QUIET: u64 = 125_000;
const MAX_DELAY: u64 = 60_000;

/// What the others have to know about this device.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    /// The number of the relay server where it listens.
    pub home: u16,
    /// Where it could be reached. The first ones are in the local network.
    pub places: Vec<Place>,
    pub local: usize,
}

#[allow(clippy::large_enum_variant, reason = "there is only one")]
enum State {
    Off,
    Failed {
        until: u64,
    },
    Connecting(Thread<Result<Http, Problem>>),
    /// The request asks who we are. It gets its answer after the person has signed in,
    /// if there is a link already.
    SigningIn {
        http: Http,
        request: u32,
    },
    Open {
        http: Http,
        /// Its answer never ends.
        map: u32,
        heard: u64,
        /// What the server knows, and the request that told it that.
        told: About,
        telling: Option<u32>,
    },
}

pub struct Control {
    state: State,
    /// Where the person has to sign in.
    pub link: Option<String>,
    pub problem: Option<Problem>,
    tries: u32,
    /// The key that we had before, for the server to know that it is still us.
    old_key: Option<Key>,
}

/// What happened since the last time.
#[derive(Default)]
pub struct News {
    pub messages: Vec<Json>,
    /// The keys of the device are different now.
    pub has_new_key: bool,
}

fn connect(server: &Server, machine: &Pair) -> Result<Http, Problem> {
    let key = ask_for_key(server)?;
    Http::new(ControlStream::new(server, &key, machine)?)
}

/// Describes this device.
fn describe(saved: &Saved, about: &About) -> String {
    let name = &mut [0; 32];
    let name = uno::users::device_name(name);
    format!(
        r#"{{"OS":"unoKernel","Hostname":{},"IPNVersion":"1.80.0-unoKernel","GoArch":"amd64","BackendLogID":"{}","NoLogsNoSupport":true,"NetInfo":{{"PreferredDERP":{},"WorkingUDP":{}}}}}"#,
        Quoted(name),
        Digits(&saved.log.public),
        about.home,
        about.places.len() > about.local,
    )
}

fn map_request(saved: &Saved, disco: &Key, about: &About, is_stream: bool) -> String {
    let places: Vec<_> = { about.places.iter() }
        .map(|(address, port)| format!("\"{address}:{port}\""))
        .collect();
    // Which of them are in the local network, and which are what others see.
    let kinds: Vec<_> = (0..about.places.len())
        .map(|place| if place < about.local { "1" } else { "2" })
        .collect();
    format!(
        r#"{{"Version":{VERSION},"KeepAlive":{is_stream},"NodeKey":"nodekey:{}","DiscoKey":"discokey:{}","Stream":{is_stream},"OmitPeers":{},"Hostinfo":{},"Endpoints":[{}],"EndpointTypes":[{}]}}"#,
        Digits(&saved.node.public),
        Digits(disco),
        !is_stream,
        describe(saved, about),
        places.join(","),
        kinds.join(","),
    )
}

/// The answer to a request as JSON, or what the server says instead.
fn read_answer(status: u16, data: &[u8]) -> Result<Json, Problem> {
    if status != 200 {
        let text = String::from_utf8_lossy(data);
        let text = text.trim().chars().take(200).collect::<String>();
        return Err(format!("the server refuses: {text} ({status})"));
    }
    Json::parse(data).ok_or_else(|| "the server gives a strange answer".into())
}

impl Control {
    pub fn new() -> Self {
        Self {
            state: State::Off,
            link: None,
            problem: None,
            tries: 0,
            old_key: None,
        }
    }

    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Open { .. })
    }

    /// Is something going on that nothing wakes us up for?
    pub fn is_connecting(&self) -> bool {
        matches!(self.state, State::Connecting(_))
    }

    pub fn start(&mut self) {
        if matches!(self.state, State::Off) {
            (self.tries, self.problem) = (0, None);
            self.state = State::Failed { until: 0 };
        }
    }

    pub fn stop(&mut self) {
        *self = Self::new();
    }

    pub fn input(&self) -> Option<Wait<'_>> {
        match &self.state {
            State::SigningIn { http, .. } | State::Open { http, .. } => Some(http.input()),
            _ => None,
        }
    }

    /// Goes on with whatever is there to do.
    pub fn update(&mut self, saved: &mut Saved, disco: &Key, about: &About, now: u64) -> News {
        let mut news = News::default();
        let result = self.go_on(saved, disco, about, now, &mut news);
        if let Err(problem) = result {
            self.problem = Some(problem);
            let delay = 1000 << self.tries.min(6);
            self.tries += 1;
            self.state = State::Failed {
                until: now + delay.min(MAX_DELAY),
            };
        }
        news
    }

    fn go_on(
        &mut self,
        saved: &mut Saved,
        disco: &Key,
        about: &About,
        now: u64,
        news: &mut News,
    ) -> Result<(), Problem> {
        let host = Server::parse(&saved.server).ok_or("the link to the server is wrong")?;
        match &mut self.state {
            State::Off => {}
            State::Failed { until } if now < *until => {}
            State::Failed { .. } => {
                let machine = saved.machine.clone();
                let thread = threads::start(move || connect(&host, &machine));
                self.state = State::Connecting(thread.map_err(|error| format!("{error}"))?);
            }
            State::Connecting(thread) => {
                if thread.is_done()
                    && let State::Connecting(thread) =
                        core::mem::replace(&mut self.state, State::Off)
                {
                    let http = thread.wait()?;
                    self.ask_who(http, saved, about)?;
                }
            }
            State::SigningIn { http, request } => {
                while http.update()? {}
                if let Some((status, data)) = http.take(*request) {
                    let answer = read_answer(status, &data);
                    if answer.is_err() {
                        // The link may be too old.
                        self.link = None;
                    }
                    let answer = answer?;
                    self.handle_sign_in(&answer, saved, disco, about, now, news)?;
                }
            }
            State::Open {
                http,
                map,
                heard,
                told,
                telling,
            } => {
                while http.update()? {}
                while let Some(message) = http.take_message(*map) {
                    *heard = now;
                    (self.tries, self.problem) = (0, None);
                    let message = Json::parse(&message).ok_or("the server sends damaged data")?;
                    news.messages.push(message);
                }
                if let Some((status, data)) = http.take(*map) {
                    read_answer(status, &data)?;
                    return Err("the server has stopped to answer".into());
                }
                if now.saturating_sub(*heard) > QUIET {
                    return Err("the server is gone".into());
                }
                if let Some(request) = *telling {
                    if let Some((status, data)) = http.take(request) {
                        *telling = None;
                        if status != 200 {
                            read_answer(status, &data)?;
                        }
                    }
                } else if told != about {
                    let request = map_request(saved, disco, about, false);
                    *telling = Some(http.post(&host.host, "/machine/map", &request)?);
                    *told = about.clone();
                }
            }
        }
        Ok(())
    }

    /// Asks the server whether it knows this device.
    fn ask_who(&mut self, mut http: Http, saved: &Saved, about: &About) -> Result<(), Problem> {
        let mut body = format!(
            r#"{{"Version":{VERSION},"NodeKey":"nodekey:{}","Hostinfo":{}"#,
            Digits(&saved.node.public),
            describe(saved, about),
        );
        if let Some(old) = &self.old_key {
            body += &format!(r#","OldNodeKey":"nodekey:{}""#, Digits(old));
        }
        if let Some(link) = &self.link {
            body += &format!(r#","Followup":{}"#, Quoted(link));
        }
        body.push('}');
        let host = Server::parse(&saved.server).map_or(String::new(), |server| server.host);
        let request = http.post(&host, "/machine/register", &body)?;
        self.state = State::SigningIn { http, request };
        Ok(())
    }

    fn handle_sign_in(
        &mut self,
        answer: &Json,
        saved: &mut Saved,
        disco: &Key,
        about: &About,
        now: u64,
        news: &mut News,
    ) -> Result<(), Problem> {
        let State::SigningIn { mut http, .. } = core::mem::replace(&mut self.state, State::Off)
        else {
            return Ok(());
        };
        let problem = answer.get("Error").text();
        if !problem.is_empty() {
            self.link = None;
            return Err(problem.into());
        }
        let link = answer.get("AuthURL").text();
        if !link.is_empty() {
            // Only something that a browser can open, because people get to see it.
            if Server::parse(
                link.split('/')
                    .take(3)
                    .collect::<Vec<_>>()
                    .join("/")
                    .as_str(),
            )
            .is_none()
            {
                return Err("the server gives a strange link".into());
            }
            self.link = Some(link.into());
            (self.problem, self.tries) = (None, 0);
            // The answer to this comes as soon as someone has signed in there.
            return self.ask_who(http, saved, about);
        }
        if answer.get("NodeKeyExpired").bool() == Some(true) {
            self.old_key = Some(saved.node.public);
            saved.node = Pair::new();
            news.has_new_key = true;
            self.link = None;
            return self.ask_who(http, saved, about);
        }
        (self.link, self.old_key) = (None, None);
        if answer.get("MachineAuthorized").bool() == Some(false) {
            self.problem = Some("someone has to approve this device first".into());
        }
        let host = Server::parse(&saved.server).map_or(String::new(), |server| server.host);
        let request = map_request(saved, disco, about, true);
        let map = http.post(&host, "/machine/map", &request)?;
        self.state = State::Open {
            http,
            map,
            heard: now,
            told: About::default(),
            telling: None,
        };
        Ok(())
    }

    /// Tells the server that this device does not belong to the network any more. That
    /// works without waiting for an answer.
    pub fn sign_out(&mut self, saved: &Saved) {
        let state = core::mem::replace(&mut self.state, State::Off);
        if let State::Open { mut http, .. } = state {
            let body = format!(
                r#"{{"Version":{VERSION},"NodeKey":"nodekey:{}","Expiry":"1970-01-01T00:02:03Z","Hostinfo":{}}}"#,
                Digits(&saved.node.public),
                describe(saved, &About::default()),
            );
            let host = Server::parse(&saved.server).map_or(String::new(), |server| server.host);
            if let Ok(request) = http.post(&host, "/machine/register", &body) {
                let until = uno::uptime() + 3000;
                while http.take(request).is_none() && uno::uptime() < until {
                    if http.update().is_err() {
                        break;
                    }
                    uno::sleep(20);
                }
            }
        }
        self.stop();
    }
}
