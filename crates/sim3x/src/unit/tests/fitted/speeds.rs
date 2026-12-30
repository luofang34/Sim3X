//! Airspeeds in miles or in kilometres per hour.

use sim_glass::{Rect, Theme};

use sim3x_avionics::aircraft::SpeedUnit;
use sim3x_avionics::command::{Command, Setting};
use sim3x_avionics::suite::afcs::AfcsKey;

use super::super::crew::Crew;
use super::super::instruments::layout;
use super::super::painted::{Mark, Shape};
use super::aboard;
use crate::unit::Key;

const MPH_PER_KT: f64 = 1.150_78;

/// Under way with the airspeed in `unit` and held by the autopilot, on the whole screen.
pub(in crate::unit::tests) fn read_in(unit: SpeedUnit) -> Crew {
    let mut crew = aboard(|aircraft| aircraft.speed_unit = unit);
    crew.hold(Key::Back);
    crew.flier.send(Command::Afcs(AfcsKey::Autopilot));
    crew.flier.send(Command::Afcs(AfcsKey::Airspeed));
    crew.pass(0.1);
    crew
}

/// The same on round gauges.
pub(in crate::unit::tests) fn round_in(unit: SpeedUnit) -> Crew {
    let mut crew = read_in(unit);
    let mut setup = crew.flier.suite.settings.pfd;
    setup.round_gauges = true;
    crew.flier.send(Command::Set(Setting::Pfd(setup)));
    crew.pass(0.1);
    crew
}

/// The figures along the scale in `place`, with where they stand.
fn figures(crew: &Crew, place: Rect) -> Vec<(f64, Mark)> {
    let painted = crew.painted();
    let words = painted.into_iter().filter_map(|mark| {
        let Shape::Word(text) = &mark.shape else {
            return None;
        };
        let here = place.contains(mark.middle()) && mark.colour == Theme::WHITE;
        let value = text.parse().ok().filter(|_| here)?;
        Some((value, mark))
    });
    words.collect()
}

#[test]
fn the_tape_the_flags_and_the_bug_are_in_the_unit_of_the_aircraft() {
    let mut crew = read_in(SpeedUnit::MilesPerHour);
    let ias_kt = crew.flier.suite.sensed.air.unwrap().ias_kt;
    let (tape, middle) = (layout().airspeed, layout().centre.y);
    let y = |kt: f64| middle - ((kt - ias_kt) * MPH_PER_KT * 4.0) as f32;
    let marks: Vec<_> = figures(&crew, tape)
        .into_iter()
        .filter(|(value, mark)| *value >= 60.0 && (mark.middle().y - middle).abs() > 40.0)
        .collect();
    assert!(marks.len() > 3);
    for (mph, mark) in marks {
        assert_eq!(mph % 10.0, 0.0);
        let off = mark.middle().y - y(mph / MPH_PER_KT);
        assert!(off.abs() < 1.0, "{mph} stands {off} pixels off");
    }
    let flag = &crew.flier.suite.aircraft.flags[0];
    let letters = crew.words(&flag.letter.to_string());
    let beside = letters
        .iter()
        .find(|word| word.middle().x < layout().centre.x);
    assert!((beside.unwrap().middle().y - y(flag.kt)).abs() < 1.0);
    // What the autopilot holds is told in the same unit, the true airspeed in knots.
    assert_eq!(crew.words("MPH").len(), 2);
    let above = |word: &Mark| word.at[0].y < tape.y && word.at[0].x < tape.right();
    assert!(crew.words("KT").iter().any(above));
    let held = crew.flier.suite.afcs.reference().unwrap().number() * MPH_PER_KT;
    let held = |by: f64| format!("{:.0}", held + by);
    assert_eq!(crew.words(&held(0.0)).len(), 2);
    crew.flier.send(Command::Afcs(AfcsKey::Wheel(-1)));
    crew.pass(0.1);
    assert_eq!(crew.words(&held(1.0)).len(), 2);
}

#[test]
fn a_round_gauge_has_a_scale_for_each_unit() {
    let middle = layout().centre;
    let place = Rect::centred(sim_glass::pt(middle.x - 387.0, middle.y), 230.0, 230.0);
    let ends = [
        (SpeedUnit::Knots, [40.0, 180.0]),
        (SpeedUnit::MilesPerHour, [40.0, 180.0]),
        (SpeedUnit::KilometresPerHour, [80.0, 360.0]),
    ];
    for (unit, ends) in ends {
        let crew = round_in(unit);
        let found = figures(&crew, place);
        let shown = unit
            .of_kt(crew.flier.suite.sensed.air.unwrap().ias_kt)
            .round();
        let scale = found
            .iter()
            .map(|(value, _)| *value)
            .filter(|v| *v != shown);
        let scale: Vec<f64> = scale.filter(|value| value % 20.0 == 0.0).collect();
        let [least, most] = [f64::min, f64::max].map(|of| scale.iter().copied().reduce(of));
        assert_eq!([least, most], ends.map(Some), "{unit:?} {scale:?}");
        assert!(crew.words(unit.label()).len() >= 2);
    }
}
