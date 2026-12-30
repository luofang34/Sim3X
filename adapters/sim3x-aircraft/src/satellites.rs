//! The satellites: those of which the receiver tells, and those that there will be.

use avionics_base::earth::LatLon;
use avionics_base::outlook::Asked;
use avionics_base::readings::{Quantity, Reception as Said, Satellite as Message};
use avionics_base::time::Time;
use avionics_simulate::{Sensed, outlook};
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

/// Those that a receiver will find where and when the navigator asks, from the simulator's
/// almanac. Without a prediction there are none, and the unit then says that they do not check
/// each other.
pub(crate) fn predicted(asked: SkyAsked) -> Vec<Satellite> {
    let asked = Asked {
        at: LatLon {
            lat_deg: asked.latitude.get(),
            lon_deg: asked.longitude.get(),
        },
        unix_s: asked.utc.get(),
    };
    match outlook(asked) {
        Ok(outlook) => outlook
            .satellites
            .items()
            .iter()
            .filter_map(satellite)
            .collect(),
        Err(error) => {
            tracing::warn!("no satellite outlook: {error}");
            Vec::new()
        }
    }
}
