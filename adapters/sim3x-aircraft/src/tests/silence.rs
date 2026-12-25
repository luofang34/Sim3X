//! What the log tells of radios whose signals cannot be worked out.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use sim3x_avionics::suite::radios::Operation;
use tracing::span::{Attributes, Id, Record};
use tracing::{Event, Level, Metadata, Subscriber};

use super::*;
use crate::radio::Receivers;
use crate::transponder::Answering;

/// Steps in a second.
const RATE_HZ: u64 = 20;
/// A minute in steps: several turns of every radar.
const MINUTE: u64 = 60 * RATE_HZ;
/// The radio range beside the field, kilohertz.
const RANGE_KHZ: u32 = 114_000;
/// A frequency on which nobody sends.
const EMPTY_KHZ: u32 = 0;

/// Level land as high as the sea, or ground that cannot be read.
struct Land {
    readable: bool,
}

impl RadarSurface for Land {
    fn patch(&self, at: &Geodetic) -> Result<Option<SurfacePatch>, SceneryError> {
        if self.readable {
            return LevelLand.patch(at);
        }
        Err(SceneryError::Deferred {
            capability: "this ground",
        })
    }
}

/// Counts the warnings of its thread.
struct Warnings(Arc<AtomicUsize>);

impl Subscriber for Warnings {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        *metadata.level() == Level::WARN
    }

    fn new_span(&self, _: &Attributes<'_>) -> Id {
        Id::from_u64(1)
    }

    fn record(&self, _: &Id, _: &Record<'_>) {}

    fn record_follows_from(&self, _: &Id, _: &Id) {}

    fn event(&self, _: &Event<'_>) {
        self.0.fetch_add(1, Ordering::Relaxed);
    }

    fn enter(&self, _: &Id) {}

    fn exit(&self, _: &Id) {}
}

/// Flies `each` step through a minute for every entry of `readable`, over ground that can be
/// read or not. Gives how many steps heard something, and the warnings told so far.
fn minutes(
    readable: &[bool],
    mut each: impl FnMut(&Listener, RfScene<'_>) -> bool,
) -> Vec<(usize, usize)> {
    let warned = Arc::new(AtomicUsize::new(0));
    let air = GeoidStandardAtmosphere::new();
    let mut step = 0;
    let mut minute = |readable: bool| {
        let heard = (0..MINUTE).filter(|_| {
            step += 1;
            let around = RfScene {
                surface: &Land { readable },
                ..around(&air, START_UNIX_S)
            };
            each(&antenna(step), around)
        });
        (heard.count(), warned.load(Ordering::Relaxed))
    };
    tracing::subscriber::with_default(Warnings(Arc::clone(&warned)), || {
        readable.iter().map(|readable| minute(*readable)).collect()
    })
}

/// An antenna that hangs over the field, at step number `step`.
fn antenna(step: u64) -> Listener {
    let [lat, lon] = [FIELD.lat_deg, FIELD.lon_deg];
    let geoid_m = egm96_undulation_m(lat.to_radians(), lon.to_radians());
    let ticks = step * TICKS_PER_SECOND / RATE_HZ;
    Listener {
        at: SimInstant::START.advanced(TickSpan::from_ticks(ticks)),
        position: Geodetic::from_degrees(lat, lon, 900.0 + geoid_m),
        velocity_ecef_m_s: glam::DVec3::ZERO,
        geoid_m,
        heading_rad: 0.0,
        pitch_rad: 0.0,
        roll_rad: 0.0,
        runway: None,
    }
}

#[test]
fn a_silent_transponder_is_told_once_until_it_has_answered_again() {
    let mut unit = Answering::default();
    let told = minutes(&[false, false, true, false], |antenna, around| {
        unit.begins(Operation::Altitude, antenna, around)
    });
    let [first, second, sound, last] = told[..] else {
        panic!("four minutes")
    };
    assert_eq!([first, second], [(0, 1); 2], "every sweep fails");
    assert!(sound.0 >= 10 && sound.1 == 1, "{sound:?}");
    assert_eq!(last, (0, 2), "silent once more");
}

#[test]
fn a_silent_navigation_receiver_is_told_once_until_it_has_heard_a_station_again() {
    let mut receivers = Receivers::default();
    let mut suite = Suite::new(c172s("N12345"));
    suite.radios.nav[0].active_khz = RANGE_KHZ;
    suite.radios.nav[1].active_khz = EMPTY_KHZ;
    let mut step = 0;
    let told = minutes(&[false, false, true, false], |antenna, around| {
        step += 1;
        // The crew looks for another station now and then, and finds none.
        let away = step <= 2 * MINUTE && step % RATE_HZ == 0;
        suite.radios.nav[0].active_khz = if away { EMPTY_KHZ } else { RANGE_KHZ };
        let [first, second] = receivers.receive(&suite, antenna, around);
        assert!(second.is_none());
        first.is_some()
    });
    let [first, second, sound, last] = told[..] else {
        panic!("four minutes")
    };
    assert_eq!([first, second], [(0, 1); 2], "never heard");
    assert_eq!(sound, (MINUTE as usize, 1));
    // The strength of a signal stands for as long as two seconds once it is known.
    assert!(last.0 < 2 * RATE_HZ as usize, "{last:?}");
    assert_eq!(last.1, 2, "silent once more");
}
