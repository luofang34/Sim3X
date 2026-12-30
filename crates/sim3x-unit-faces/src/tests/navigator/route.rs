//! The flight plan of the bench, and what its databases know of waypoints.

use sim3x_lines::{ComChannel, Direction, Height, Latitude, Longitude, Miles, NavChannel, Seconds};
use sim3x_navigator::{
    ActiveRow, Apart, Beside, Day, DescentTarget, Destination, FOUND, Frequency, Guidance, Leg,
    LegBegin, LegPoint, Listed, PLAN_ROWS, Place, Places, Plan, PlanPart, PlanPoint, PlanRow,
    RowKind, Search, Sequence, Sought, Stop, Stretch, StretchEnd, StretchFacts, SunTimes, Text,
    ToFrom, Waypoint, WaypointKind, WaypointSource,
};

use super::procedures::procedures;

pub(super) fn text<const N: usize>(words: &str) -> Text<N> {
    Text::new(words).unwrap()
}

pub(super) fn waypoint(ident: &str, kind: WaypointKind) -> Waypoint {
    Waypoint {
        ident: text(ident),
        kind,
        latitude: Latitude::new(45.0).unwrap(),
        longitude: Longitude::new(-122.0).unwrap(),
    }
}

/// A plan with every kind of row but that of an airway, whose leg to the third is flown.
pub(super) fn plan() -> Plan {
    let point = RowKind::Waypoint;
    plan_of(
        &[
            ("KSLE", "Salem", point(WaypointKind::Airport)),
            ("UBG", "Newberg", point(WaypointKind::Vor)),
            ("KTTD", "Portland Troutdale", point(WaypointKind::Airport)),
            ("KTTD", "Holding pattern", RowKind::Hold),
            ("NOONS", "", point(WaypointKind::Intersection)),
            ("LSO", "Kelso", point(WaypointKind::Ndb)),
            ("VPBRG", "Bridge", point(WaypointKind::Visual)),
            ("CAMP", "", point(WaypointKind::User)),
            ("3000FT", "", RowKind::Leg),
            ("KDLS", "Columbia Gorge", point(WaypointKind::Airport)),
        ],
        2,
    )
}

/// A plan with `legs`, each with what it is called and with a name, whose leg to that at `active`
/// is flown.
pub(super) fn plan_of(legs: &[(&str, &str, RowKind)], active: usize) -> Plan {
    let mut rows = [None; PLAN_ROWS];
    for (nth, (row, (ident, name, kind))) in rows.iter_mut().zip(legs).enumerate() {
        let is_ahead = nth >= active;
        let of = |miles: f64| Miles::new(miles).ok().filter(|_| is_ahead);
        *row = Some(PlanRow {
            place: nth,
            ident: text(ident),
            name: text(name),
            kind: *kind,
            fix: None,
            course: None,
            waypoint: match kind {
                RowKind::Waypoint(kind) => Some(waypoint(ident, *kind)),
                _ => None,
            },
            is_under_head: false,
            track: Direction::new(20.0 * nth as f64 + 34.0)
                .ok()
                .filter(|_| is_ahead),
            distance: of(6.5 * nth as f64),
            total: of(20.0 * nth as f64),
            is_beside: false,
        });
    }
    let end = |leg: Option<&(&str, &str, RowKind)>| text(leg.unwrap().0);
    Plan {
        ends: [end(legs.first()), end(legs.last())],
        count: legs.len(),
        lines: legs.len(),
        from: 0,
        rows,
        active: Some(ActiveRow {
            place: active,
            line: active,
            waypoint: rows[active].and_then(|row| row.waypoint),
            is_direct: false,
        }),
        direct: None,
        airport: Some(Apart {
            direction: Direction::new(105.0).unwrap(),
            distance: Miles::new(46.7).unwrap(),
        }),
        beside: Beside::Possible,
        is_hold_expired: false,
        descent: rows[legs.len() - 1]
            .and_then(|row| row.waypoint)
            .map(|waypoint| DescentTarget {
                waypoint,
                elevation: Height::new(247.0).ok(),
                is_last: true,
                ahead_nm: Some(20.0 * (legs.len() - 1) as f64),
                is_final: false,
            }),
        stretch: None,
        procedures: procedures(),
    }
}

