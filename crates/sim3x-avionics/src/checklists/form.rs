//! What the reader and the writer of the file agree on.

use super::{ChecklistFault, Placing, Tone};

/// What the file begins with: the sign of the form and its edition.
pub(super) const BEGIN: [u8; 6] = [0xf0, 0xf0, 0xf0, 0xf0, 0x00, 0x01];
/// What ends a line.
pub(super) const LINE_END: [u8; 2] = *b"\r\n";
pub(super) const GROUP: u8 = b'<';
pub(super) const GROUP_END: &[u8] = b">";
pub(super) const LIST: u8 = b'(';
pub(super) const LIST_END: &[u8] = b")";
/// The last line.
pub(super) const END: &[u8] = b"END";
/// An item without a response, and one with.
pub(super) const CHECK: u8 = b'c';
pub(super) const ANSWERED: u8 = b'r';
/// What stands between an item and its response.
pub(super) const BETWEEN: &str = "~";
/// The letters of the other lines.
pub(super) const TONES: [(u8, Tone); 5] = [
    (b't', Tone::Heading),
    (b'w', Tone::Warning),
    (b'a', Tone::Caution),
    (b'n', Tone::Note),
    (b'p', Tone::Plain),
];
const CENTRED: u8 = b'c';
/// The most steps in.
const DEEPEST: u8 = 4;

/// Whether there are no more than `most`.
pub(super) const fn within(count: usize, most: usize) -> Result<(), ChecklistFault> {
    if count <= most {
        Ok(())
    } else {
        Err(ChecklistFault::TooLarge)
    }
}

/// The place that `sign` stands for.
pub(super) const fn placing(sign: u8) -> Option<Placing> {
    match sign {
        CENTRED => Some(Placing::Centred),
        b'0'..=b'4' => Some(Placing::In(sign.wrapping_sub(b'0'))),
        _ => None,
    }
}

/// The sign of a place.
pub(super) const fn sign(placing: Placing) -> Option<u8> {
    match placing {
        Placing::Centred => Some(CENTRED),
        Placing::In(steps) if steps <= DEEPEST => Some(b'0'.wrapping_add(steps)),
        Placing::In(_) => None,
    }
}

/// The bytes from 0x80 to 0x9f in the character set of the file, Windows-1252. Five of them
/// are no letters. All others are the letters of the same number.
const HIGH: [Option<char>; 32] = [
    Some('€'),
    None,
    Some('‚'),
    Some('ƒ'),
    Some('„'),
    Some('…'),
    Some('†'),
    Some('‡'),
    Some('ˆ'),
    Some('‰'),
    Some('Š'),
    Some('‹'),
    Some('Œ'),
    None,
    Some('Ž'),
    None,
    None,
    Some('‘'),
    Some('’'),
    Some('“'),
    Some('”'),
    Some('•'),
    Some('–'),
    Some('—'),
    Some('˜'),
    Some('™'),
    Some('š'),
    Some('›'),
    Some('œ'),
    None,
    Some('ž'),
    Some('Ÿ'),
];
const FIRST_HIGH: u8 = 0x80;

/// The letter a byte stands for.
pub(super) fn letter(byte: u8) -> Option<char> {
    match byte {
        b' '..=b'~' | 0xa0..=0xff => Some(char::from(byte)),
        0x80..=0x9f => {
            let place = usize::from(byte.wrapping_sub(FIRST_HIGH));
            HIGH.get(place).copied().flatten()
        }
        _ => None,
    }
}

/// The byte that stands for a letter.
pub(super) fn byte(letter: char) -> Option<u8> {
    match letter {
        ' '..='~' | '\u{a0}'..='\u{ff}' => u8::try_from(letter).ok(),
        _ => {
            let place = HIGH.iter().position(|high| *high == Some(letter))?;
            u8::try_from(place).ok()?.checked_add(FIRST_HIGH)
        }
    }
}

/// CRC-32 as Ethernet has it.
pub(super) fn checksum(bytes: &[u8]) -> u32 {
    let sum = bytes.iter().fold(u32::MAX, |sum, byte| {
        (0..8).fold(sum ^ u32::from(*byte), |sum, _| {
            let shifted = sum >> 1;
            if sum & 1 == 1 {
                shifted ^ 0xedb8_8320
            } else {
                shifted
            }
        })
    });
    !sum
}

/// The last bytes of a file whose others are `bytes`.
pub(super) fn seal(bytes: &[u8]) -> [u8; 4] {
    (!checksum(bytes)).to_le_bytes()
}
