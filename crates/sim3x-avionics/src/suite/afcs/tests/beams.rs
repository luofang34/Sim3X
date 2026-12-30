//! Localizers whose published course is not quite where they lead: the variation of the day
//! they were surveyed is another one than today's.

use alloc::vec::Vec;

use super::table::{at_localizer, choose, press, select_altitude, tune};
use super::*;
use crate::demo::antenna;
use crate::earth::AlongAcross;
use crate::sensed::{NavGuidance, Sensed};

/// Changes what the sensors give.
type Fault = fn(&mut Sensed);

/// What the published course differs by from the line it stands for, degrees.
const PUBLISHED: [(&str, Fault); 3] = [
    ("where it leads", |_| {}),
    ("to the right", |sensed| publish(sensed, 2.2)),
    ("to the left", |sensed| publish(sensed, -2.2)),
];
/// Wind toward the north and the east, knots.
const WINDS: [[f64; 2]; 3] = [[0.0, 0.0], [15.5, 0.0], [-15.5, 0.0]];
const METRES_PER_NM: f64 = 1_852.0;

fn publish(sensed: &mut Sensed, off_deg: f64) {
    for signal in sensed.nav.iter_mut().flatten() {
        if let NavGuidance::Localizer { course_deg, .. } = &mut signal.guidance {
            *course_deg += off_deg;
        }
    }
}

/// Where the aircraft is on the line out from the antenna.
fn place(flier: &Flier) -> AlongAcross {
    flier.at.about(antenna(), 270.0)
}

/// Every wind with every published course.
fn conditions() -> impl Iterator<Item = (&'static str, [f64; 2], Fault)> {
    WINDS.into_iter().flat_map(|wind| {
        PUBLISHED
            .into_iter()
            .map(move |(told, fault)| (told, wind, fault))
    })
}

#[test]
fn a_localizer_is_followed_on_its_line_and_not_on_the_course_published_for_it() {
    for (told, wind, fault) in conditions() {
        for (mode, out_nm, heading) in [
            (Lateral::Localizer, 12.0, 90.0),
            (Lateral::BackCourse, 0.3, 270.0),
        ] {
            let mut flier = at_localizer(270.0, out_nm, heading);
            flier.wind = wind;
            flier.fault = fault;
            press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Altitude]);
            press(&mut flier, &[AfcsKey::Navigation]);
            flier.fly(120.0);
            let told = std::format!("{mode:?} {told} {wind:?}");
            for _ in 0..180 {
                flier.fly(1.0);
                let place = place(&flier);
                if place.along_nm < 0.3 {
                    break;
                }
                assert_eq!(flier.suite.afcs.lateral(), Some(mode), "{told}");
                let off_m = place.across_nm.abs() * METRES_PER_NM;
                assert!(off_m < 10.0, "{told}: {off_m} m at {} nm", place.along_nm);
            }
        }
    }
}

/// The farthest the aircraft goes beyond the localizer it meets at `angle_deg` from the north
/// or the south, metres.
fn beyond(from_north: bool, angle_deg: f64, wind: [f64; 2], fault: Fault) -> f64 {
    let (side_deg, sign) = if from_north {
        (0.0, 1.0)
    } else {
        (180.0, -1.0)
    };
    let mut flier = Flier::at(270.0, 9.0, 90.0 + sign * angle_deg);
    flier.at = flier.at.moved(side_deg, 2.5);
    // Five milliseconds each: in larger ones the aircraft rolls too quickly, which hides a part
    // of the way beyond.
    flier.parts = 10;
    flier.altitude_ft = 2_000.0;
    flier.wind = wind;
    flier.fault = fault;
    select_altitude(&mut flier, 5_000.0);
    tune(&mut flier, LOCALIZER_KHZ);
    choose(&mut flier, NavSource::Vloc(0));
    flier.fly(1.0);
    press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Altitude]);
    press(&mut flier, &[AfcsKey::Navigation]);
    assert!(flier.fly_until(400.0, |f| f.suite.afcs.lateral()
        == Some(Lateral::Localizer)));
    let mut most_nm = 0.0_f64;
    for _ in 0..400 {
        flier.fly(1.0);
        let place = place(&flier);
        if place.along_nm < 0.3 {
            break;
        }
        most_nm = most_nm.max(-sign * place.across_nm);
    }
    most_nm * METRES_PER_NM
}

#[test]
fn a_localizer_is_met_without_going_far_beyond_it() {
    let mut far = Vec::new();
    for (told, wind, fault) in conditions() {
        for (angle_deg, most_m) in [(30.0, 50.0), (45.0, 80.0), (90.0, 60.0)] {
            for from_north in [true, false] {
                let beyond_m = beyond(from_north, angle_deg, wind, fault);
                if beyond_m >= most_m {
                    far.push(std::format!(
                        "{told} {wind:?} at {angle_deg}: {beyond_m:.2} m of {most_m}"
                    ));
                }
            }
        }
    }
    assert!(far.is_empty(), "{far:#?}");
}