/// What the databases and `plan` tell of a stretch, with the sun of the `day` on which a trip
/// begins. Two places are as far from each other as in fig. 14-28, and the legs so far as `plan` has
/// it.
pub(super) fn stretch_of(plan: &Plan, stretch: Stretch, day: Option<Day>) -> StretchFacts {
    let far = Miles::new(443.9).ok();
    let known = StretchFacts {
        stretch,
        part: None,
        names: [Text::EMPTY; 2],
        waypoints: [None; 2],
        distance: far,
        total: far,
        track: Direction::new(148.0).ok(),
        safe: Height::new(14_000.0).ok(),
        sun: day.and_then(sun_of),
        beside: [None; 2],
    };
    let rows: Vec<PlanRow> = plan.rows.iter().flatten().copied().collect();
    let leg = |place: usize| {
        let ident = rows.get(place)?.ident;
        Some(PlanPart::Leg(PlanPoint { place, ident }))
    };
    match stretch {
        Stretch::Between(ends) => {
            let of_leg = [("KBKE", 0), ("KPUC", 1)];
            StretchFacts {
                waypoints: of_leg.map(|(ident, side)| match ends[side] {
                    StretchEnd::Leg => Some(waypoint(ident, WaypointKind::Airport)),
                    StretchEnd::Aircraft => None,
                    StretchEnd::Waypoint(waypoint) => Some(waypoint),
                }),
                ..known
            }
        }
        Stretch::Plan(_, PlanPart::Whole) => StretchFacts {
            part: Some(PlanPart::Whole),
            names: plan.ends,
            track: None,
            beside: [None, leg(1)],
            ..known
        },
        Stretch::Plan(_, PlanPart::Leg(point)) => {
            let place = point.place;
            let before = place - 1;
            StretchFacts {
                part: leg(place),
                names: [rows[before].ident, rows[place].ident],
                distance: rows[place].distance,
                total: rows[place].total,
                beside: [
                    leg(before).filter(|_| before > 0).or(Some(PlanPart::Whole)),
                    leg(place + 1),
                ],
                ..known
            }
        }
    }
}

/// The sun of `day` as in fig. 14-21: it rises at 14:08 and sets after midnight.
fn sun_of(day: Day) -> Option<SunTimes> {
    let begins_s = f64::from(day.since_1970()) * 86_400.0;
    let at = |minutes: f64| Seconds::new(begins_s + minutes * 60.0).ok();
    Some(SunTimes {
        day,
        rises: at(848.0)?,
        sets: at(1_553.0)?,
    })
}

fn to(ident: &str) -> LegPoint {
    LegPoint {
        ident: text(ident),
        fix: None,
        course: None,
    }
}

/// The leg of it that is flown, a little to the right of its line.
pub(super) fn leg() -> Leg {
    let course = |deg: f64| Direction::new(deg).ok();
    let seconds = |seconds: f64| Seconds::new(seconds).ok();
    Leg {
        begin: LegBegin::At(text("KSLE")),
        to: to("KTTD"),
        next: Some(to("NOONS")),
        sequence: Sequence::Runs(Some(Stop::Course)),
        guidance: Some(Guidance {
            phase: text("TERM"),
            track: course(74.0).unwrap(),
            needle: Some(-0.2),
            across_nm: Some(0.2),
            to_from: Some(ToFrom::To),
            bearing: course(76.0),
            distance: Miles::new(6.8).ok(),
            enroute: seconds(242.0),
            destination: Some(Destination {
                distance: Miles::new(187.0).unwrap(),
                enroute: seconds(4_800.0),
            }),
        }),
        hold: None,
    }
}

