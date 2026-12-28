//! What the simulator's sensors give, with what else there is for the units of the deck.

use avionics_simulate::Electrics;
use sim_avionics_bay::HeardTraffic;
use sim3x_aircraft::{Cockpit, Readings, servos_told};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::sensed::{Traffic, Yoke};

/// `given` with every unit at work on these `electrics` and the aircraft in `traffic` heard,
/// while the `yoke`'s buttons are held so, and the pilot holds the key to talk with if it
/// `talks`.
pub(super) fn of_the_simulator<'a>(
    given: &sim_avionics_bay::Readings<'a>,
    traffic: Vec<Traffic>,
    electrics: Electrics,
    (yoke, talks): (Yoke, bool),
) -> Readings<'a> {
    Readings {
        sensors: *given,
        traffic: Some(traffic),
        ground_weather: Some(given.weather),
        servos: servos_told(given.servos, yoke),
        // The simulator has a key for the pilot alone, nobody else on the air, and no dimmer.
        cockpit: Cockpit {
            push_to_talk: [talks, false],
            ..Cockpit::default()
        },
        electrics,
    }
}

/// The aircraft the receiver hears. One that sends no speed is taken to have none, as the
/// displays have no sign for an unknown one.
pub(super) fn heard(traffic: &[HeardTraffic]) -> Vec<Traffic> {
    let aircraft = |other: &HeardTraffic| Traffic {
        ident: other.ident.clone(),
        at: LatLon::new(other.latitude_deg, other.longitude_deg),
        altitude_ft: other.pressure_altitude_ft,
        geometric_ft: other.geometric_altitude_ft,
        vs_fpm: other.vertical_speed_fpm.unwrap_or(0.0),
        track_deg: other.track_deg,
        ground_speed_kt: other.ground_speed_kt.unwrap_or(0.0),
        on_ground: other.on_ground,
        vehicle: false,
        age_s: other.age_s,
    };
    traffic.iter().map(aircraft).collect()
}
