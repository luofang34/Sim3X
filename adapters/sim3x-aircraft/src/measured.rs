//! What the primary units measure, in the words of the avionics.
//!
//! The shared core reads the simulator's sensors: it knows the laws of pressures and
//! accelerations, and takes the value away from a unit that fails or has said nothing new for
//! too long. Here its messages become the records of this deck, each with its age.

use avionics_base::readings::{
    Bearing, Degrees, Feet, Gravities, Knots, Message, Quantity, Range, Reading, State,
};
use avionics_base::time::Time;
use avionics_simulate::{Ranges, Sensed as Said, Sensors};
use sim_avionics_bay::Units;
use sim3x_avionics::earth::{LatLon, wrap_360};
use sim3x_avionics::sensed::{AirData, Attitude, GpsFix};

/// What the set is made of.
const UNITS: Units = Units {
    receivers: 1,
    attitudes: 1,
    air: 1,
    standby: 1,
};

/// The primary units of the set; none only if a range below had its ends the wrong way round.
pub(crate) fn units() -> Option<Sensors> {
    // With a fix there is a vertical speed at once, and not only after half a second.
    Some(Sensors::new(UNITS, ranges()?).beginning_by_satellites())
}

/// What the units can measure. It is as wide as what the avionics believe, or a little less.
fn ranges() -> Option<Ranges> {
    let g = Range::new(-20.0, 20.0)?;
    Some(Ranges {
        side_force: g,
        load_factor: g,
        turn: Range::new(-400.0, 400.0)?,
        airspeed: Range::new(0.0, 600.0)?,
        mach: Range::new(0.0, 1.0)?,
        pressure_altitude: Range::new(-2_000.0, 60_000.0)?,
        vertical_speed: Range::new(-30_000.0, 30_000.0)?,
        outside_temperature: Range::new(-100.0, 100.0)?,
        height_above_sea: Range::new(-2_000.0, 200_000.0)?,
        ground_speed: Range::new(0.0, 2_000.0)?,
    })
}

/// How long before `now` the first unit of `messages` measured what it says, seconds; nothing
/// where there is none.
pub(crate) fn age_s<T>(messages: &[Message<T>], now: Time) -> f64 {
    messages.first().map_or(0.0, |said| since_s(said.at(), now))
}

/// The seconds from `at` to `now`.
pub(crate) fn since_s(at: Time, now: Time) -> f64 {
    now.since(at).map_or(0.0, |passed| passed.as_secs_f64())
}

/// The attitude that the reference measures. Without a magnetic heading it has none.
pub(crate) fn attitude(said: &Said, now: Time) -> Option<Attitude> {
    let readings = said.readings();
    let lie = readings.attitude.first()?.read_at(now);
    let (Degrees(pitch_deg), Degrees(roll_deg)) = (lie.pitch.valid()?, lie.bank.valid()?);
    Some(Attitude {
        pitch_deg,
        roll_deg,
        heading_deg: heading_deg(said, now),
        heading_doubtful: false,
        // Near the vertical there is no rate of turn, and it is shown as none.
        turn_rate_dps: or_without(lie.turn, 0.0)?,
        // Without accelerometers the aircraft is taken to fly level.
        lateral_g: or_without(lie.side_force, 0.0)?,
        normal_g: or_without(lie.load_factor, 1.0)?,
    })
}

/// What `reading` measures, `without` where its unit works and has no value to give, and none
/// where it has failed.
fn or_without<Q: Quantity>(reading: Reading<Q>, without: f64) -> Option<f64> {
    match reading.state() {
        State::NoData => Some(without),
        _ => reading.valid().map(Quantity::value),
    }
}

/// The magnetic heading, degrees.
fn heading_deg(said: &Said, now: Time) -> Option<f64> {
    let heading = said.readings().heading.first()?.read_at(now);
    heading.magnetic.valid().map(|Bearing(degrees)| degrees)
}