fn place(waypoint: Waypoint, name: &str, nth: u32) -> Place {
    Place {
        waypoint,
        name: text(name),
        region: text("Oregon"),
        distance: Miles::new(12.5 + 80.0 * f64::from(nth)).ok(),
        bearing: Direction::new(40.0).ok(),
        ahead: Direction::new(310.0).ok(),
        listed: Listed::Nothing,
    }
}

pub(super) fn places(search: Search) -> Places {
    let only = |place| Places {
        search,
        found: std::array::from_fn(|nth| (nth == 0).then_some(place)),
        predicted: None,
    };
    match search {
        Search::Called { ident, kind, .. } => {
            let kind = kind.unwrap_or(WaypointKind::Airport);
            called(search, ident.as_str(), kind)
        }
        Search::Chosen(waypoint) => only(place(waypoint, "Aurora State", 0)),
        Search::NearestAirports(_) | Search::NearestHeliports(_) => {
            nearest(search, WaypointKind::Airport)
        }
        Search::Nearest(kind) => nearest(search, kind),
        Search::NearestWeather => {
            let mut places = nearest(search, WaypointKind::Airport);
            let atis = Frequency::Com(ComChannel::new(125_900).unwrap());
            for place in places.found.iter_mut().flatten() {
                place.listed = Listed::Sends(atis, text("ATIS"));
            }
            places
        }
        Search::Sought(sought) => found_for(search, &sought),
    }
}

/// Four waypoints for every list but that of a city, for which there is none.
fn found_for(search: Search, sought: &Sought) -> Places {
    let known = [
        ("KPDX", "Portland Intl", WaypointKind::Airport),
        ("BTG", "Battle Ground", WaypointKind::Vor),
        ("DOCK", "UBG142 / 23", WaypointKind::User),
        ("NOONS", "Oregon", WaypointKind::Intersection),
    ];
    let is_there = sought.source != WaypointSource::City;
    let mut found = known.iter().enumerate().filter(|_| is_there);
    let mut next = |_| {
        let (nth, (ident, name, kind)) = found.next()?;
        let waypoint = waypoint(ident, sought.kind.unwrap_or(*kind));
        Some(place(waypoint, name, nth as u32))
    };
    Places {
        search,
        found: std::array::from_fn(&mut next),
        predicted: None,
    }
}

fn nearest(search: Search, kind: WaypointKind) -> Places {
    let listed = match kind {
        WaypointKind::Airport => Listed::Landing {
            approach: text("ILS"),
            runway_ft: Some(10_000.0),
        },
        WaypointKind::Vor => {
            let channel = NavChannel::new(117_100).unwrap();
            Listed::Sends(Frequency::Nav(channel), Text::EMPTY)
        }
        WaypointKind::Ndb => Listed::Beacon(344),
        _ => Listed::Nothing,
    };
    let found = |nth: usize| {
        let waypoint = waypoint(&format!("K{nth:02}S"), kind);
        Place {
            listed,
            ..place(waypoint, "Some Field", nth as u32)
        }
    };
    Places {
        search,
        found: std::array::from_fn(|nth| Some(found(nth))),
        predicted: None,
    }
}

/// What is called so: one letter alone stands for two of them, a figure for none.
fn called(search: Search, entered: &str, kind: WaypointKind) -> Places {
    let place = |rest: &str, name: &str, nth: u32| {
        let ident = format!("{entered}{rest}");
        place(waypoint(&ident, kind), name, nth)
    };
    let mut found = [None; FOUND];
    let is_known = !entered.starts_with(|sign: char| sign.is_ascii_digit());
    match entered.len() {
        1 if is_known => {
            for (nth, name) in ["Baker City", "La Grande", "Joseph", "Eastern"]
                .iter()
                .enumerate()
            {
                found[nth] = Some(place("", name, nth as u32));
            }
        }
        2.. if is_known => {
            found[0] = Some(place(
                if entered.len() < 4 { "AE" } else { "" },
                "Snohomish Co",
                1,
            ))
        }
        _ => {}
    }
    Places {
        search,
        found,
        predicted: is_known.then(|| {
            place(
                if entered.len() < 4 { "DX" } else { "" },
                "Portland Intl",
                0,
            )
        }),
    }
}
