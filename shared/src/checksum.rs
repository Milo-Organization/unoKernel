//! The checksum that partition tables and unoFS use, called CRC-32.

const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut byte = 0;
    while byte < 256 {
        let mut value = byte as u32;
        let mut bit = 0;
        while bit < 8 {
            value = value >> 1 ^ if value & 1 != 0 { 0xEDB8_8320 } else { 0 };
            bit += 1;
        }
        table[byte] = value;
        byte += 1;
    }
    table
};

/// Adds up data that comes in parts.
#[derive(Clone, Copy)]
pub struct Checksum(u32);

impl Checksum {
    pub const fn new() -> Self {
        Self(u32::MAX)
    }

    #[expect(
        clippy::should_implement_trait,
        reason = "it takes more bytes, and no sum"
    )]
    pub fn add(self, data: &[u8]) -> Self {
        Self(data.iter().fold(self.0, |sum, &byte| {
            sum >> 8 ^ TABLE[usize::from(sum as u8 ^ byte)]
        }))
    }

    pub fn finish(self) -> u32 {
        !self.0
    }
}

impl Default for Checksum {
    fn default() -> Self {
        Self::new()
    }
}

pub fn checksum(data: &[u8]) -> u32 {
    Checksum::new().add(data).finish()
}

pub fn self_test() {
    assert_eq!(checksum(b"123456789"), 0xCBF4_3926);
    let parts = Checksum::new().add(b"1234").add(b"").add(b"56789");
    assert_eq!(parts.finish(), 0xCBF4_3926);
}
