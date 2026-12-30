//! What the databases tell the navigator of the airspaces around it and in its way
//! (190-01004-03 Rev. P, sec. 12.8). How one stands to the aircraft the suite finds, as it does
//! for the display.

use alloc::vec::Vec;

use sim3x_avionics::earth::{LatLon, wrap_180};
use sim3x_avionics::navdata::{Airspace, AirspaceClass, NavDb};
use sim3x_avionics::sensed::GpsFix;
use sim3x_avionics::suite::hazards::{Nearness, Standing, reach_nm, standing};
use sim3x_lines::Height;
use sim3x_navigator::{
    AIRSPACES, Airspace as Switch, AirspaceFacts, AirspaceSector, AirspaceStatus, Airspaces,
    Alerts, Navigator, NearAirspace,
};

use super::facts::service;
use super::{Stations, cut};

/// The farthest that they are listed, nautical miles.
const FARTHEST_NM: f64 = 200.0;
/// How much farther than needed they are asked for, so that they serve for a while.
const SPARE_NM: f64 = 2.0;
/// What the aircraft does before they are looked at again: how far it goes, nautical miles, how
/// it turns, degrees, climbs, feet, and changes its speed, knots. The seconds to the entry change
/// about as often then as they are written.
const LOOK_NM: f64 = 0.02;
const LOOK_DEG: f64 = 1.0;
const LOOK_FT: f64 = 10.0;
const LOOK_KT: f64 = 2.0;

/// The airspaces that were asked for last.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Around {
    at: LatLon,
    reach_nm: f64,
    has_database: bool,
    spaces: Vec<(AirspaceSector, Airspace)>,
}

/// Those of which the crew had to know at the last look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Look {
    fix: GpsFix,
    alerts: Alerts,
    near: [Option<NearAirspace>; AIRSPACES],
}

/// The one that the unit asked about last.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Asked {
    facts: AirspaceFacts,
    space: Airspace,
}

impl Stations {
    /// The airspaces that `unit` [watches](Navigator::watches_airspaces), and what is known of the
    /// one that it [asks about](Navigator::asks_airspace). None without a position and a height.
    pub fn airspaces(&mut self, unit: &Navigator, db: &dyn NavDb) -> Option<Airspaces> {
        let watched = unit.watches_airspaces().zip(fix(unit));
        let Some((alerts, (fix, altitude_ft))) = watched else {
            (self.around, self.look, self.airspace) = (None, None, None);
            return None;
        };
        let reach_nm = reach_nm(fix.ground_speed_kt).min(FARTHEST_NM);
        let serves = |around: &Around| around.at.distance_nm(fix.at) + reach_nm <= around.reach_nm;
        if !self.around.as_ref().is_some_and(serves) {
            self.around = Some(Around::ask(fix.at, reach_nm + SPARE_NM, db));
            self.look = None;
        }
        let around = self.around.as_ref()?;
        let still_holds = |look: &Look| look.alerts == alerts && is_there_still(&look.fix, &fix);
        let look = self.look.filter(still_holds).unwrap_or_else(|| Look {
            fix,
            alerts,
            near: near(&around.spaces, &fix, altitude_ft, alerts),
        });
        self.look = Some(look);
        let asked = unit.asks_airspace();
        if self.airspace.as_ref().map(|known| known.facts.sector) != asked {
            let is_it = |known: &&(AirspaceSector, Airspace)| Some(known.0) == asked;
            let known = around.spaces.iter().find(is_it).map(|(_, space)| space);
            let known = known.or_else(|| self.airspace_on_map(asked?));
            self.airspace = asked.zip(known).map(|(sector, space)| Asked {
                facts: facts(sector, space, db),
                space: space.clone(),
            });
        }
        let asked = self.airspace.as_ref().map(|known| AirspaceFacts {
            standing: stands(&known.space, &fix, altitude_ft, alerts).map(told),
            ..known.facts
        });
        Some(Airspaces {
            has_database: around.has_database,
            near: look.near,
            asked,
        })
    }
}

impl Around {
    fn ask(at: LatLon, reach_nm: f64, db: &dyn NavDb) -> Self {
        let spaces = db.airspaces(at, reach_nm).into_iter();
        Self {
            at,
            reach_nm,
            has_database: db.has_airspaces(),
            spaces: spaces
                .filter_map(|space| Some((sector(&space)?, space)))
                .collect(),
        }
    }
}

/// Where `unit` is and how it moves, and how high it is. Nobody knows what lies ahead of an
/// aircraft without a track or a speed, so it is one that stands still.
fn fix(unit: &Navigator) -> Option<(GpsFix, f64)> {
    let report = unit.position()?;
    let altitude_ft = report.height.map(Height::get)?;
    let way = report.track.zip(report.ground_speed);
    let (track_deg, ground_speed_kt) =
        way.map_or((0.0, 0.0), |(track, speed)| (track.get(), speed.get()));
    let fix = GpsFix {
        at: LatLon::new(report.latitude.get(), report.longitude.get()),
        altitude_ft: Some(altitude_ft),
        ground_speed_kt,
        track_deg,
        vertical_fpm: None,
        accuracy_ft: 0.0,
        height_accuracy_ft: None,
        augmented: false,
        integrity_lost: false,
    };
    Some((fix, altitude_ft))
}

