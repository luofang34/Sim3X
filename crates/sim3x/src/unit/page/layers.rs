//! What is drawn over the ground of a map.

mod aloft;
mod cells;
pub(crate) mod flown;
mod marks;
mod pilots;
mod reach;
mod relief;
mod reports;
mod sky;
mod view_ahead;

use sim_glass::{Canvas, MapProjection, PageCaps, Rect, Theme};

use sim3x_avionics::Suite;
use sim3x_avionics::earth::LatLon;
use sim3x_chart::airspace::{self, Airspace, Laid};
use sim3x_chart::airways::{self, Airway};
use sim3x_chart::surface::{self, Part};
use sim3x_chart::{lost, may_show, traced, tracks};
use sim3x_flight_chart::Wanted as _;

use super::super::View;
use super::super::detail::Shows;
use super::super::style::bold;

pub(crate) use aloft::{barb, temperatures, winds};
pub(crate) use cells::Shading;
pub(crate) use marks::{
    diagrams, extensions, name_airports, plan, planned, points, room, room_before_names,
    room_beside,
};
pub(crate) use pilots::{pilot_report, pilot_reports, pilot_sign};
pub(crate) use reach::rings;
pub(crate) use relief::{Bands, relief};
pub(crate) use reports::{
    bolt, conditions, flag, flight_conditions, metars, report_place, strikes,
};
pub(crate) use sim3x_chart::airspace::{
    airspace_altitudes, altitude_places, draw_airspaces, in_scenes,
};
pub(crate) use sim3x_chart::lost::{crossed, map as crossed_map};
#[cfg(test)]
pub(crate) use sim3x_chart::route::{ARROW_PX, FLOWN_GREY, LEG_PX};
pub(crate) use sim3x_chart::{Plates, Room};
pub(crate) use sky::{
    LARGE_DROPS, NOT_COVERED, advisories, advisory_line, chosen_advisory, cloud_colour, ice_colour,
    radar, rain_colour, top_ft, turbulence_colour, weather_cells,
};
#[cfg(test)]
pub(crate) use sky::{UNSEEN, advisory_colour};
pub(crate) use view_ahead::view_ahead;

/// The airspaces round the map as they fall on it, those that concern the aircraft last.
pub(crate) fn airspaces<'a>(view: &View<'a>, map: &MapProjection) -> Vec<Laid<'a>> {
    let suite = view.suite;
    let altitude = suite.flight.altitude_ft;
    let altitude = altitude.or(suite.sensed.gps.and_then(|fix| fix.altitude_ft));
    let altitude = altitude.filter(|_| Shows::on(view, map).sorts_airspace());
    let spaces = view.cache.around.airspaces.iter().map(|space| Airspace {
        class: space.class,
        floor_ft: space.floor_ft,
        ceiling_ft: space.ceiling_ft,
        outline: &space.outline,
    });
    airspace::airspaces(map, spaces, altitude)
}

/// The airways round the map, with their names where there is `room`.
pub(crate) fn airways(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection, room: &mut Room) {
    let shows = Shows::on(view, map);
    let legs = view.cache.around.airways.iter().map(|leg| Airway {
        route: &leg.route,
        level: leg.level,
        ends: leg.ends.each_ref().map(|end| end.at),
    });
    let looks = (shows.airway_names(), shows.ground());
    airways::airways(c, map, legs, looks, room);
}

/// What a chart marks on the ground of the airports near, where the map is close enough to
/// show their taxiways. The host draws the pavement itself beneath the map.
pub(crate) fn surface(c: &mut Canvas<'_>, view: &View<'_>, map: &MapProjection, room: &mut Room) {
    if !Shows::on(view, map).diagrams() {
        return;
    }
    let parts = view.cache.around.surface.iter().map(|part| Part {
        kind: part.kind,
        name: &part.name,
        outlines: &part.outlines,
    });
    let parts: Vec<Part<'_, Vec<LatLon>>> = parts.collect();
    surface::surface(c, map, &parts, room);
}

/// The aircraft and the vector along its track, or a cross where it was last known to be.
pub(crate) fn ownship(c: &mut Canvas<'_>, suite: &Suite, map: &MapProjection) {
    let heading = suite.sensed.attitude.and_then(|a| a.heading_deg);
    let nose = |track_deg: f64| heading.map_or(track_deg, |deg| deg + suite.flight.variation_deg);
    if let Some(fix) = suite.sensed.gps {
        let at = (fix.at, nose(fix.track_deg));
        tracks::aircraft(c, map, at, flown::ahead(suite, &fix));
    } else if let Some(last) = suite.flight.last_fix {
        lost::aircraft(c, map, last.at, nose(last.track_deg));
    }
}

/// The words in place of a map while no position has been received yet.
pub(crate) fn no_position(c: &mut Canvas<'_>, area: Rect) {
    c.fill(area, Theme::BLACK);
    c.text(
        area.centre(),
        bold(PageCaps::TITLE, Theme::YELLOW),
        "NO GPS POSITION",
    );
}
