//! Reads DER, the way in which certificates write everything down: a byte for the
//! kind, the length, and then the content, which can have more of these in it.

pub const NUMBER: u8 = 0x02;
pub const BITS: u8 = 0x03;
pub const BYTES: u8 = 0x04;
pub const NAME: u8 = 0x06;
pub const LIST: u8 = 0x30;

#[derive(Clone, Copy)]
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    /// The next kind and its content.
    pub fn next(&mut self) -> Option<(u8, &'a [u8])> {
        let (&[kind, first], rest) = self.0.split_first_chunk()?;
        let (length, rest) = match first {
            0..=0x7F => (first.into(), rest),
            // There has to be only one way to write each length.
            0x81 => {
                let (&length, rest) = rest.split_first()?;
                (
                    usize::from(length),
                    if length < 0x80 { return None } else { rest },
                )
            }
            0x82 => {
                let (&length, rest) = rest.split_first_chunk()?;
                let length = u16::from_be_bytes(length);
                (
                    length.into(),
                    if length < 0x100 { return None } else { rest },
                )
            }
            _ => return None,
        };
        let (content, rest) = rest.split_at_checked(length)?;
        self.0 = rest;
        Some((kind, content))
    }

    /// Only goes on if the next one is of this kind.
    pub fn take(&mut self, kind: u8) -> Option<&'a [u8]> {
        let mut after = *self;
        let (found, content) = after.next()?;
        (found == kind).then(|| {
            *self = after;
            content
        })
    }

    pub fn list(&mut self) -> Option<Self> {
        self.take(LIST).map(Self)
    }

    /// The next one with its kind and length.
    pub fn whole(&mut self) -> Option<&'a [u8]> {
        let before = self.0;
        self.next()?;
        Some(&before[..before.len() - self.0.len()])
    }

    /// The content of bits, which have to be whole bytes.
    pub fn bits(&mut self) -> Option<&'a [u8]> {
        self.take(BITS)?.strip_prefix(&[0])
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A list of two numbers and nothing else. Neither of them is negative.
pub fn two_numbers(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut outer = Reader(data);
    let mut list = outer.list()?;
    let numbers = (list.take(NUMBER)?, list.take(NUMBER)?);
    let is_fine = |number: &[u8]| number.first().is_some_and(|&first| first < 0x80);
    let is_all = outer.is_empty() && list.is_empty();
    (is_all && is_fine(numbers.0) && is_fine(numbers.1)).then_some(numbers)
}
