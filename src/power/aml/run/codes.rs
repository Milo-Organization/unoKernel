//! The numbers that stand for the parts of the code.

pub(super) mod code {
    pub const ZERO: u8 = 0x00;
    pub const ONE: u8 = 0x01;
    pub const ALIAS: u8 = 0x06;
    pub const NAME: u8 = 0x08;
    pub const BYTE: u8 = 0x0A;
    pub const WORD: u8 = 0x0B;
    pub const DOUBLE: u8 = 0x0C;
    pub const TEXT: u8 = 0x0D;
    pub const QUAD: u8 = 0x0E;
    pub const SCOPE: u8 = 0x10;
    pub const BUFFER: u8 = 0x11;
    pub const PACKAGE: u8 = 0x12;
    pub const LONG_PACKAGE: u8 = 0x13;
    pub const METHOD: u8 = 0x14;
    pub const EXTERNAL: u8 = 0x15;
    pub const TWO_PARTS: u8 = 0x2E;
    pub const MANY_PARTS: u8 = 0x2F;
    /// The next byte says what this is.
    pub const EXTENDED: u8 = 0x5B;
    pub const VARIABLE: u8 = 0x60;
    pub const ARGUMENT: u8 = 0x68;
    pub const STORE: u8 = 0x70;
    pub const REFERENCE: u8 = 0x71;
    pub const ADD: u8 = 0x72;
    pub const JOIN: u8 = 0x73;
    pub const SUBTRACT: u8 = 0x74;
    pub const INCREMENT: u8 = 0x75;
    pub const DECREMENT: u8 = 0x76;
    pub const MULTIPLY: u8 = 0x77;
    pub const DIVIDE: u8 = 0x78;
    pub const SHIFT_LEFT: u8 = 0x79;
    pub const SHIFT_RIGHT: u8 = 0x7A;
    pub const AND: u8 = 0x7B;
    pub const NOT_AND: u8 = 0x7C;
    pub const OR: u8 = 0x7D;
    pub const NOT_OR: u8 = 0x7E;
    pub const EXCLUSIVE_OR: u8 = 0x7F;
    pub const NOT: u8 = 0x80;
    pub const HIGHEST_BIT: u8 = 0x81;
    pub const LOWEST_BIT: u8 = 0x82;
    pub const FOLLOW: u8 = 0x83;
    pub const JOIN_RESOURCES: u8 = 0x84;
    pub const REMAINDER: u8 = 0x85;
    pub const NOTIFY: u8 = 0x86;
    pub const SIZE: u8 = 0x87;
    pub const INDEX: u8 = 0x88;
    pub const MATCH: u8 = 0x89;
    pub const DOUBLE_FIELD: u8 = 0x8A;
    pub const WORD_FIELD: u8 = 0x8B;
    pub const BYTE_FIELD: u8 = 0x8C;
    pub const BIT_FIELD: u8 = 0x8D;
    pub const TYPE: u8 = 0x8E;
    pub const QUAD_FIELD: u8 = 0x8F;
    pub const BOTH: u8 = 0x90;
    pub const EITHER: u8 = 0x91;
    pub const IS_ZERO: u8 = 0x92;
    pub const EQUAL: u8 = 0x93;
    pub const GREATER: u8 = 0x94;
    pub const LESS: u8 = 0x95;
    pub const TO_BUFFER: u8 = 0x96;
    pub const TO_DECIMAL: u8 = 0x97;
    pub const TO_HEXADECIMAL: u8 = 0x98;
    pub const TO_INTEGER: u8 = 0x99;
    pub const TO_TEXT: u8 = 0x9C;
    pub const COPY: u8 = 0x9D;
    pub const MIDDLE: u8 = 0x9E;
    pub const CONTINUE: u8 = 0x9F;
    pub const IF: u8 = 0xA0;
    pub const ELSE: u8 = 0xA1;
    pub const WHILE: u8 = 0xA2;
    pub const NOTHING: u8 = 0xA3;
    pub const RETURN: u8 = 0xA4;
    pub const BREAK: u8 = 0xA5;
    pub const BREAKPOINT: u8 = 0xCC;
    pub const ONES: u8 = 0xFF;
}

/// The second byte after `EXTENDED`.
pub(super) mod extended {
    pub const MUTEX: u8 = 0x01;
    pub const EVENT: u8 = 0x02;
    pub const REFERENCE_IF: u8 = 0x12;
    pub const FIELD_OF: u8 = 0x13;
    pub const LOAD_TABLE: u8 = 0x1F;
    pub const LOAD: u8 = 0x20;
    pub const STALL: u8 = 0x21;
    pub const SLEEP: u8 = 0x22;
    pub const ACQUIRE: u8 = 0x23;
    pub const SIGNAL: u8 = 0x24;
    pub const WAIT: u8 = 0x25;
    pub const RESET: u8 = 0x26;
    pub const RELEASE: u8 = 0x27;
    pub const FROM_DECIMAL: u8 = 0x28;
    pub const TO_DECIMAL: u8 = 0x29;
    pub const REVISION: u8 = 0x30;
    pub const DEBUG: u8 = 0x31;
    pub const FATAL: u8 = 0x32;
    pub const TIMER: u8 = 0x33;
    pub const REGION: u8 = 0x80;
    pub const FIELD: u8 = 0x81;
    pub const DEVICE: u8 = 0x82;
    pub const PROCESSOR: u8 = 0x83;
    pub const POWER_RESOURCE: u8 = 0x84;
    pub const THERMAL_ZONE: u8 = 0x85;
    pub const INDEX_FIELD: u8 = 0x86;
    pub const BANK_FIELD: u8 = 0x87;
    pub const TABLE_REGION: u8 = 0x88;
}

pub(super) fn starts_name(byte: u8) -> bool {
    matches!(
        byte,
        b'A'..=b'Z' | b'_' | b'\\' | b'^' | code::TWO_PARTS | code::MANY_PARTS
    )
}

/// These add something with a name.
pub(super) fn is_definition(first: u8, second: u8) -> bool {
    match first {
        code::ALIAS | code::NAME | code::SCOPE | code::METHOD | code::EXTERNAL => true,
        code::DOUBLE_FIELD | code::WORD_FIELD | code::BYTE_FIELD => true,
        code::BIT_FIELD | code::QUAD_FIELD => true,
        code::EXTENDED => matches!(
            second,
            extended::MUTEX | extended::EVENT | extended::FIELD_OF | extended::REGION
                ..=extended::TABLE_REGION
        ),
        _ => false,
    }
}
