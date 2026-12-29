//! What is done in each flight, most of them in wind.

use super::super::approaches::begun;
use super::super::table::{at_localizer, cruise, descent, descent_to, on_course, on_radial, tune};
use super::{Flight, Script};
use crate::command::{Command, Select};
use crate::demo::{FIELD_FT, Flier, LOCALIZER_KHZ, STEP_S};
use crate::sensed::Sensed;
use crate::suite::afcs::AfcsKey::{
    Acknowledge, Airspeed, Altitude, Approach, Autopilot, Bank, Descent, Director, Disconnect,
    Heading, Level, Navigation, Protection, TakeoffGoAround, Track, VerticalSpeed, Wheel,
    YawDamper,
};
use crate::suite::afcs::{Afcs, Lateral, Vertical};
use crate::suite::emergency_glide::GlideCommand;
use crate::suite::fms::{PlanCommand, PlanSource};

pub(super) static FLIGHTS: [Script; 15] = [
    script("headings", || in_wind(cruise()), headings),
    script("altitudes", || in_wind(cruise()), altitudes),
    script("speeds", cruise, speeds),
    script("localizer", || way_in("I09Y"), localizer),
    script("glidepath", || way_in("R09Y"), glidepath),
    script("descent, then path", || in_wind(descent_to("R09")), both),
    script("the display's plan", own_plan, by_own_plan),
    script("descent", || in_wind(descent(1_500.0)), descents),
    script("radial", || in_wind(on_radial()), radial),
    script("front course", || at_localizer(278.0, 9.0, 130.0), receiver),
    script(
        "back course",
        || at_localizer(290.0, 12.0, 230.0),
        back_course,
    ),
    script("by hand", || in_wind(cruise()), by_hand),
    script("losses", || in_wind(on_course()), losses),
    script("from the ground", standing, from_the_ground),
    script("without the engine", silent, without_the_engine),
];

const fn script(name: &'static str, from: fn() -> Flier, flown: fn(&mut Flight)) -> Script {
    Script { name, from, flown }
}

fn in_wind(mut flier: Flier) -> Flier {
    flier.wind = [13.0, -9.0];
    flier
}

fn select(flight: &mut Flight, ft: f64) {
    flight.send(Command::Select(Select::Altitude(ft)));
}

fn turn_bug(flight: &mut Flight, clicks: i32) {
    flight.send(Command::Select(Select::TurnHeading(clicks)));
}

fn is(mode: Vertical) -> impl Fn(&Flier) -> bool {
    move |flier| flier.suite.afcs.vertical() == Some(mode)
}

fn headings(flight: &mut Flight) {
    flight.press(&[Autopilot, Heading]);
    turn_bug(flight, 200);
    flight.fly(30);
    turn_bug(flight, -340);
    flight.fly(20);
    flight.press(&[Track]);
    flight.fly(30);
    turn_bug(flight, 25);
    flight.press(&[Altitude]);
    flight.fly(20);
    flight.press(&[Track, Bank(-9)]);
    flight.fly(8);
    flight.press(&[Bank(4)]);
    flight.fly(5);
    flight.press(&[Level]);
    flight.fly(10);
    flight.press(&[Autopilot]);
    flight.flier.hands = Some([-26.0, 4.0]);
    flight.fly(3);
    flight.press(&[Autopilot, Level, Heading]);
    flight.fly(3);
    flight.press(&[Heading]);
    flight.fly(5);
    // The autopilot follows a director, so that one stays.
    flight.press(&[Director, Disconnect]);
    flight.fly(6);
    flight.press(&[Director, Director]);
    flight.fly(5);
    flight.press(&[Disconnect, Acknowledge]);
    flight.fly(1);
}

fn altitudes(flight: &mut Flight) {
    select(flight, 3_600.0);
    flight.press(&[Autopilot, VerticalSpeed, Wheel(6)]);
    flight.flier.thrust += 1.3;
    flight.fly_until(200, is(Vertical::SelectedCapture));
    flight.fly(2);
    // Another altitude is selected while the first one is captured.
    select(flight, 4_000.0);
    flight.fly(10);
    flight.press(&[Airspeed, Wheel(3)]);
    flight.fly_until(200, is(Vertical::Altitude));
    flight.fly(15);
    flight.press(&[Wheel(15)]);
    flight.fly(20);
    flight.press(&[Wheel(-30)]);
    flight.fly(20);
    select(flight, 3_000.0);
    flight.press(&[Altitude, Wheel(-6)]);
    flight.fly(20);
    flight.press(&[VerticalSpeed, Wheel(-10)]);
    flight.flier.thrust -= 1.3;
    flight.fly_until(200, is(Vertical::Altitude));
    flight.fly(20);
}

fn speeds(flight: &mut Flight) {
    flight.press(&[Autopilot, Altitude]);
    flight.flier.thrust = 0.2;
    flight.fly(150);
    flight.flier.thrust = 1.6;
    flight.fly(60);
    flight.flier.altitude_ft = 9_000.0;
    select(flight, 1_000.0);
    flight.press(&[VerticalSpeed, Wheel(-20)]);
    flight.flier.thrust = 3.3;
    flight.fly(120);
    flight.flier.thrust = 0.0;
    flight.press(&[Airspeed, Wheel(-12)]);
    flight.fly(60);
}

