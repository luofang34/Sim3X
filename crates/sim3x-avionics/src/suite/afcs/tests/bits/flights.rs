//! The flights that are summed up, most of them in wind: between them they meet every mode,
//! armed and flown, every loss, every limit and every push.

use super::super::approaches::begun;
use super::super::table::{at_localizer, cruise, descent, descent_to, on_course, on_radial, tune};
use super::{Flight, Script};
use crate::command::{Command, Select};
use crate::demo::{FIELD_FT, Flier, LOCALIZER_KHZ, STEP_S};
use crate::sensed::Sensed;
use crate::suite::afcs::AfcsKey::{
    Acknowledge, Airspeed, Altitude, Approach, Autopilot, Bank, Director, Disconnect, Heading,
    Level, Nav, Protection, TakeoffGoAround, Track, VerticalNav, VerticalSpeed, Wheel, YawDamper,
};
use crate::suite::afcs::{Lateral, Vertical};
use crate::suite::emergency_glide::GlideCommand;
use crate::suite::fms::{PlanCommand, PlanSource};

pub(super) static FLIGHTS: [Script; 15] = [
    script(
        "headings",
        || in_wind(cruise()),
        headings,
        [0xa6d3_0bbd_110b_2c43, 0x4932_ea71_9805_533a],
    ),
    script(
        "altitudes",
        || in_wind(cruise()),
        altitudes,
        [0x599b_5d39_1e06_1670, 0x1f5f_fd8f_f87c_b733],
    ),
    script(
        "speeds",
        cruise,
        speeds,
        [0x1bcf_097d_7fac_2607, 0x023c_fbba_938f_0332],
    ),
    script(
        "localizer",
        || way_in("I09Y"),
        localizer,
        [0xb472_1da3_3fe0_7463, 0x9df7_9a8d_e3c2_085a],
    ),
    script(
        "glidepath",
        || way_in("R09Y"),
        glidepath,
        [0x8aad_060f_3194_2c37, 0x7f00_d3d5_8c40_218a],
    ),
    script(
        "descent, then path",
        || in_wind(descent_to("R09")),
        both,
        [0x3409_9913_cb8e_0515, 0xfd8e_6cf0_cb87_488e],
    ),
    script(
        "the display's plan",
        own_plan,
        by_own_plan,
        [0x6837_ef54_8ec0_64ae, 0x760c_0b87_e573_7592],
    ),
    script(
        "descent",
        || in_wind(descent(1_500.0)),
        descents,
        [0x1170_c6d1_75ff_3800, 0x3fc8_de1d_8ecc_d455],
    ),
    script(
        "radial",
        || in_wind(on_radial()),
        radial,
        [0x550d_39f1_a4b0_8832, 0x27a4_1ae9_568d_f49d],
    ),
    script(
        "front course",
        || at_localizer(278.0, 9.0, 130.0),
        receiver,
        [0x638b_0e32_9c83_57f7, 0x8748_1f27_e7b8_3d0d],
    ),
    script(
        "back course",
        || at_localizer(290.0, 12.0, 230.0),
        back_course,
        [0xc148_57fb_ae84_79da, 0x5c72_5fc6_126c_339e],
    ),
    script(
        "by hand",
        || in_wind(cruise()),
        by_hand,
        [0xfa62_9917_ee94_e108, 0x27ae_fcef_6349_c3a5],
    ),
    script(
        "losses",
        || in_wind(on_course()),
        losses,
        [0xfeec_7492_7a2f_d13e, 0x0186_0973_28ea_0d91],
    ),
    script(
        "from the ground",
        standing,
        from_the_ground,
        [0x5492_8873_71b6_d944, 0x1b9a_0cbe_8b05_5f51],
    ),
    script(
        "without the engine",
        silent,
        without_the_engine,
        [0xba66_463c_f869_a0c2, 0xb2c9_4599_9daf_91a5],
    ),
];

