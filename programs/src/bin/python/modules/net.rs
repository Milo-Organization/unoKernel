//! Connections to other devices. `socket` and `urllib` use this.

use super::files::system_error;
use super::text;
use crate::running::machine::Machine;
use crate::values::types::Entry;
use crate::values::types::bytes::bytes_of;
use crate::values::value::{Outcome, Value};
use alloc::format;
use alloc::rc::Rc;
use alloc::vec;
use core::cell::RefCell;
use core::net::Ipv4Addr;
use uno::network::{self, Connection, Listener};
use uno::tls;

enum Link {
    Plain(Connection),
    Secure(alloc::boxed::Box<tls::Connection>),
    Listener(Listener),
    Closed,
}

fn milliseconds(machine: &Machine, value: &Value) -> Outcome<u64> {
    Ok(match value {
        Value::Missing | Value::None => uno::FOREVER,
        value => (machine.float(value)?.max(0.0) * 1000.0) as u64,
    })
}

fn link(machine: &Machine, value: &Value) -> Outcome<Rc<RefCell<Link>>> {
    if let Value::Opaque(any) = value
        && let Ok(link) = any.clone().downcast::<RefCell<Link>>()
    {
        return Ok(link);
    }
    Err(machine.type_error("this is no connection"))
}

fn value(link: Link) -> Value {
    Value::Opaque(Rc::new(RefCell::new(link)))
}

fn closed(machine: &Machine) -> Value {
    machine.error_with("OSError", vec![Value::Int(9), "Bad file descriptor".into()])
}

pub const FUNCTIONS: &[Entry] = &[
    ("look_up", |m, g| {
        let [name] = g.fixed(m, "look_up", ["name"], 1)?;
        let name = text(m, &name)?;
        if let Ok(address) = name.parse::<Ipv4Addr>() {
            return Ok(format!("{address}").into());
        }
        match network::look_up(&name) {
            Ok(address) => Ok(format!("{address}").into()),
            Err(error) => Err(system_error(m, error, &name)),
        }
    }),
    ("own_address", |m, _| match network::own_address() {
        Ok(address) => Ok(format!("{address}").into()),
        Err(error) => Err(system_error(m, error, "")),
    }),
    ("ping", |m, g| {
        let [name, timeout] = g.fixed(m, "ping", ["name", "timeout"], 2)?;
        let (name, timeout) = (text(m, &name)?, milliseconds(m, &timeout)?);
        let time = network::look_up(&name).and_then(|address| network::ping(address, timeout));
        match time {
            Ok(time) => Ok((time as f64 / 1000.0).into()),
            Err(error) => Err(system_error(m, error, &name)),
        }
    }),
    ("connect", |m, g| {
        let names = ["host", "port", "timeout", "secure"];
        let [host, port, timeout, name] = g.fixed(m, "connect", names, 4)?;
        let (host, timeout) = (text(m, &host)?, milliseconds(m, &timeout)?);
        let port = u16::try_from(m.index(&port)?);
        let port = port.map_err(|_| m.error("OverflowError", "port must be 0-65535."))?;
        let fail = |error| system_error(m, error, &host);
        let address = match host.parse() {
            Ok(address) => address,
            Err(_) => network::look_up(&host).map_err(fail)?,
        };
        let connection = Connection::new((address, port), timeout).map_err(fail)?;
        if name.is_none() {
            return Ok(value(Link::Plain(connection)));
        }
        // The server has to prove that it has this name.
        match tls::Connection::new(connection, &text(m, &name)?, timeout) {
            Ok(connection) => Ok(value(Link::Secure(connection.into()))),
            Err(problem) => Err(m.error("OSError", problem.message())),
        }
    }),
    ("listen", |m, g| {
        let [port] = g.fixed(m, "listen", ["port"], 1)?;
        let port = m.index(&port)? as u16;
        match Listener::new(port) {
            Ok(listener) => Ok(value(Link::Listener(listener))),
            Err(uno::Error::AlreadyInUse) => {
                let arguments = vec![Value::Int(98), "Address already in use".into()];
                Err(m.error_with("OSError", arguments))
            }
            Err(error) => Err(system_error(m, error, "")),
        }
    }),
    ("accept", |m, g| {
        let [own, timeout] = g.fixed(m, "accept", ["listener", "timeout"], 2)?;
        let (own, timeout) = (link(m, &own)?, milliseconds(m, &timeout)?);
        let own = own.borrow();
        let Link::Listener(listener) = &*own else {
            return Err(closed(m));
        };
        let start = uno::uptime();
        loop {
            // Not for too long, so that Ctrl+C works.
            match listener.accept(timeout.min(200)) {
                Ok(connection) => {
                    let (address, port) =
                        connection.other_end().unwrap_or((Ipv4Addr::UNSPECIFIED, 0));
                    let place = vec![format!("{address}").into(), Value::Int(port.into())];
                    return Ok(Value::tuple(vec![
                        value(Link::Plain(connection)),
                        Value::tuple(place),
                    ]));
                }
                Err(uno::Error::TimedOut) if uno::uptime() - start < timeout => {
                    m.look_for_stop_now()?;
                }
                Err(error) => return Err(system_error(m, error, "")),
            }
        }
    }),
    ("send", |m, g| {
        let [own, data] = g.fixed(m, "send", ["link", "data"], 2)?;
        let (own, data) = (link(m, &own)?, bytes_of(m, &data)?);
        match &mut *own.borrow_mut() {
            Link::Plain(connection) => {
                connection
                    .send(&data)
                    .map_err(|error| system_error(m, error, ""))?;
            }
            Link::Secure(connection) => {
                connection
                    .send(&data)
                    .map_err(|problem| m.error("OSError", problem.message()))?;
            }
            _ => return Err(closed(m)),
        }
        Ok(Value::None)
    }),
    ("receive", |m, g| {
        let [own, count, timeout] = g.fixed(m, "receive", ["link", "count", "timeout"], 3)?;
        let (own, timeout) = (link(m, &own)?, milliseconds(m, &timeout)?);
        let mut buffer = vec![0; m.index(&count)?.clamp(0, 1 << 20) as usize];
        let count = match &mut *own.borrow_mut() {
            Link::Plain(connection) => match connection.receive(&mut buffer, timeout) {
                Err(uno::Error::Disconnected) => 0,
                result => result.map_err(|error| system_error(m, error, ""))?,
            },
            Link::Secure(connection) => connection
                .receive(&mut buffer, timeout)
                .map_err(|problem| m.error("OSError", problem.message()))?,
            _ => return Err(closed(m)),
        };
        buffer.truncate(count);
        Ok(Value::bytes(buffer))
    }),
    ("close", |m, g| {
        let [own] = g.fixed(m, "close", ["link"], 1)?;
        let own = link(m, &own)?;
        drop(own.replace(Link::Closed));
        Ok(Value::None)
    }),
];
