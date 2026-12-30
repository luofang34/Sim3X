//! Which way things go on the display, held against where the aeroplane truly is and how it
//! truly lies. A sense that is turned round somewhere between looks right to each part alone.

use glam::DVec3;
use sim_atmosphere::{AtmosphereError, AtmosphereField, AtmosphereSample};
use sim_geo::LocalFrame;
use sim_glass::{Rgba8, Theme};
use sim3x_avionics::command::{NavCommand, RadioCommand, TunerId};
use sim3x_avionics::demo::point;
use sim3x_avionics::earth::METRES_PER_NM;
use sim3x_avionics::navdata::{NavDb, PointKind};
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit};
use sim3x_avionics::suite::nav::{NavSource, SourceKind};

use super::course::NEWARK;
use super::radials::{DUPONT, DUPONT_KHZ};
use super::shown::screen::{ALL, PAGE, Page, Screen};
use super::*;
use crate::data_link::DataLink;

impl Flown {
    /// The display as it is now.
    fn screen(&self) -> Screen {
        Screen::on(Page::Map, (&self.deck.suite, &self.world))
    }

    /// How far the right wing truly points below the horizon, degrees.
    fn right_wing_down_deg(&self) -> f64 {
        let wing = self.board.true_state().attitude * DVec3::Y;
        let up = LocalFrame::at(&self.position()).up();
        (-wing.dot(up)).asin().to_degrees()
    }
}

/// From the seat the ground stands higher on the side of the lower wing.
#[test]
fn the_horizon_rises_toward_the_lower_wing() {
    for hand in [0.12, -0.12] {
        let mut flown = Flown::at(FIELD, 0.0);
        flown.hands.roll += hand;
        flown.fly(3.0);
        let down_deg = flown.right_wing_down_deg();
        assert!(down_deg * hand > 0.0 && down_deg.abs() > 10.0, "{down_deg}");
        let [left, right] = flown.screen().horizon();
        let rises = f64::from((left.y - right.y).atan2(right.x - left.x)).to_degrees();
        assert!(
            (rises - down_deg).abs() < 2.0,
            "the horizon rises {rises} to the right, the right wing is {down_deg} down"
        );
    }
}

/// A push against a steep bank goes toward level from either side, and no further than the
/// bank it lets go at.
#[test]
fn the_servos_push_back_from_a_steep_bank_to_either_side() {
    for side in [1.0, -1.0] {
        let steepest = |protected: bool| {
            let mut flown = Flown::at(FIELD, 0.0);
            if !protected {
                flown.press(AfcsKey::Protection(false));
            }
            flown.hands.roll += 0.12 * side;
            let mut steepest = 0.0_f64;
            flown.watch(8.0, |flown| {
                steepest = steepest.max(flown.right_wing_down_deg() * side);
                if let Some(push) = flown.asked.push.roll {
                    let toward = push.toward_deg * side;
                    assert!((toward - 30.0).abs() < 0.1, "{side}: toward {toward}");
                }
            });
            steepest
        };
        let (free, held) = (steepest(false), steepest(true));
        assert!(free > 55.0, "{side}: the pilot alone reaches {free}");
        assert!(held < free - 10.0, "{side}: {held} against {free}");
    }
}

/// The autopilot holds the altitude of an aeroplane whose trim stands nose up. The word
/// names the trim the crew must give, not the one that is there.
#[test]
fn a_trim_that_stands_nose_up_is_to_be_run_down() {
    let mut flown = Flown::at(FIELD, 0.0);
    flown.engage_level();
    let mut screen = flown.screen();
    let shown = |screen: &Screen| {
        let words = screen.words(ALL);
        ["TRIM UP", "TRIM DOWN"].map(|word| words.contains(&word))
    };
    assert_eq!(shown(&screen), [false, false]);
    for _ in 0..350 {
        flown.step();
        let airframe = flown.board.airframe_mut();
        let mut controls = airframe.fdm().system_controls();
        // The flight model's trim is positive nose down.
        controls.trim_norm[1] = -0.9;
        airframe.set_system_controls(controls);
    }
    assert!(flown.deck.suite.afcs.is_engaged());
    screen.look((&flown.deck.suite, &flown.world));
    assert_eq!(shown(&screen), [false, true]);
}

/// Where the deviation bar of `colour` stands from the middle, of the way to the outer dot,
/// to the right.
fn bar(flown: &Flown, colour: Rgba8) -> f64 {
    f64::from(flown.screen().deviation(colour))
}

