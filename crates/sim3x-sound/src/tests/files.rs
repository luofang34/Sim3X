//! Every sound as a file, to look at and to have a machine listen to.

use std::format;
use std::path::PathBuf;
use std::vec::Vec;

use sim3x_avionics::suite::alerts::{Away, Sound, WhereTo};

use crate::bank::{ALL, render};

const RATE_HZ: u32 = 48_000;

/// A file with one channel of sixteen-bit samples, and a quarter of a second of silence
/// before and after them.
fn wave(sound: &[f32], rate_hz: u32) -> Vec<u8> {
    let silence = std::vec![0.0; rate_hz as usize / 4];
    let samples = [&silence, sound, &silence].concat();
    let data = samples.len() as u32 * 2;
    let mut file = Vec::new();
    file.extend(b"RIFF");
    file.extend((36 + data).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend([1, 0, 1, 0]);
    file.extend(rate_hz.to_le_bytes());
    file.extend((rate_hz * 2).to_le_bytes());
    file.extend([2, 0, 16, 0]);
    file.extend(b"data");
    file.extend(data.to_le_bytes());
    for sample in samples {
        file.extend(((sample * 32_767.0) as i16).to_le_bytes());
    }
    file
}

/// Writes them to the folder `SIM3X_SOUNDS`.
#[test]
#[ignore = "writes files for a person or a machine to judge"]
fn write_sounds() {
    let folder = PathBuf::from(std::env::var_os("SIM3X_SOUNDS").unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    let to = |hour, nm| WhereTo {
        hour,
        away: Away::of(nm),
    };
    let sentences = [
        Sound::AirportAt(to(3, 7.0)),
        Sound::AirportAt(to(11, 24.0)),
        Sound::AirportAt(to(10, 12.5)),
        Sound::AirportAt(to(4, 1.0)),
        Sound::AirportAt(to(9, 44.0)),
        Sound::AirportAt(to(8, 0.6)),
        Sound::Land(to(12, 2.0)),
        Sound::Land(to(6, 1.5)),
    ];
    for sound in ALL.into_iter().chain(sentences) {
        let file = wave(&render(sound, RATE_HZ), RATE_HZ);
        let name = format!("{sound:?}.wav").replace([' ', ':', '{', '}'], "");
        std::fs::write(folder.join(name), file).unwrap();
    }
}
