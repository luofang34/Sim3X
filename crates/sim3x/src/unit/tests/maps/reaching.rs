//! The rings and lines that show where the aircraft can get to.

use sim_glass::{Point, Rgba8, Theme};

use super::super::album::set_map;
use super::super::crew::Crew;
use super::super::drawn::{on_ground, on_screen, projection};
use super::super::ink::{Ink, Line};
use super::super::painted::Shape;
use crate::unit::state::RANGES_NM;
use sim3x_avionics::earth::LatLon;

/// Takes the range that is `nm`.
fn range(crew: &mut Crew, nm: f64) {
    crew.unit.state.map.range = RANGES_NM.iter().position(|range| *range == nm).unwrap();
    crew.pass(0.5);
}

/// The lines of `colour` on the map.
fn lines(crew: &Crew, colour: Rgba8) -> Vec<Line> {
    let map = projection(crew);
    let ink = Ink::of(crew.frame());
    let lines = ink.lines_of(colour);
    let on_map = lines.filter(|line| line.points.iter().any(|at| map.rect.contains(*at)));
    on_map.cloned().collect()
}

/// How far the points of `line` are from `centre`: the least and the most, nautical miles.
fn radii(crew: &Crew, line: &Line, centre: LatLon) -> [f64; 2] {
    let map = projection(crew);
    let away = line.points.iter();
    let away = away.map(|at| on_ground(&map, *at).distance_nm(centre));
    away.fold([f64::MAX, 0.0], |[least, most], nm| {
        [least.min(nm), most.max(nm)]
    })
}

#[test]
fn the_fuel_rings_are_as_far_as_the_fuel_and_the_wind_carry() {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| {
        map.fuel_range = true;
        map.fuel_reserve_min = 45;
    });
    range(&mut crew, 200.0);
    let suite = &crew.flier.suite;
    let endurance = suite.engine.endurance_h(&suite.sensed.engine).unwrap();
    let (tas, wind) = (suite.flight.tas_kt.unwrap(), suite.flight.wind.unwrap());
    let here = suite.sensed.gps.unwrap().at;
    // The air the aircraft flies in has moved by then.
    let centre = |hours: f64| here.moved(wind.from_deg() + 180.0, wind.speed_kt() * hours);
    let green = lines(&crew, Theme::GREEN);
    let (solid, dashes): (Vec<_>, Vec<_>) = green
        .into_iter()
        .filter(|line| line.width <= 2.0)
        .partition(|line| line.points.len() > 20);
    assert_eq!(solid.len(), 1);
    let off = |[least, most]: [f64; 2], nm: f64| (least - nm).abs().max((most - nm).abs()) / nm;
    let to_empty = radii(&crew, &solid[0], centre(endurance));
    assert!(off(to_empty, tas * endurance) < 0.02, "{to_empty:?}");
    let left = endurance - 0.75;
    assert!(dashes.len() > 20);
    for dash in &dashes {
        let to_reserve = radii(&crew, dash, centre(left));
        assert!(off(to_reserve, tas * left) < 0.02, "{to_reserve:?}");
    }
    // The reserve is already being used.
    let minutes = (endurance * 60.0) as u16 + 10;
    set_map(&mut crew, |map| map.fuel_reserve_min = minutes);
    crew.pass(0.5);
    let ring = |line: &Line| line.points.len() > 20;
    assert!(!lines(&crew, Theme::GREEN).iter().any(ring));
    assert!(lines(&crew, Theme::YELLOW).iter().any(ring));
}

