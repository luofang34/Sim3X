//! The satellites: those of which the receiver tells, and those that there will be.

use avionics_base::readings::{Quantity, Reception as Said, Satellite as Message};
use avionics_base::time::Time;
use avionics_simulate::Sensed;
use sim_geo::{Geodetic, UtcTime};
use sim_gnss::{SatelliteInView, Stage, outlook};
use sim3x_avionics::sensed::{Reception, Satellite};
use sim3x_navigator::SkyAsked;

/// Those over the horizon, in order of their numbers, as the receiver has them. One of which it
/// has said nothing for too long is not among them.
pub(crate) fn told(said: &Sensed, now: Time) -> Vec<Satellite> {
    let messages = said.readings().satellites.iter();
    messages
        .filter_map(|message| satellite(&message.read_at(now)))
        .collect()
}

fn satellite(told: &Message) -> Option<Satellite> {
    Some(Satellite {
        prn: Satellite::shown(told.satellite),
        elevation_deg: told.elevation.valid()?.value() as f32,
        azimuth_deg: told.azimuth.valid()?.value() as f32,
        signal_db_hz: told.signal.valid().map(|signal| signal.value() as f32),
        reception: match told.reception.known()? {
            Said::Sought => Reception::Sought,
            Said::Collecting => Reception::Collecting,
            Said::Ready => Reception::Ready,
            Said::Used => Reception::Used,
            Said::Excluded => Reception::Excluded,
        },
        is_corrected: told.is_corrected.known() == Some(true),
    })
}

/// Those that a receiver will find where and when the navigator asks. The avionics have no
/// question for that, so the receiver's own almanac is asked. Without a prediction there are none,
/// and the unit then says that they do not check each other.
pub(crate) fn predicted(asked: SkyAsked) -> Vec<Satellite> {
    let place = Geodetic::from_degrees(asked.latitude.get(), asked.longitude.get(), 0.0);
    let (in_view, _) = outlook(&place, UtcTime::from_unix_seconds(asked.utc.get()));
    in_view.iter().map(foretold).collect()
}

fn foretold(seen: &SatelliteInView) -> Satellite {
    Satellite {
        prn: Satellite::shown(seen.prn),
        elevation_deg: seen.elevation_rad.to_degrees() as f32,
        azimuth_deg: seen.azimuth_rad.to_degrees() as f32,
        signal_db_hz: seen.cn0_db_hz.map(|signal| signal as f32),
        reception: match seen.stage {
            Stage::Sought => Reception::Sought,
            Stage::Collecting => Reception::Collecting,
            Stage::Ready => Reception::Ready,
            Stage::Used => Reception::Used,
            Stage::Excluded => Reception::Excluded,
        },
        is_corrected: seen.corrected,
    }
}