fn is_there_still(before: &GpsFix, now: &GpsFix) -> bool {
    let climbed_ft = before.altitude_ft.zip(now.altitude_ft);
    before.at.distance_nm(now.at) < LOOK_NM
        && wrap_180(before.track_deg - now.track_deg).abs() < LOOK_DEG
        && climbed_ft.is_some_and(|(before, now)| (before - now).abs() < LOOK_FT)
        && (before.ground_speed_kt - now.ground_speed_kt).abs() < LOOK_KT
}

/// Those of `spaces` of which the crew has to know by its `alerts`, in the order in which they
/// matter.
fn near(
    spaces: &[(AirspaceSector, Airspace)],
    fix: &GpsFix,
    altitude_ft: f64,
    alerts: Alerts,
) -> [Option<NearAirspace>; AIRSPACES] {
    let wanted = |sector: &AirspaceSector| match sector.switch {
        Some(switch) => alerts.has_airspace(switch),
        None => true,
    };
    let wanted = spaces.iter().filter(|(sector, _)| wanted(sector));
    let mut near: Vec<(AirspaceSector, Standing)> = wanted
        .filter_map(|(sector, space)| Some((*sector, stands(space, fix, altitude_ft, alerts)?)))
        .collect();
    near.sort_by(|(_, one), (_, other)| one.sooner(other));
    let mut near = near.into_iter().map(|(sector, standing)| {
        let (status, entry_s) = told(standing);
        NearAirspace {
            sector,
            status,
            entry_s,
        }
    });
    core::array::from_fn(|_| near.next())
}

/// How `space` stands to the aircraft, with the buffer above and below it that the crew has
/// chosen.
fn stands(space: &Airspace, fix: &GpsFix, altitude_ft: f64, alerts: Alerts) -> Option<Standing> {
    standing(space, fix, altitude_ft, f64::from(alerts.buffer_ft))
}

const fn told(standing: Standing) -> (AirspaceStatus, Option<f64>) {
    let status = match standing.nearness {
        Nearness::Inside => AirspaceStatus::Inside,
        Nearness::Ahead => AirspaceStatus::Ahead,
        Nearness::NearAndAhead => AirspaceStatus::AheadAndNear,
        Nearness::Near => AirspaceStatus::Near,
    };
    (status, standing.entry_s)
}

pub(super) fn sector(space: &Airspace) -> Option<AirspaceSector> {
    let (sign, switch) = sign(space.class)?;
    Some(AirspaceSector {
        name: cut(&space.name),
        sign: cut(sign),
        switch,
        limits_ft: [space.floor_ft, space.ceiling_ft],
    })
}

/// What stands in the sign of an airspace, and the switch for its alerts, if there is one. The
/// signs of B and D are those of fig. 12-18, the others are assumed. None for the two that nearly
/// every flight passes through: the display does not tell of them either.
const fn sign(class: AirspaceClass) -> Option<(&'static str, Option<Switch>)> {
    Some(match class {
        AirspaceClass::A | AirspaceClass::E => return None,
        AirspaceClass::B => ("CL B", Some(Switch::ClassB)),
        AirspaceClass::C => ("CL C", Some(Switch::ClassC)),
        AirspaceClass::D => ("CL D", Some(Switch::ClassD)),
        AirspaceClass::Prohibited => ("PROH", None),
        AirspaceClass::Restricted => ("RSTR", Some(Switch::Restricted)),
        AirspaceClass::Military => ("MOA", Some(Switch::Military)),
        AirspaceClass::Warning => ("WARN", Some(Switch::Other)),
        AirspaceClass::Alert => ("ALERT", Some(Switch::Other)),
        AirspaceClass::RadarService => ("TRSA", Some(Switch::Other)),
        AirspaceClass::ModeCVeil => ("MODE C", Some(Switch::Other)),
        AirspaceClass::Identification => ("ADIZ", Some(Switch::Other)),
        AirspaceClass::Radar
        | AirspaceClass::TrafficZone
        | AirspaceClass::MilitaryZone
        | AirspaceClass::EuroAirway
        | AirspaceClass::Other => ("OTHER", Some(Switch::Other)),
    })
}

fn facts(sector: AirspaceSector, space: &Airspace, db: &dyn NavDb) -> AirspaceFacts {
    let tuned = db.airspace_frequencies(space);
    let mut services = tuned.iter().filter_map(service);
    AirspaceFacts {
        sector,
        contact: cut(space.agency.as_deref().unwrap_or_default()),
        standing: None,
        services: core::array::from_fn(|_| services.next()),
    }
}