#[test]
fn an_aircraft_blown_far_beside_a_localizer_comes_back_to_it() {
    for (told, wind, fault) in conditions() {
        for aside_nm in [1.0, 2.0] {
            let mut flier = at_localizer(270.0, 24.0, 90.0);
            flier.wind = wind;
            flier.fault = fault;
            press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Altitude]);
            press(&mut flier, &[AfcsKey::Navigation]);
            flier.fly(5.0);
            flier.at = flier.at.moved(0.0, aside_nm);
            let mut most_nm = 0.0_f64;
            for _ in 0..180 {
                flier.fly(1.0);
                most_nm = most_nm.max(-place(&flier).across_nm);
            }
            let off_m = place(&flier).across_nm.abs() * METRES_PER_NM;
            let beyond_m = most_nm * METRES_PER_NM;
            let told = std::format!("{told} {wind:?} {aside_nm}");
            assert!(
                off_m < 20.0 && beyond_m < 10.0,
                "{told}: {off_m} {beyond_m}"
            );
        }
    }
}

/// Banks and the distance to the antenna, on the way to it in a wind that swells every twenty
/// seconds, with distance measuring as `fault` has it.
fn banks(steady_kt: f64, fault: Fault) -> [f64; 2] {
    let mut flier = at_localizer(270.0, 9.0, 90.0);
    flier.fault = fault;
    press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Altitude]);
    press(&mut flier, &[AfcsKey::Navigation]);
    let mut steepest = [0.0_f64; 2];
    for fifth in 0..2_500 {
        let place = place(&flier);
        if place.along_nm < 0.02 {
            break;
        }
        let phase = f64::from(fifth) / 100.0 * core::f64::consts::TAU;
        flier.wind[0] = steady_kt + 7.8 * libm::sin(phase);
        flier.fly(0.2);
        if fifth > 300 {
            let bank = &mut steepest[usize::from(place.along_nm < 0.3)];
            *bank = bank.max(flier.roll_deg.abs());
        }
    }
    steepest
}

#[test]
fn the_bank_stays_small_up_to_the_antenna_though_its_distance_is_not_exact() {
    fn measured(sensed: &mut Sensed, off_nm: f64) {
        publish(sensed, 2.2);
        let here = sensed.gps.unwrap().at;
        let nm = (here.distance_nm(antenna()) + off_nm).max(0.1);
        sensed.nav[0].as_mut().unwrap().dme_nm = Some(nm);
    }
    let measuring: [(&str, Fault, f64); 3] = [
        ("by satellite", |_| {}, 0.0),
        ("too short", |sensed| measured(sensed, -0.2), 1.0),
        ("too long", |sensed| measured(sensed, 0.2), 2.5),
    ];
    for (told, fault, more_deg) in measuring {
        for steady_kt in [0.0, 15.5, -15.5] {
            let [approach, near] = banks(steady_kt, fault);
            let told = std::format!("{told}, wind {steady_kt}: {approach} and {near}");
            assert!(approach < 6.5 && near < approach + more_deg, "{told}");
        }
    }
}

#[test]
fn what_a_localizer_was_trimmed_by_is_forgotten_with_it() {
    let astray: Fault = |sensed| {
        if let Some(fix) = &mut sensed.gps {
            fix.track_deg += 2.2;
        }
    };
    type Break = (&'static str, f64, fn(&mut Flier));
    // A degree of course is worth 1.2 degrees of bank.
    let breaks: [Break; 4] = [
        ("another mode", 0.5, |flier| {
            press(flier, &[AfcsKey::Heading]);
            flier.fly(0.1);
            press(flier, &[AfcsKey::Navigation]);
        }),
        ("no director", 0.5, |flier| {
            press(flier, &[AfcsKey::Autopilot, AfcsKey::Director]);
            flier.fly(0.1);
            press(flier, &[AfcsKey::Autopilot, AfcsKey::Navigation]);
        }),
        ("no signal", 0.5, |flier| {
            flier.fault = |sensed| sensed.nav = [None, None];
            flier.fly(0.1);
            flier.fault = |_| {};
            flier.fly(0.1);
            press(flier, &[AfcsKey::Navigation]);
        }),
        ("another course", 1.5, |flier| {
            flier.fault = |sensed| publish(sensed, 1.0);
        }),
    ];
    for (told, most_deg, happens) in breaks {
        let mut flier = at_localizer(270.0, 12.0, 90.0);
        flier.fault = astray;
        press(&mut flier, &[AfcsKey::Autopilot, AfcsKey::Altitude]);
        press(&mut flier, &[AfcsKey::Navigation]);
        flier.fly(200.0);
        flier.fault = |_| {};
        happens(&mut flier);
        let mut steepest_deg = 0.0_f64;
        for _ in 0..20 {
            flier.fly(0.2);
            steepest_deg = steepest_deg.max(flier.roll_deg.abs());
        }
        assert_eq!(
            flier.suite.afcs.lateral(),
            Some(Lateral::Localizer),
            "{told}"
        );
        assert!(steepest_deg < most_deg, "{told}: {steepest_deg}");
    }
}
