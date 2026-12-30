//! Airspeed, altitude, vertical speed and the deviation beside them.

use sim_glass::{Rect, Theme, pt};

use sim3x_avionics::Command;
use sim3x_avionics::command::{Select, VnavCommand};
use sim3x_avionics::demo::Flier;
use sim3x_avionics::navdata::NavDb;
use sim3x_avionics::sensed::NavGuidance;
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::fms::{NavigatorCommand, PlanCommand};
use sim3x_avionics::suite::vnav::VnavProfile;

use super::super::album::instruments::approaching;
use super::super::painted::Shape;
use super::{Crew, faulty, follow_localizer, full, layout, set_up};
use crate::unit::act::{Act, Entry, KeyCap, NumberFor, Popup};

#[test]
fn a_parked_airspeed_tape_lists_the_reference_speeds() {
    let mut crew = full();
    crew.flier.fault = |sensed| {
        if let Some(air) = &mut sensed.air {
            air.ias_kt = 29.0;
        }
    };
    crew.pass(1.0);
    assert_eq!(crew.words("--").len(), 1);
    let tape = layout().airspeed;
    let mut last = 0.0;
    let mut flags = crew.flier.suite.aircraft.flags.clone();
    flags.sort_by(|a, b| b.kt.total_cmp(&a.kt));
    for flag in flags {
        let value = crew.words(&format!("{:.0}", flag.kt));
        let listed = value.iter().find(|word| word.colour == Theme::CYAN);
        let at = listed.unwrap().middle();
        assert!(tape.contains(at) && at.y > last, "{}", flag.letter);
        last = at.y;
    }
    crew.flier.fault = |sensed| {
        if let Some(air) = &mut sensed.air {
            air.ias_kt = 31.0;
        }
    };
    crew.pass(1.0);
    assert!(crew.words("--").is_empty() && !crew.reads("105", Theme::CYAN));
}

#[test]
fn the_figure_the_altitude_bug_is_on_is_cyan() {
    let mut crew = full();
    crew.flier.send(Command::Select(Select::Altitude(3_100.0)));
    crew.pass(0.2);
    let tape = layout().altitude;
    let figures = |crew: &Crew, colour| {
        let marks = crew.painted_in(tape, colour);
        let words = marks.into_iter().filter_map(|mark| match mark.shape {
            Shape::Word(word) => Some(word),
            _ => None,
        });
        words.collect::<Vec<_>>()
    };
    assert_eq!(figures(&crew, Theme::CYAN), ["3", "100"]);
    assert!(figures(&crew, Theme::WHITE).contains(&"900".to_owned()));
}

#[test]
fn set_to_current_fills_in_what_enter_then_takes() {
    let mut crew = full();
    crew.flier.send(Command::Select(Select::Altitude(5_000.0)));
    crew.pass(0.1);
    crew.tap(&Act::Enter(Entry::Altitude));
    crew.tap_on(|act| matches!(act, Act::Fill(_)));
    assert!((crew.flier.suite.selections.altitude_ft.unwrap() - 5_000.0).abs() < 0.1);
    assert!(matches!(crew.top(), Some(Popup::Pad(_))));
    crew.tap(&Act::Key(KeyCap::Enter));
    assert!((crew.flier.suite.selections.altitude_ft.unwrap() - 3_000.0).abs() < 11.0);
    assert_eq!(crew.top(), None);
}

/// Cyan until they are reached, however near (190-02472-00, the figure of "Barometric Minimum
/// Alert").
#[test]
fn the_minimums_are_yellow_from_when_they_are_reached_until_they_are_left() {
    let mut crew = full();
    assert_eq!(crew.words("____").len(), 1, "none is set yet");
    crew.flier
        .send(Command::Select(Select::Minimums(Some(2_500.0))));
    crew.flier.fault = |sensed| {
        if let Some(air) = &mut sensed.air {
            air.vs_fpm = -500.0;
        }
    };
    let mut colour_at = |altitude_ft: f64| {
        crew.flier.altitude_ft = altitude_ft;
        crew.pass(0.3);
        // The figure on the scale is as long.
        let scale = layout().altitude;
        let words = crew.words("2500").into_iter();
        let mut in_the_box = words.filter(|word| !scale.contains(word.middle()));
        let of_the_box = in_the_box.next().unwrap().colour;
        // The bug on the tape: a bracket whose middle stands at its altitude.
        let mut bugs = crew.painted();
        bugs.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 10);
        bugs.retain(|mark| scale.contains(mark.middle()) && mark.at[0].x < scale.x + 20.0);
        assert_eq!(bugs.len(), 1, "at {altitude_ft}");
        assert_eq!(bugs[0].colour, of_the_box, "at {altitude_ft}");
        of_the_box
    };
    assert_eq!(colour_at(2_700.0), Theme::CYAN);
    assert_eq!(colour_at(2_590.0), Theme::CYAN);
    assert_eq!(colour_at(2_495.0), Theme::YELLOW);
    assert_eq!(colour_at(2_545.0), Theme::YELLOW);
    assert_eq!(colour_at(2_555.0), Theme::CYAN);
}