/// The bar is the course and the symbol the aircraft: left of the course it stands on the
/// right.
#[test]
fn the_bar_of_a_localizer_is_on_the_side_of_the_course() {
    for aside_deg in [-1.0, 1.0] {
        let flown = NEWARK.followed(8.0, aside_deg);
        let due = NEWARK.left_deg(&flown) / (NEWARK.width_deg / 2.0);
        let shown = bar(&flown, Theme::GREEN);
        assert!((shown - due).abs() < 0.03, "{shown} and not {due}");
    }
}

#[test]
fn the_bar_of_a_range_is_on_the_side_of_the_course() {
    // South of the station and on the way there.
    let mut flown = Flown::at(DUPONT.moved(180.0, 20.0), 0.0);
    let station = RadioCommand::Active(TunerId::Nav(0), DUPONT_KHZ);
    flown.send(Command::Radio(station));
    flown.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
    flown.fly(1.0);
    flown.send(Command::Select(Select::CentreCourse));
    // A course more to the right reaches the station from further west, left of the aircraft.
    for (turned, due) in [(5, -0.5), (-10, 0.5)] {
        flown.send(Command::Select(Select::TurnCourse(turned)));
        flown.fly(0.2);
        let shown = bar(&flown, Theme::GREEN);
        assert!((shown - due).abs() < 0.08, "{shown} and not {due}");
    }
}

#[test]
fn the_bar_of_a_leg_is_on_the_side_of_the_leg() {
    for left_nm in [0.4, -0.4] {
        let start = FIELD.moved(180.0, 30.0).moved(270.0, left_nm);
        let mut flown = Flown::at(start, 0.0);
        for (ident, course_deg, nm) in [("SOUTH", 180.0, 45.0), ("NORTH", 0.0, 60.0)] {
            let point = point(ident, PointKind::Fix, course_deg, nm);
            flown.world.more.push(point.clone());
            let add = PlanEdit::Insert(usize::MAX, Box::new(point));
            flown.send(Command::Plan(PlanCommand::Edit(add)));
        }
        flown.fly(1.0);
        let suite = &flown.deck.suite;
        assert_eq!(suite.nav.cdi.kind, SourceKind::Gps);
        let scale_nm = suite.fms.guidance.unwrap().full_scale_nm;
        let here = flown.place();
        let truly_left_nm = FIELD.distance_nm(here) * (FIELD.course_deg(here) - 180.0).to_radians();
        let due = truly_left_nm / scale_nm;
        assert!(due * left_nm > 0.0, "{due}");
        let shown = bar(&flown, Theme::MAGENTA);
        assert!((shown - due).abs() < 0.05, "{shown} and not {due}");
    }
}

/// Twenty knots from 120 degrees.
struct SouthEaster;

const FROM_DEG: f64 = 120.0;

impl AtmosphereField for SouthEaster {
    fn sample(&self, at: &Geodetic, utc: UtcTime) -> Result<AtmosphereSample, AtmosphereError> {
        let mut air = GeoidStandardAtmosphere::new().sample(at, utc)?;
        let (sin, cos) = FROM_DEG.to_radians().sin_cos();
        air.wind_ned_m_s = DVec3::new(-cos, -sin, 0.0) * (20.0 * METRES_PER_NM / 3_600.0);
        Ok(air)
    }
}

/// The figure of the guide's runway tab: an arrow down is wind against the landing, one up is
/// wind from behind, and the one across points where the wind blows, as the pilot who lands
/// has it. The end against the wind is green.
#[test]
fn the_arrows_of_the_wind_are_those_of_a_pilot_who_lands_there() {
    let world = World::default();
    let weather = broadcast::heard(&mut DataLink::default(), &SouthEaster, &world);
    let mut flier = sim3x_avionics::demo::Flier::at(0.0, 0.0, 90.0);
    flier.weather = Some(weather);
    flier.fly(0.1);
    let airport = Box::new(world.airport("KTST").unwrap().point);
    let add = PlanEdit::Insert(0, airport);
    flier.send(Command::Plan(PlanCommand::Edit(add)));
    let aboard: super::shown::screen::Aboard<'_> = (&flier.suite, &world);
    let mut screen = Screen::on(Page::Waypoint, aboard);
    screen.tab("Runway", aboard);
    let (up, down, left, right) = ([0, -1], [0, 1], [-1, 0], [1, 0]);
    // Against 09 the wind comes from ahead and from the right.
    for (end, colour, arrows) in [
        ("09: ", Theme::GREEN, [down, left]),
        ("27: ", Theme::WHITE, [up, right]),
    ] {
        let at = screen.place_of(end, PAGE);
        let line = sim_glass::Rect::new(at.x, at.y - 8.0, 200.0, 16.0);
        assert_eq!(screen.words(line), [end, "17", "10", "kt"], "{end}");
        assert_eq!(screen.arrows(line, colour), arrows, "{end}");
    }
}