/// On the way in to an approach with a procedure turn.
fn way_in(key: &str) -> Flier {
    let mut flier = begun(key, "FINAL", [300.0, 14.0, 150.0], [18.0, -9.0]);
    tune(&mut flier, LOCALIZER_KHZ);
    flier
}

fn low(flier: &Flier) -> bool {
    flier.altitude_ft < FIELD_FT + 300.0
}

fn go_around(flight: &mut Flight) {
    select(flight, 2_500.0);
    flight.press(&[TakeoffGoAround]);
    flight.flier.thrust += 2.0;
    flight.fly(20);
    flight.press(&[Navigation, Airspeed]);
    flight.fly(500);
}

fn localizer(flight: &mut Flight) {
    flight.press(&[Approach]);
    flight.fly_until(1_800, is(Vertical::Glideslope));
    flight.flier.thrust -= 1.0;
    flight.fly_until(600, low);
    go_around(flight);
}

fn glidepath(flight: &mut Flight) {
    flight.press(&[Approach]);
    flight.fly_until(1_800, is(Vertical::Glidepath));
    flight.flier.thrust -= 1.0;
    flight.fly_until(600, low);
    go_around(flight);
}

fn own_plan() -> Flier {
    let mut flier = in_wind(descent_to("R09"));
    let source = PlanCommand::Source(PlanSource::Internal);
    flier.send(Command::Plan(source));
    flier
}

/// A descent of the display's own plan goes with any course.
fn by_own_plan(flight: &mut Flight) {
    flight.press(&[Autopilot, Altitude, Navigation, Descent]);
    flight.fly_until(1_500, is(Vertical::Descent));
    flight.press(&[Heading]);
    flight.fly(60);
    flight.press(&[Navigation]);
    flight.fly_until(1_500, is(Vertical::Altitude));
    flight.fly(20);
}

fn both(flight: &mut Flight) {
    flight.press(&[Autopilot, Altitude, Navigation, Descent, Approach]);
    flight.fly_until(1_500, is(Vertical::Descent));
    flight.fly_until(1_500, is(Vertical::Glidepath));
    select(flight, 5_000.0);
    flight.flier.thrust -= 1.0;
    flight.fly(60);
    flight.flier.gps = false;
    flight.fly(20);
}

fn descents(flight: &mut Flight) {
    flight.fly_until(1_200, is(Vertical::Descent));
    flight.fly(20);
    flight.press(&[VerticalSpeed, Wheel(6)]);
    flight.fly(30);
    flight.press(&[Wheel(-14)]);
    flight.fly_until(300, is(Vertical::Descent));
    flight.fly(10);
    flight.flier.altitude_ft += 200.0;
    flight.fly(20);
    flight.press(&[Altitude, Descent, Descent]);
    flight.fly_until(600, is(Vertical::DescentCapture));
    flight.fly(60);
    // The next one waits for a lower altitude to be selected.
    flight.flier = descent(6_000.0);
    let begun = |flier: &Flier| {
        let path = flier.suite.vnav.path;
        path.and_then(|path| path.above_ft)
            .is_some_and(|above| above > 0.0)
    };
    flight.fly_until(1_200, begun);
    flight.fly(5);
    select(flight, 1_000.0);
    flight.fly(20);
    flight.send(Command::Plan(PlanCommand::Clear));
    flight.fly(12);
}

fn radial(flight: &mut Flight) {
    flight.press(&[Autopilot, Altitude, Navigation]);
    flight.flier.heading_true -= 60.0;
    // Over the station and away from it.
    flight.fly(1_100);
    tune(&mut flight.flier, 113_000);
    flight.fly(12);
}

fn receiver(flight: &mut Flight) {
    flight.press(&[Autopilot, Altitude, Navigation, Approach]);
    flight.fly(150);
    flight.flier.heading_true += 20.0;
    flight.fly(100);
    flight.flier.fault = |sensed| sensed.nav = [None, None];
    flight.fly(12);
}

/// Meets the course on a heading that leads away from the runway.
fn back_course(flight: &mut Flight) {
    flight.press(&[Autopilot, Altitude, Navigation]);
    flight.fly_until(400, |flier| {
        flier.suite.afcs.lateral() == Some(Lateral::BackCourse)
    });
    flight.fly(90);
    flight.flier.fault = |sensed| sensed.nav = [None, None];
    flight.fly(12);
}