#[test]
fn an_altitude_left_colours_only_the_selected_one() {
    let mut crew = full();
    crew.pass(1.0);
    crew.flier.altitude_ft = 3_260.0;
    crew.pass(7.0);
    let above = layout().altitude;
    let plate = sim_glass::Rect::new(above.x, above.y - 28.0, above.w, 28.0);
    assert!(!crew.painted_in(plate, Theme::YELLOW).is_empty());
    let beside = pt(above.right() - 40.0, layout().centre.y);
    let digits = sim_glass::Rect::centred(beside, 60.0, 50.0);
    assert!(crew.painted_in(digits, Theme::YELLOW).is_empty());
}

fn without_glide_slope(sensed: &mut sim3x_avionics::sensed::Sensed) {
    for signal in sensed.nav.iter_mut().flatten() {
        if let NavGuidance::Localizer { up_deg, .. } = &mut signal.guidance {
            *up_deg = None;
        }
    }
}

#[test]
fn a_localizer_without_its_glide_slope_says_so() {
    let mut crew = approaching("I09", 9.0, 0.0, 1_900.0);
    follow_localizer(&mut crew);
    assert!(!crew.reads("GS", Theme::YELLOW));
    crew.flier.fault = without_glide_slope;
    crew.pass(0.5);
    assert!(crew.reads("NO", Theme::YELLOW) && crew.reads("GS", Theme::YELLOW));
}

fn without_corrections(sensed: &mut sim3x_avionics::sensed::Sensed) {
    if let Some(fix) = &mut sensed.gps {
        fix.augmented = false;
    }
}

/// The navigator ends the approach there: its guide, "Flying the LPV Approach".
#[test]
fn a_glidepath_no_longer_good_enough_says_so_past_the_final_fix() {
    let mut crew = approaching("R09", 5.0, 0.0, 1_500.0);
    assert!(crew.reads("LPV", Theme::MAGENTA) && !crew.reads("GP", Theme::YELLOW));
    crew.flier.fault = without_corrections;
    crew.pass(0.5);
    assert!(crew.reads("NO", Theme::YELLOW) && crew.reads("GP", Theme::YELLOW));
    assert!(!crew.flier.suite.nav.cdi.is_guided());
    crew.flier
        .send(Command::Navigator(NavigatorCommand::ReadMessages));
    crew.pass(0.5);
    assert!(crew.reads("TERM", Theme::MAGENTA));
}

/// Lost before the fix, the lateral guidance goes on behind it: the display's guide,
/// "Glidepath - GPS Source".
#[test]
fn an_approach_downgraded_before_the_final_fix_goes_on_without_its_glidepath() {
    let mut crew = approaching("R09", 7.0, 0.0, 1_900.0);
    assert!(crew.reads("LPV", Theme::MAGENTA));
    crew.flier.fault = without_corrections;
    crew.pass(0.5);
    assert!(crew.reads("LNAV", Theme::MAGENTA) && !crew.reads("GP", Theme::YELLOW));
    crew.pass(30.0);
    assert!(crew.reads("NO", Theme::YELLOW) && crew.reads("GP", Theme::YELLOW));
    assert!(crew.reads("LNAV", Theme::MAGENTA));
}

/// How often a mark in `colour` with `corners` corners stands on the deviation scale.
fn on_scale(crew: &Crew, colour: sim_glass::Rgba8, corners: usize) -> usize {
    let at = layout();
    let middle = pt(at.altitude.x - 17.0, at.centre.y);
    let scale = sim_glass::Rect::centred(middle, 26.0, 180.0);
    let marks = crew.painted_in(scale, colour);
    // Not the line across the middle, whose upper corners are level.
    let pointed = |mark: &&super::super::painted::Mark| {
        mark.at.len() == corners && mark.at[0].y != mark.at[1].y
    };
    marks.iter().filter(pointed).count()
}

/// Down to the runway at 800 feet a mile and a half before it.
fn descend_beside(crew: &mut Crew) {
    let profile = VnavProfile {
        waypoint: "RW09".to_owned(),
        rate_fpm: 500.0,
        altitude_ft: 800.0,
        above_waypoint: false,
        before_nm: 2.0,
    };
    crew.flier
        .send(Command::Vnav(VnavCommand::Set(Some(profile))));
    crew.pass(1.0);
}