#[test]
fn the_ring_of_the_glide_fades_into_view_at_five_hundred_feet() {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| map.glide_ring = true);
    crew.pass(6.0);
    range(&mut crew, 5.0);
    let mut seen = |above_ft: Option<f64>, oat_c: Option<f64>| {
        let suite = &mut crew.flier.suite;
        suite.flight.above_ground_ft = above_ft;
        suite.sensed.air.as_mut().unwrap().oat_c = oat_c;
        crew.look();
        let ink = Ink::of(crew.frame());
        let mut rings = ink.lines.iter().filter(|line| line.points.len() > 30);
        let ring = rings.find(|line| Theme::with_alpha(line.colour, 255) == Theme::CYAN);
        ring.map(|line| line.colour.a)
    };
    assert_eq!(seen(Some(2_000.0), Some(10.0)), Some(255));
    assert_eq!(seen(Some(500.0), Some(10.0)), Some(127));
    assert_eq!(seen(Some(400.0), Some(10.0)), None);
    assert_eq!(seen(None, Some(10.0)), Some(255), "the ground is not known");
    assert_eq!(seen(Some(2_000.0), None), None, "without a temperature");
}

#[test]
fn an_arc_marks_where_the_selected_altitude_is_reached() {
    let mut crew = Crew::aboard();
    set_map(&mut crew, |map| map.altitude_arc = true);
    let arc = |crew: &Crew| {
        let cyan = lines(crew, Theme::CYAN).into_iter();
        // The marks of the compass have as many points as they have ends.
        cyan.filter(|line| line.width == 2.0 && line.points.len() > 2)
            .collect::<Vec<_>>()
    };
    crew.flier.fault = |sensed| {
        if let Some(air) = &mut sensed.air {
            air.vs_fpm = 500.0;
        }
    };
    crew.pass(0.5);
    let altitude = crew.flier.suite.flight.altitude_ft.unwrap();
    crew.flier.suite.selections.altitude_ft = Some(altitude + 1_000.0);
    range(&mut crew, 3.0);
    let suite = &crew.flier.suite;
    let fix = suite.sensed.gps.unwrap();
    let to_go = suite.selections.altitude_ft.unwrap() - suite.flight.altitude_ft.unwrap();
    let nm = to_go / 500.0 / 60.0 * fix.ground_speed_kt;
    let drawn = arc(&crew);
    assert_eq!(drawn.len(), 1);
    let [least, most] = radii(&crew, &drawn[0], fix.at);
    assert!((least - nm).abs() < 0.1 && (most - nm).abs() < 0.1);
    // Climbing away from an altitude below never reaches it.
    crew.flier.suite.selections.altitude_ft = Some(altitude - 1_000.0);
    crew.pass(0.5);
    assert!(arc(&crew).is_empty());
}

#[test]
fn chevrons_lead_to_the_best_airport() {
    let mut crew = Crew::aboard();
    let chevrons = |crew: &Crew| {
        let cyan = crew.painted_in(projection(crew).rect, Theme::CYAN);
        let cyan = cyan.into_iter();
        cyan.filter(|mark| mark.shape == Shape::Filled && mark.at.len() == 6)
            .map(|mark| [mark.at[1], mark.at[0], mark.at[5]])
            .collect::<Vec<_>>()
    };
    crew.pass(6.0);
    assert!(chevrons(&crew).is_empty());
    set_map(&mut crew, |map| map.best_airport_line = true);
    range(&mut crew, 0.5);
    let map = projection(&crew);
    let suite = &crew.flier.suite;
    let from = on_screen(&map, suite.sensed.gps.unwrap().at);
    let to = on_screen(&map, suite.glide.pointed.as_ref().unwrap().at);
    let way = [to.x - from.x, to.y - from.y];
    let length = way[0].hypot(way[1]);
    let tips = chevrons(&crew);
    assert!(tips.len() > 2, "{} px to go", length);
    let along = |at: Point| ((at.x - from.x) * way[0] + (at.y - from.y) * way[1]) / length;
    for [one, tip, other] in tips {
        let beside = ((tip.x - from.x) * way[1] - (tip.y - from.y) * way[0]) / length;
        let there = along(tip);
        assert!(beside.abs() < 0.5 && there > 0.0 && there < length);
        // It points to the airport, away from the aircraft.
        assert!(along(one) < there - 2.0 && along(other) < there - 2.0);
    }
}
