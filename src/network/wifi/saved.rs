//! The networks to join without asking, in a file on the unoKernel partition.
//! Every line has what the password got turned into, or a `-` if there is none,
//! and then the name. The one that was used last comes first.

use super::{MAX_WANTED, Name, Wanted};
use crate::abi::Error;
use crate::storage::unofs::{self, Path};

const FILE: &str = "/wifi.txt";
const KEY_LENGTH: usize = 64;
/// The key, a space, the longest name, and the end of the line.
const CAPACITY: usize = MAX_WANTED * (KEY_LENGTH + 1 + 32 + 1);

type Networks = [Option<Wanted>; MAX_WANTED];

/// Skips lines that make no sense, because someone can change the file.
fn parse(data: &[u8]) -> Networks {
    let parse_line = |line: &[u8]| {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let space = line.iter().position(|&byte| byte == b' ')?;
        let (key, name) = (&line[..space], &line[space + 1..]);
        let key = match key {
            b"-" => None,
            _ => Some(parse_key(key)?),
        };
        let name = Name::new(name).filter(|name| !name.as_slice().is_empty())?;
        Some(Wanted { name, key })
    };
    let mut networks = [None; MAX_WANTED];
    let lines = data.split(|&byte| byte == b'\n').filter_map(parse_line);
    for (place, network) in networks.iter_mut().zip(lines) {
        *place = Some(network);
    }
    networks
}

fn parse_key(text: &[u8]) -> Option<[u8; 32]> {
    let digit = |byte: u8| char::from(byte).to_digit(16).map(|digit| digit as u8);
    let mut key = [0; 32];
    if text.len() != KEY_LENGTH {
        return None;
    }
    for (byte, [high, low]) in key.iter_mut().zip(text.as_chunks().0) {
        *byte = digit(*high)? << 4 | digit(*low)?;
    }
    Some(key)
}

/// Turns them into what is in the file, and returns how long that is.
fn format(networks: &Networks, buffer: &mut [u8; CAPACITY]) -> usize {
    const DIGITS: [u8; 16] = *b"0123456789abcdef";
    let mut length = 0;
    let mut add = |data: &[u8]| {
        buffer[length..][..data.len()].copy_from_slice(data);
        length += data.len();
    };
    for network in networks.iter().flatten() {
        match network.key {
            Some(key) => key.iter().for_each(|&byte| {
                add(&[byte >> 4, byte & 0xF].map(|digit| DIGITS[usize::from(digit)]));
            }),
            None => add(b"-"),
        }
        add(b" ");
        add(network.name.as_slice());
        add(b"\n");
    }
    length
}

/// There are none if the file does not exist, or cannot be read.
pub fn load() -> Networks {
    let mut buffer = [0; CAPACITY];
    let count = Path::TOP
        .join(FILE)
        .and_then(|path| unofs::read(&path, 0, &mut buffer));
    parse(&buffer[..count.unwrap_or(0)])
}

fn store(networks: &Networks) -> Result<(), Error> {
    let mut buffer = [0; CAPACITY];
    let length = format(networks, &mut buffer);
    let path = Path::TOP.join(FILE)?;
    unofs::replace_secret(&path, &buffer[..length])
}

pub fn find(name: &Name) -> Option<Wanted> {
    load().into_iter().flatten().find(|n| n.name == *name)
}

/// Puts a network first. The last one has to go if there are too many.
fn put_first(networks: Networks, network: Wanted) -> Networks {
    let others = networks.into_iter().flatten();
    let mut others = others.filter(|other| other.name != network.name);
    let mut first = Some(network);
    core::array::from_fn(|_| first.take().or_else(|| others.next()))
}

pub fn add(network: Wanted) -> Result<(), Error> {
    if network.name.as_slice().contains(&b'\n') {
        return Err(Error::BadName);
    }
    let networks = load();
    if networks[0] == Some(network) {
        return Ok(());
    }
    store(&put_first(networks, network))
}

/// Returns false if it was not there.
pub fn forget(name: &Name) -> Result<bool, Error> {
    let mut networks = load();
    let is_known = networks.iter().flatten().any(|n| n.name == *name);
    if is_known {
        for place in &mut networks {
            place.take_if(|network| network.name == *name);
        }
        store(&networks)?;
    }
    Ok(is_known)
}

pub fn self_test() {
    let network = |name: &[u8], password| Wanted::new(name, password).expect("it is fine");
    let home = network(b"my home", "correct horse");
    let open = network(b"cafe", "");
    let mut networks = put_first([None; MAX_WANTED], open);
    networks = put_first(networks, home);
    assert_eq!(networks[..3], [Some(home), Some(open), None]);
    let mut buffer = [0; CAPACITY];
    let length = format(&networks, &mut buffer);
    assert!(buffer[..length].ends_with(b" my home\n- cafe\n"));
    assert_eq!(parse(&buffer[..length]), networks);
    assert_eq!(parse(b"nonsense\n\n00 short\n- \n- a\r\n")[0], {
        Some(network(b"a", ""))
    });

    // The longest ones still fit, and there are never too many.
    for number in 0..=MAX_WANTED as u8 {
        networks = put_first(networks, network(&[b'a' + number; 32], "correct horse"));
    }
    let length = format(&networks, &mut buffer);
    assert_eq!(length, CAPACITY);
    assert_eq!(parse(&buffer), networks);
    networks = put_first(networks, networks[3].expect("all of them are there"));
    assert!(networks.iter().flatten().count() == MAX_WANTED);

    // The virtual machine may have no partition for this.
    if add(open).is_ok() {
        assert_eq!(add(home), Ok(()));
        assert_eq!(load()[..3], [Some(home), Some(open), None]);
        assert_eq!(find(&open.name), Some(open));
        assert_eq!(forget(&open.name), Ok(true));
        assert_eq!(forget(&open.name), Ok(false));
        assert_eq!(forget(&home.name), Ok(true));
        assert_eq!(load(), [None; MAX_WANTED]);
        let path = Path::TOP.join(FILE).expect("it is fine");
        assert_eq!(unofs::remove(&path), Ok(()));
    }
}