#[test]
fn a_descent_and_a_glide_slope_show_beside_each_other() {
    let mut crew = approaching("I09", 8.5, 0.0, 2_300.0);
    follow_localizer(&mut crew);
    assert_eq!(on_scale(&crew, Theme::GREEN, 4), 1, "the diamond");
    assert_eq!(on_scale(&crew, Theme::MAGENTA, 3), 0);
    descend_beside(&mut crew);
    assert_eq!(on_scale(&crew, Theme::GREEN, 4), 1);
    assert_eq!(on_scale(&crew, Theme::MAGENTA, 3), 1, "the chevron");
}

#[test]
fn a_glidepath_is_a_diamond_white_while_only_previewed() {
    let mut crew = approaching("R09", 14.0, 0.0, 2_400.0);
    assert_eq!(on_scale(&crew, Theme::WHITE, 4), 1);
    assert_eq!(on_scale(&crew, Theme::MAGENTA, 4), 0);
    crew = approaching("R09", 5.0, 0.0, 1_500.0);
    assert_eq!(on_scale(&crew, Theme::MAGENTA, 4), 1);
    assert_eq!(on_scale(&crew, Theme::MAGENTA, 3), 0, "no chevron");
}

#[test]
fn a_descent_goes_two_hundred_feet_above_its_end() {
    let mut crew = approaching("R09", 8.5, 0.0, 2_300.0);
    descend_beside(&mut crew);
    assert_eq!(on_scale(&crew, Theme::MAGENTA, 3), 1);
    crew.flier.altitude_ft = 990.0;
    crew.pass(0.2);
    assert_eq!(on_scale(&crew, Theme::MAGENTA, 3), 0);
}

#[test]
fn a_descent_can_be_set_up_on_a_course_direct_to_a_point() {
    let mut crew = full();
    crew.flier = Flier::at(270.0, 9.0, 90.0);
    crew.flier.altitude_ft = 3_000.0;
    crew.on_own_plan();
    crew.pass(0.3);
    crew.open(Popup::Vnav);
    assert_eq!(crew.words("No active flight plan").len(), 1);
    crew.unit.state.popups.clear();
    let field = crew.flier.world.named("KTST", crew.flier.at).remove(0);
    let direct = PlanCommand::DirectTo(Box::new(field), None);
    crew.flier.send(Command::Plan(direct));
    crew.pass(0.3);
    assert!(crew.flier.suite.fms.plan.legs.is_empty());
    crew.open(Popup::Vnav);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::VnavAltitude)));
    crew.enter("800");
    crew.unit.state.popups.clear();
    crew.pass(0.3);
    let profile = crew.flier.suite.vnav.profile.clone().unwrap();
    assert_eq!(
        (profile.waypoint.as_str(), profile.altitude_ft),
        ("KTST", 800.0)
    );
    assert!(crew.flier.suite.vnav.path.is_some(), "it leads there");
    // Five miles before the field and 2200 feet lower are too near for 500 feet a minute:
    // the descent has begun.
    assert_eq!(on_scale(&crew, Theme::MAGENTA, 3), 1, "{profile:?}");
}

/// The cyan figure close above `at`.
fn figure_above(crew: &Crew, at: sim_glass::Rect) -> Option<String> {
    let above = sim_glass::Rect::new(at.x, at.y - 24.0, at.w.max(60.0), 24.0);
    let marks = crew.painted_in(above, Theme::CYAN);
    let mut words = marks.into_iter().filter_map(|mark| match mark.shape {
        Shape::Word(word) if word != "KT" => Some(word),
        _ => None,
    });
    words.next()
}

#[test]
fn the_speed_the_director_holds_stands_above_its_scale() {
    let mut crew = full();
    let scales = |crew: &Crew| {
        // The true airspeed stands between the tape and the figure.
        let tape = layout().airspeed;
        let over_tas = sim_glass::Rect::new(tape.x, tape.y - 28.0, tape.w, 1.0);
        (
            figure_above(crew, over_tas),
            figure_above(crew, layout().vertical),
        )
    };
    assert_eq!(scales(&crew), (None, None));
    // Far below, so that the altitude is not captured meanwhile.
    let press = |crew: &mut Crew, keys: [AfcsKey; 2]| {
        for key in keys {
            crew.flier.send(Command::Afcs(key));
        }
        crew.pass(0.2);
    };
    crew.flier.send(Command::Select(Select::Altitude(500.0)));
    crew.flier.send(Command::Afcs(AfcsKey::Director));
    press(&mut crew, [AfcsKey::VerticalSpeed, AfcsKey::Wheel(-4)]);
    assert_eq!(scales(&crew), (None, Some("400".to_owned())));
    press(&mut crew, [AfcsKey::Airspeed, AfcsKey::Wheel(8)]);
    let held = |crew: &Crew| format!("{:.0}", crew.flier.suite.afcs.reference().unwrap().number());
    let slower = held(&crew);
    assert_eq!(scales(&crew), (Some(slower.clone()), None));
    // Round gauges say the same.
    set_up(&mut crew, |pfd| pfd.round_gauges = true);
    assert!(crew.reads(&slower, Theme::CYAN));
    press(&mut crew, [AfcsKey::VerticalSpeed, AfcsKey::Wheel(-3)]);
    let falling = format!(
        "{:.0}",
        crew.flier.suite.afcs.reference().unwrap().number().abs()
    );
    assert!(!crew.reads(&slower, Theme::CYAN) && crew.reads(&falling, Theme::CYAN));
}

