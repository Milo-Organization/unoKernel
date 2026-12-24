//! Tries the parts with examples from the standards.

use super::certificate::{Certificate, is_trusted, verify};
use super::cipher::Cipher;
use super::exchange::{BASE, exchange};
use super::hash::{Kind, sign};
use super::{Problem, aes};

/// What letsencrypt.org sent in December 2026, each with its length before it. It
/// needs both kinds of signatures.
static CHAIN: &[u8] = include_bytes!("../../assets/test/chain.bin");
/// A time when it was valid.
const THEN: u64 = 1_798_100_000;

/// Only the tests of the kernel use this.
#[doc(hidden)]
pub fn self_test() {
    aes::self_test();
    super::blake::self_test();
    super::boxes::self_test();
    for (kind, start) in [
        (Kind::Sha256, 0xBA78_16BF_8F01_CFEA_u64),
        (Kind::Sha384, 0xCB00_753F_45A3_5E8B),
        (Kind::Sha512, 0xDDAF_35A1_9361_7ABA),
    ] {
        assert_eq!(kind.of(&[b"a", b"bc"])[..8], start.to_be_bytes());
    }
    // RFC 4231, the second example.
    let code = sign(b"Jefe", &[b"what do ya want ", b"for nothing?"]);
    assert_eq!(code[..8], 0x5BDC_C146_BF60_754E_u64.to_be_bytes());

    // RFC 8439 and the description of GCM.
    let number = [7, 0, 0, 0, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47];
    let header = [
        0x50, 0x51, 0x52, 0x53, 0xC0, 0xC1, 0xC2, 0xC3, 0xC4, 0xC5, 0xC6, 0xC7,
    ];
    let text = *b"Ladies and Gentlemen of the class of '99: If I could offer you \
        only one tip for the future, sunscreen would be it.";
    let cha_cha = Cipher::cha_cha(&core::array::from_fn(|i| 0x80 + i as u8));
    let mut data = text;
    let code = cha_cha.seal(&number, &header, &mut data);
    let expected: u128 = 0x1AE1_0B59_4F09_E26A_7E90_2ECB_D060_0691;
    assert_eq!(u128::from_be_bytes(code), expected);
    assert!(!cha_cha.open(&number, &header[1..], &mut data, &code));
    assert!(cha_cha.open(&number, &header, &mut data, &code) && data == text);
    let mut data = [0; 16];
    let code = Cipher::aes(&[0; 16]).seal(&[0; 12], &[], &mut data);
    let expected: u128 = 0xAB6E_47D4_2CEC_13BD_F53A_67B2_1257_BDDF;
    assert_eq!(u128::from_be_bytes(code), expected);

    // Both sides get the same secret.
    let mut secrets = [[0; 32]; 2];
    crate::fill_with_random(secrets.as_flattened_mut());
    let [one, other] = secrets;
    let shared = exchange(&one, &exchange(&other, &BASE));
    assert_eq!(shared, exchange(&other, &exchange(&one, &BASE)));

    let mut chain: [&[u8]; 4] = [&[]; 4];
    let mut rest = CHAIN;
    for certificate in &mut chain {
        let length = usize::from(rest[1]) << 8 | usize::from(rest[2]);
        (*certificate, rest) = rest[3..].split_at(length);
    }
    let check = |chain: &[&[u8]], host, now| verify(chain, host, now).map(|_| ());
    assert_eq!(check(&chain, "letsencrypt.org", THEN), Ok(()));
    let result = check(&chain, "example.com", THEN);
    assert_eq!(result, Err(Problem::OtherName));
    let result = check(&chain, "letsencrypt.org", 4 * THEN);
    assert_eq!(result, Err(Problem::WrongTime));
    let result = check(&chain[..1], "letsencrypt.org", THEN);
    assert_eq!(result, Err(Problem::Untrusted));
    // This one has a root with RSA.
    let last = Certificate::parse(chain[3]).unwrap();
    assert!(is_trusted(&last, &[], THEN, 0, &mut 0));
}
