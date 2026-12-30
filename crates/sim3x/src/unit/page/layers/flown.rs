//! Where the aircraft flew and where it will be, as the crew has its tracks and vector set up.

use sim_glass::{Canvas, MapProjection, Rgba8};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::sensed::GpsFix;
use sim3x_avionics::suite::logs::trail::Trail;
use sim3x_avionics::suite::settings::{TrackColour, TrackVector};
use sim3x_chart::tracks::{self, Ahead, Track};

use super::super::super::View;
use super::super::super::detail::Shows;

fn colour(track: TrackColour) -> Rgba8 {
    let [red, green, blue] = track.rgb();
    Rgba8::rgb(red, green, blue)
}

fn places(trail: &Trail) -> impl Iterator<Item = LatLon> + '_ {
    trail.points().map(|point| point.at)
}

/// The way of a stored flight, with a pin at each end.
pub(crate) fn flight(c: &mut Canvas<'_>, map: &MapProjection, trail: &Trail) {
    tracks::flight(c, map, places(trail));
}

/// The tracks that are set to show: the saved ones beneath the active one.
pub(crate) fn tracks(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    let log = &suite.logs.track;
    let saved = log.saved.iter().filter(|track| track.shown);
    let saved = saved.map(|track| (&track.trail, track.colour));
    let is_active = suite.settings.map.track_log;
    let active = is_active.then_some((&log.active, suite.settings.track.colour));
    let tracks = saved.chain(active).map(|(trail, ink)| Track {
        len: trail.len(),
        places: places(trail),
        ink: colour(ink),
    });
    let last = log.active.points().last().filter(|_| is_active);
    let now = last
        .zip(suite.sensed.gps)
        .map(|(last, fix)| ([last.at, fix.at], colour(suite.settings.track.colour)));
    tracks::tracks(c, map, tracks.collect(), now);
}

/// The line ahead of the aircraft at `fix`, as the crew wants it. While it hardly moves it has
/// none.
pub(super) fn ahead(suite: &Suite, fix: &GpsFix) -> Option<Ahead> {
    if fix.ground_speed_kt <= 30.0 {
        return None;
    }
    let mile_a_minute = fix.ground_speed_kt / 60.0;
    let (long_nm, tick_nm) = match suite.settings.track.vector {
        TrackVector::Off => return None,
        TrackVector::Distance(nm) => (nm, 1.0),
        TrackVector::Time(seconds) => (f64::from(seconds) / 60.0 * mile_a_minute, mile_a_minute),
    };
    Some(Ahead {
        track_deg: fix.track_deg,
        long_nm,
        tick_nm,
    })
}

/// The circles around the proximity waypoints. They show whether or not they alarm.
pub(crate) fn proximity(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection) {
    let shown = Shows::on(view, map).proximity();
    let kept = view.suite.proximity.points.iter().filter(|_| shown);
    tracks::proximity(c, map, kept.map(|kept| (kept.point.at, kept.radius_nm)));
}
