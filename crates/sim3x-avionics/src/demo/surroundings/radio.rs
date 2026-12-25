//! The broadcasts of the airports around.

use alloc::vec::Vec;

use crate::Suite;
use crate::demo::{VARIATION_DEG, World};
use crate::earth::LatLon;
use crate::navdata::{NavDb, PointKind};
use crate::sensed::{Broadcasts, Bulletin, Sensed, Terminal, Weather, Word};

/// Airports that are heard.
const HEARD: usize = 8;

/// Lets the communication radios of `suite` receive what the airports around read out.
pub(in crate::demo) fn tune(sensed: &mut Sensed, suite: &Suite, weather: &Weather, world: &World) {
    let Some((here, utc_s)) = sensed.gps.map(|fix| fix.at).zip(sensed.utc_s) else {
        return;
    };
    let now = libm::floor(utc_s / 60.0) as i64;
    let fitted = suite.radios.com.iter();
    let fitted = fitted.take(suite.aircraft.com_radios.into());
    let radios = fitted.zip(&mut sensed.broadcasts);
    for ((tuner, broadcasts), receiving) in radios.zip(&mut sensed.com_receiving) {
        let read = |khz| read_out(khz, here, now, weather, world);
        *broadcasts = Broadcasts {
            active: read(tuner.active_khz),
            standby: read(tuner.standby_khz),
        };
        *receiving = !broadcasts.active.is_empty();
    }
}

/// What the airport with a broadcast on `khz` reads out at the minute `now`.
fn read_out(khz: u32, here: LatLon, now: i64, weather: &Weather, world: &World) -> Vec<Word> {
    let around = world.nearest(PointKind::Airport, here, HEARD);
    let airports = around
        .iter()
        .filter_map(|point| world.airport(&point.ident));
    let mut read = airports.filter_map(|airport| {
        let mut frequencies = airport.frequencies.iter();
        let sent = frequencies.find(|sent| sent.khz == khz && sent.is_automatic())?;
        let mut reports = weather.metars.iter();
        let report = reports.find(|report| report.ident == airport.point.ident)?;
        let observed = now - report.age_min as i64;
        let terminal = Terminal::of(&airport, observed, report.wind_deg);
        let bulletin = Bulletin {
            report,
            utc_min: observed.rem_euclid(1_440) as u32,
            variation_deg: VARIATION_DEG,
            tower: sent.is_terminal().then_some(terminal),
        };
        Some(bulletin.words())
    });
    read.next().unwrap_or_default()
}
