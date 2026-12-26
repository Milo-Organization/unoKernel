//! Wi-Fi, messages and tunnels.

/// The most that fits into a message.
pub const MAX_MESSAGE: usize = 1472;

/// What a tunnel is like. Addresses are numbers with the first byte highest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
#[allow(dead_code, reason = "only programs make these")]
pub struct TunnelInfo {
    /// The address of this device in there.
    pub address: u32,
    /// How many of the first bits all addresses in there have in common.
    pub length: u32,
    /// Who knows the addresses of names in there.
    pub name_server: u32,
    pub names_length: u32,
    /// How these names end, after a dot. Those without a dot belong there as well.
    pub names: [u8; 64],
}

/// The biggest packet that fits through a tunnel.
pub const TUNNEL_PACKET: usize = 1280;

/// A Wi-Fi network.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct WifiInfo {
    /// Only for the one that the device is in: one of the first three numbers.
    pub state: u32,
    /// Why it did not work the last time, or zero.
    pub problem: u32,
    /// One of the numbers for that.
    pub security: u32,
    pub channel: u32,
    /// In dBm, so less than zero, and more is better.
    pub signal: i32,
    pub name_length: u32,
    pub name: [u8; 32],
}

impl WifiInfo {
    pub const NOT_CONNECTED: u32 = 0;

    pub const JOINING: u32 = 1;

    pub const CONNECTED: u32 = 2;

    pub const NOT_FOUND: u32 = 1;

    pub const REFUSED: u32 = 2;

    pub const NO_ANSWER: u32 = 3;

    pub const WRONG_PASSWORD: u32 = 4;

    pub const OTHER_SECURITY: u32 = 5;

    pub const OPEN: u32 = 0;

    pub const PASSWORD: u32 = 1;

    pub const UNSUPPORTED: u32 = 2;

    pub const EMPTY: Self = Self {
        state: 0,
        problem: 0,
        security: 0,
        channel: 0,
        signal: 0,
        name_length: 0,
        name: [0; 32],
    };

    pub fn name_bytes(&self) -> &[u8] {
        self.name.get(..self.name_length as usize).unwrap_or(&[])
    }
}