fn by_hand(flight: &mut Flight) {
    for (bank, pitch, tas_kt, seconds) in [
        (55.0, 3.0, 110.0, 6),
        (-65.0, 3.0, 110.0, 3),
        (-40.0, 23.0, 110.0, 3),
        (80.0, 3.0, 110.0, 2),
        (0.0, 28.0, 110.0, 3),
        (0.0, -17.0, 110.0, 2),
        (10.0, -22.0, 110.0, 2),
        (0.0, 3.0, 50.0, 3),
        (0.0, 3.0, 180.0, 3),
        // Too low an airspeed with too low a nose, which no pitch mends.
        (0.0, -17.0, 48.0, 1),
    ] {
        flight.flier.hands = Some([bank, pitch]);
        flight.flier.tas_kt = tas_kt;
        flight.flier.altitude_ft = 3_500.0;
        flight.fly(seconds);
        flight.press(&[Disconnect, Acknowledge, Director]);
        flight.flier.hands = Some([0.0, 2.0]);
        flight.fly(3);
        flight.press(&[Director]);
    }
    // Held beyond a limit until the autopilot levels the aircraft.
    flight.flier.hands = Some([55.0, 3.0]);
    flight.flier.tas_kt = 110.0;
    flight.fly(20);
    flight.press(&[Disconnect, Protection(false)]);
    flight.fly(3);
    flight.press(&[Protection(true)]);
    flight.fly(3);
    flight.flier.servos.disconnect_held = true;
    flight.fly(6);
    flight.flier.servos.disconnect_held = false;
    flight.fly(1);
    flight.press(&[Protection(true)]);
    // Down toward the ground.
    for height_ft in [450.0, 260.0, 180.0, 450.0, 520.0] {
        flight.flier.altitude_ft = FIELD_FT + height_ft;
        flight.fly(1);
    }
}

fn losses(flight: &mut Flight) {
    type Fault = fn(&mut Sensed);
    let faults: [Fault; 9] = [
        |sensed| sensed.attitude = None,
        |sensed| sensed.air = None,
        |sensed| sensed.gps = None,
        |sensed| {
            if let Some(attitude) = &mut sensed.attitude {
                attitude.heading_deg = None;
            }
        },
        |sensed| sensed.servos.available = false,
        |sensed| sensed.servos.trim_failed = true,
        |sensed| sensed.servos.trim_switch = true,
        // As a breaker does: servos without power are not ready either.
        |sensed| (sensed.servos.available, sensed.servos.unpowered) = (false, true),
        |sensed| sensed.display_unpowered = true,
    ];
    for fault in faults {
        for keys in [
            [Autopilot, Heading, Altitude],
            [Autopilot, Track, VerticalSpeed],
            [Autopilot, Navigation, Airspeed],
        ] {
            flight.press(&keys);
            turn_bug(flight, 40);
            flight.fly(4);
            flight.flier.fault = fault;
            flight.fly(2);
            flight.press(&[Autopilot, Heading]);
            flight.fly(1);
            flight.flier.fault = |_| {};
            flight.fly(3);
            flight.press(&[Disconnect, Acknowledge, Director]);
            flight.fly(1);
        }
    }
}

/// On the runway, just given power, in an aircraft with a yaw damper.
fn standing() -> Flier {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    flier.suite.aircraft.autopilot.fitted.yaw_damper = true;
    flier.suite.afcs = Afcs::of(&flier.suite.aircraft);
    flier.uptime_s = 0.0;
    flier.altitude_ft = FIELD_FT;
    flier.fault = |sensed| sensed.on_ground = true;
    flier.hands = Some([0.0, 0.0]);
    flier.fly(STEP_S);
    flier
}

fn from_the_ground(flight: &mut Flight) {
    flight.press(&[Autopilot]);
    flight.fly(9);
    select(flight, 1_200.0);
    flight.press(&[TakeoffGoAround, Heading, TakeoffGoAround, YawDamper]);
    flight.fly(3);
    // Nothing holds this aircraft up on the runway, so it is put back there.
    flight.flier.altitude_ft = FIELD_FT;
    flight.flier.fault = |_| {};
    flight.flier.hands = None;
    flight.flier.pitch_deg = 7.0;
    flight.flier.thrust += 2.0;
    flight.press(&[Autopilot]);
    flight.fly(20);
    flight.press(&[Airspeed]);
    flight.fly(60);
    flight.press(&[YawDamper, YawDamper]);
    flight.fly(1);
    flight.press(&[Disconnect]);
    flight.fly(2);
    flight.press(&[Acknowledge, YawDamper]);
    flight.flier.servos.available = false;
    flight.fly(2);
}

fn silent() -> Flier {
    let mut flier = Flier::at(270.0, 5.0, 90.0);
    flier.suite.aircraft.navigators.emergency_glide = crate::aircraft::GlideControl::Switch;
    flier.altitude_ft = FIELD_FT + 5_000.0;
    flier.fly(6.0);
    flier.thrust = 0.0;
    flier
}

fn without_the_engine(flight: &mut Flight) {
    flight.press(&[Autopilot, Altitude]);
    flight.fly(2);
    flight.send(Command::EmergencyGlide(GlideCommand::Activate));
    flight.fly(200);
    flight.press(&[Heading]);
    flight.fly(20);
    flight.send(Command::EmergencyGlide(GlideCommand::Cancel));
    flight.fly(20);
    // Once more, and this time the course goes with the glide.
    flight.send(Command::EmergencyGlide(GlideCommand::Activate));
    flight.fly(20);
    flight.send(Command::EmergencyGlide(GlideCommand::Cancel));
    flight.fly(10);
}