#[test]
fn a_descent_can_end_after_its_waypoint() {
    let mut crew = approaching("R09", 11.0, 0.0, 2_300.0);
    crew.on_own_plan();
    descend_beside(&mut crew);
    let before = |crew: &Crew| {
        let profile = crew.flier.suite.vnav.profile.as_ref();
        profile.unwrap().before_nm
    };
    crew.open(Popup::Vnav);
    let sides = |act: &Act| match act {
        Act::Open(Popup::Choices(choices)) => choices.title == "Before / After",
        _ => false,
    };
    crew.tap_on(sides);
    crew.tap_on(|act| {
        let Act::SendClose(Command::Vnav(VnavCommand::Set(Some(profile)))) = act else {
            return false;
        };
        profile.before_nm < 0.0
    });
    assert!((before(&crew) + 2.0).abs() < 1e-9);
    crew.unit.state.popups.clear();
    // The number keeps the side the pilot chose.
    crew.open(Popup::Vnav);
    crew.tap(&Act::Enter(Entry::Number(NumberFor::VnavBefore)));
    crew.enter("3");
    assert!((before(&crew) + 3.0).abs() < 1e-9, "{}", before(&crew));
}

#[test]
fn a_drum_about_to_turn_shows_the_figure_after_the_next() {
    let drum = |crew: &Crew| {
        let (tape, middle) = (layout().airspeed, layout().centre.y);
        let window = Rect::new(tape.right() - 36.0, middle - 35.0, 20.0, 70.0);
        let figures = ["9", "0", "1"].map(|figure| {
            let mut words = crew.words(figure);
            words.retain(|word| window.contains(word.middle()));
            words.first().map(|word| word.middle().y - middle)
        });
        figures.map(|y| y.unwrap_or(f32::NAN))
    };
    let mut crew = faulty(|sensed| sensed.air.as_mut().unwrap().ias_kt = 99.95);
    let [before, now, after] = drum(&crew);
    assert!(
        now.abs() < 2.0 && before > 25.0 && after < -25.0,
        "{before} {now} {after}"
    );
    crew.flier.fault = |sensed| sensed.air.as_mut().unwrap().ias_kt = 100.05;
    crew.pass(0.2);
    // Nothing leaps when it has turned.
    let turned = drum(&crew);
    for (was, is) in [before, now, after].into_iter().zip(turned) {
        assert!((was - is).abs() < 4.0, "{was} {is}");
    }
}

#[test]
fn every_five_hundred_is_lettered_as_one_number() {
    let mut crew = full();
    let on_tape = |crew: &Crew, word: &str| {
        let words = crew.words(word);
        words
            .iter()
            .filter(|word| layout().altitude.contains(word.middle()))
            .count()
    };
    for (ft, whole, [front, above, below]) in [
        (3_000.0, "3000", ["3", "100", "900"]),
        (2_500.0, "2500", ["2", "600", "400"]),
        (-500.0, "-500", ["-", "400", "600"]),
    ] {
        crew.flier.altitude_ft = ft;
        crew.pass(0.2);
        let found = [whole, front, above, below].map(|word| on_tape(&crew, word) > 0);
        assert_eq!(found, [true; 4], "at {ft} ft");
    }
}

/// The guide's figures have this scale; its text asks for four hundred feet at a time.
#[test]
fn a_hundred_feet_take_sixty_pixels_of_their_tape_and_ten_knots_forty() {
    let crew = full();
    let apart = |tape: Rect, words: [&str; 2]| {
        let [upper, lower] = words.map(|word| {
            let mut words = crew.words(word);
            words.retain(|word| tape.contains(word.at[0]));
            words[0].at[0].y
        });
        lower - upper
    };
    let tape = layout().altitude;
    let two_hundred = apart(tape, ["100", "900"]);
    assert!((two_hundred - 120.0).abs() < 0.1, "{two_hundred}");
    assert!(tape.h / two_hundred * 200.0 >= 400.0);
    let forty = apart(layout().airspeed, ["120", "80"]);
    assert!((forty - 160.0).abs() < 0.1, "{forty}");
}