const fn script(
    name: &'static str,
    from: fn() -> Flier,
    flown: fn(&mut Flight<'_>),
    sums: [u64; 2],
) -> Script {
    Script {
        name,
        from,
        flown,
        sums,
    }
}

fn in_wind(mut flier: Flier) -> Flier {
    flier.wind = [13.0, -9.0];
    flier
}

fn select(flight: &mut Flight<'_>, ft: f64) {
    flight.send(Command::Select(Select::Altitude(ft)));
}

fn turn_bug(flight: &mut Flight<'_>, clicks: i32) {
    flight.send(Command::Select(Select::TurnHeading(clicks)));
}

fn is(mode: Vertical) -> impl Fn(&Flier) -> bool {
    move |flier| flier.suite.afcs.vertical == mode
}

fn headings(flight: &mut Flight<'_>) {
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

fn altitudes(flight: &mut Flight<'_>) {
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

fn speeds(flight: &mut Flight<'_>) {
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

fn go_around(flight: &mut Flight<'_>) {
    select(flight, 2_500.0);
    flight.press(&[TakeoffGoAround]);
    flight.flier.thrust += 2.0;
    flight.fly(20);
    flight.press(&[Nav, Airspeed]);
    flight.fly(500);
}

fn localizer(flight: &mut Flight<'_>) {
    flight.press(&[Approach]);
    flight.fly_until(1_800, is(Vertical::Glideslope));
    flight.flier.thrust -= 1.0;
    flight.fly_until(600, low);
    go_around(flight);
}

fn glidepath(flight: &mut Flight<'_>) {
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
fn by_own_plan(flight: &mut Flight<'_>) {
    flight.press(&[Autopilot, Altitude, Nav, VerticalNav]);
    flight.fly_until(1_500, is(Vertical::Profile));
    flight.press(&[Heading]);
    flight.fly(60);
    flight.press(&[Nav]);
    flight.fly_until(1_500, is(Vertical::Altitude));
    flight.fly(20);
}

fn both(flight: &mut Flight<'_>) {
    flight.press(&[Autopilot, Altitude, Nav, VerticalNav, Approach]);
    flight.fly_until(1_500, is(Vertical::Profile));
    flight.fly_until(1_500, is(Vertical::Glidepath));
    select(flight, 5_000.0);
    flight.flier.thrust -= 1.0;
    flight.fly(60);
    flight.flier.gps = false;
    flight.fly(20);
}

fn descents(flight: &mut Flight<'_>) {
    flight.fly_until(1_200, is(Vertical::Profile));
    flight.fly(20);
    flight.press(&[VerticalSpeed, Wheel(6)]);
    flight.fly(30);
    flight.press(&[Wheel(-14)]);
    flight.fly_until(300, is(Vertical::Profile));
    flight.fly(10);
    flight.flier.altitude_ft += 200.0;
    flight.fly(20);
    flight.press(&[Altitude, VerticalNav, VerticalNav]);
    flight.fly_until(600, is(Vertical::ProfileCapture));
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

fn radial(flight: &mut Flight<'_>) {
    flight.press(&[Autopilot, Altitude, Nav]);
    flight.flier.heading_true -= 60.0;
    // Over the station and away from it.
    flight.fly(1_100);
    tune(&mut flight.flier, 113_000);
    flight.fly(12);
}

fn receiver(flight: &mut Flight<'_>) {
    flight.press(&[Autopilot, Altitude, Nav, Approach]);
    flight.fly(150);
    flight.flier.heading_true += 20.0;
    flight.fly(100);
    flight.flier.fault = |sensed| sensed.nav = [None, None];
    flight.fly(12);
}

/// Meets the course on a heading that leads away from the runway.
fn back_course(flight: &mut Flight<'_>) {
    flight.press(&[Autopilot, Altitude, Nav]);
    flight.fly_until(400, |flier| flier.suite.afcs.lateral == Lateral::BackCourse);
    flight.fly(90);
    flight.flier.fault = |sensed| sensed.nav = [None, None];
    flight.fly(12);
}

fn by_hand(flight: &mut Flight<'_>) {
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
    flight.press(&[Disconnect, Protection]);
    flight.fly(3);
    flight.press(&[Protection]);
    flight.fly(3);
    flight.flier.servos.disconnect_held = true;
    flight.fly(6);
    flight.flier.servos.disconnect_held = false;
    flight.fly(1);
    flight.press(&[Protection]);
    // Down toward the ground.
    for height_ft in [450.0, 260.0, 180.0, 450.0, 520.0] {
        flight.flier.altitude_ft = FIELD_FT + height_ft;
        flight.fly(1);
    }
}

fn losses(flight: &mut Flight<'_>) {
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
            [Autopilot, Nav, Airspeed],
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
    flier.suite.aircraft.autopilot.fit.yaw_damper = true;
    flier.uptime_s = 0.0;
    flier.altitude_ft = FIELD_FT;
    flier.fault = |sensed| sensed.on_ground = true;
    flier.hands = Some([0.0, 0.0]);
    flier.fly(STEP_S);
    flier
}

fn from_the_ground(flight: &mut Flight<'_>) {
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

fn without_the_engine(flight: &mut Flight<'_>) {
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