/// Whether the air data and attitude unit gives anything at all. A unit that lacks a sensor or a
/// pressure still does.
pub(crate) fn speaks(said: &Said, now: Time) -> bool {
    let readings = said.readings();
    let turns = readings.attitude.first().is_some_and(|message| {
        let lie = message.read_at(now);
        lie.pitch.valid().is_some()
    });
    let feels = readings.air.first().is_some_and(|message| {
        let air = message.read_at(now);
        air.airspeed.valid().is_some()
            || air.pressure_altitude.valid().is_some()
            || air.outside_temperature.valid().is_some()
    });
    turns || heading_deg(said, now).is_some() || feels
}

/// The load factor that the wing feels.
fn load_factor(said: &Said, now: Time) -> Option<f64> {
    let lie = said.readings().attitude.first()?.read_at(now);
    lie.load_factor.valid().map(|Gravities(factor)| factor)
}

/// What the air data computer gives, for a wing that stalls at `stall_kt`. An airspeed, an
/// altitude and a vertical speed go together: without one of them there is no air data.
pub(crate) fn air(said: &Said, now: Time, stall_kt: f64) -> Option<AirData> {
    let air = said.readings().air.first()?.read_at(now);
    let (Knots(ias_kt), Feet(pressure_alt_ft)) =
        (air.airspeed.valid()?, air.pressure_altitude.valid()?);
    // Without a fix it takes half a second to know a climb.
    let vs_fpm = or_without(air.vertical_speed, 0.0)?;
    Some(AirData {
        ias_kt,
        pressure_alt_ft,
        vs_fpm,
        oat_c: air.outside_temperature.valid().map(Quantity::value),
        aoa: load_factor(said, now).map(|normal_g| lift_used(normal_g, ias_kt, stall_kt)),
    })
}

/// How much of the lift the wing can give at `ias_kt` it is giving, one at the stall. Too slow
/// for the probe to feel the air it reads nothing, which is a reading: only a probe that has
/// failed has none.
fn lift_used(normal_g: f64, ias_kt: f64, stall_kt: f64) -> f64 {
    const LEAST_KT: f64 = 25.0;
    if ias_kt < LEAST_KT {
        return 0.0;
    }
    (normal_g * (stall_kt / ias_kt).powi(2)).clamp(0.0, 1.2)
}

/// The fix of the satellite receiver, where the magnetic variation is what `variation_deg`
/// says of a place. An aircraft that stands has no track, and is shown to go where it points.
pub(crate) fn fix(
    said: &Said,
    now: Time,
    variation_deg: impl FnOnce(LatLon) -> f64,
) -> Option<GpsFix> {
    let readings = said.readings();
    let position = readings.position.first()?.read_at(now);
    let track = readings.track.first()?.read_at(now);
    let at = position.place()?;
    let track_deg = track.true_track.valid().map(Quantity::value);
    let points = || heading_deg(said, now).map(|heading| wrap_360(heading + variation_deg(at)));
    Some(GpsFix {
        at,
        altitude_ft: position.height_above_sea.valid().map(Quantity::value),
        ground_speed_kt: track.ground_speed.valid()?.value(),
        track_deg: track_deg.or_else(points).unwrap_or(0.0),
        vertical_fpm: position.vertical_speed.valid().map(Quantity::value),
        accuracy_ft: position.accuracy.valid()?.value(),
        height_accuracy_ft: position.height_accuracy.valid().map(Quantity::value),
        augmented: position.is_corrected.known() == Some(true),
        integrity_lost: position.is_vouched_for.known() != Some(true),
    })
}

/// Coordinated universal time at `now`, seconds since 1970, as the satellite receiver has it:
/// what it gave with its last fix and the time since.
pub(crate) fn utc_s(said: &Said, now: Time) -> Option<f64> {
    let message = said.readings().utc.first()?;
    Some(message.read_at(now).unix_s()? + since_s(message.at(), now))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_units_can_measure_is_told() {
        assert!(units().is_some());
    }
}
