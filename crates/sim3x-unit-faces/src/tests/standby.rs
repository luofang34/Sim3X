//! The screen of the standby display.

use sim_glass::{Point, Rect, Rgba8, Theme, UnitFrame, pt};
use sim3x_standby::{
    Air, Attitude, Ground, Heading, Inputs, Memory, Reference, Setup, Speeds, StandbyDisplay, View,
};

use super::faces;
use super::ink::{Ink, Shape, Word, lies_in};
use crate::{STANDBY, UnitFaces};

mod hands;
mod states;

/// The middle of the attitude and of every scale beside it.
const CENTRE: Point = pt(320.0, 240.0);
/// The pointers of the airspeed and of the altitude.
const AIRSPEED: Rect = Rect::new(8.0, 212.0, 100.0, 56.0);
const ALTITUDE: Rect = Rect::new(491.0, 212.0, 134.0, 56.0);

/// An aircraft that has these speeds.
fn setup() -> Setup {
    let mut setup = Setup {
        speeds: Some(Speeds {
            stall_flaps_kt: 40.0,
            stall_clean_kt: 48.0,
            full_flaps_kt: 85.0,
            rough_air_kt: 129.0,
            never_exceed_kt: 163.0,
        }),
        hears_navigator: true,
        ..Setup::default()
    };
    let known = [('X', 62.0), ('G', 68.0), ('Y', 74.0)];
    for (place, (letter, kt)) in setup.references.iter_mut().zip(known) {
        *place = Some(Reference { letter, kt });
    }
    setup
}

/// What reaches it in level flight.
fn level() -> Inputs {
    Inputs {
        is_fed: true,
        attitude: Some(Attitude::default()),
        heading: Some(Heading {
            deg: 78.0,
            is_doubtful: false,
        }),
        air: Some(Air {
            ias_kt: 108.0,
            pressure_alt_ft: 2_620.0,
            vertical_fpm: 0.0,
        }),
        ground: Some(Ground {
            speed_kt: 121.0,
            track_deg: 81.0,
        }),
        ..Inputs::default()
    }
}

/// A unit that has been on for long with these inputs.
fn unit(inputs: &Inputs) -> StandbyDisplay {
    let mut unit = StandbyDisplay::new(setup(), Memory::default());
    unit.step(inputs, 0.1);
    unit
}

/// What stands on the screen of a unit in level flight, but for what `change` does.
fn view(change: impl FnOnce(&mut Inputs)) -> View {
    let mut inputs = level();
    change(&mut inputs);
    unit(&inputs).view().unwrap()
}

fn ink(view: &View) -> Ink {
    Ink::of(&faces().standby(view).unwrap())
}

fn seen(change: impl FnOnce(&mut Inputs)) -> Ink {
    ink(&view(change))
}

/// The view while it finds its level, this long after the bus has come.
fn aligning(for_s: f64) -> View {
    let mut unit = StandbyDisplay::new(setup(), Memory::default());
    unit.step(&Inputs::default(), 0.1);
    for _ in 0..(for_s * 10.0) as u32 {
        unit.step(&level(), 0.1);
    }
    unit.view().unwrap()
}

fn attitude(pitch_deg: f64, roll_deg: f64) -> impl Fn(&mut Inputs) {
    move |inputs| {
        inputs.attitude = Some(Attitude {
            pitch_deg,
            roll_deg,
            ..Attitude::default()
        });
    }
}

/// The view while it lives on its battery, this long.
fn on_battery(for_s: f64, charge: f64) -> View {
    let memory = Memory {
        charge,
        ..Memory::default()
    };
    let mut unit = StandbyDisplay::new(setup(), memory);
    unit.step(&level(), 0.1);
    let alone = Inputs {
        is_fed: false,
        ..level()
    };
    unit.step(&alone, for_s);
    unit.view().unwrap()
}

/// The pictures of the album.
pub(super) fn shots(faces: &mut UnitFaces) -> Vec<(&'static str, UnitFrame)> {
    let banked = |inputs: &mut Inputs| {
        inputs.attitude = Some(Attitude {
            pitch_deg: 4.0,
            roll_deg: 20.0,
            turn_rate_dps: 2.5,
            lateral_g: 0.03,
        });
        inputs.air = Some(Air {
            ias_kt: 78.6,
            pressure_alt_ft: 11_987.0,
            vertical_fpm: 620.0,
        });
    };
    let faster = |ias_kt: f64, trend_kt: f64| {
        let mut view = view(|_| {});
        if let Some(air) = &mut view.air {
            (air.ias_kt, air.trend_kt) = (ias_kt, trend_kt);
        }
        view
    };
    let nothing = |inputs: &mut Inputs| {
        *inputs = Inputs {
            is_fed: true,
            ..Inputs::default()
        }
    };
    let parked = |inputs: &mut Inputs| {
        inputs.air = Some(Air {
            pressure_alt_ft: -40.0,
            ..Air::default()
        });
    };
    [
        ("standby", view(|_| {})),
        ("standby_banked", view(banked)),
        ("standby_steep", view(attitude(-28.0, -65.0))),
        ("standby_parked", view(parked)),
        ("standby_too_fast", faster(166.0, 3.0)),
        ("standby_soon_too_fast", faster(158.0, 9.0)),
        ("standby_on_battery", on_battery(30.0, 1.0)),
        ("standby_battery_low", on_battery(70.0, 0.15)),
        ("standby_levelling", aligning(5.0)),
        ("standby_settling", aligning(33.0)),
        ("standby_no_attitude", view(|it| it.attitude = None)),
        ("standby_no_air", view(|it| it.air = None)),
        ("standby_by_track", view(|it| it.heading = None)),
        ("standby_nothing", view(nothing)),
    ]
    .into_iter()
    .chain(hands::shots())
    .map(|(name, view)| (name, faces.standby(&view).unwrap()))
    .collect()
}

/// The words whose middles are in `part`, from left to right.
fn read(ink: &Ink, part: Rect) -> String {
    let inside = |word: &&Word| part.contains(word.over.centre());
    let mut words: Vec<_> = ink.words.iter().filter(inside).collect();
    words.sort_by(|one, other| one.over.x.total_cmp(&other.over.x));
    words.iter().map(|word| &*word.text).collect()
}

/// The figures that stand at rest in a pointer.
fn at_rest(ink: &Ink, pointer: Rect) -> String {
    let line = Rect::new(pointer.x, CENTRE.y - 1.0, pointer.w, 2.0);
    let behind = |word: &&Word| {
        let ground = ink.fills.iter().rev();
        let mut ground = ground.filter(|fill| fill.nth > word.nth && fill.colour.a == u8::MAX);
        !ground.any(|fill| lies_in(word.over, fill.over))
    };
    let mut words: Vec<_> = ink.words.iter().filter(behind).collect();
    words.retain(|word| line.contains(word.over.centre()));
    words.sort_by(|one, other| one.over.x.total_cmp(&other.over.x));
    words.iter().map(|word| &*word.text).collect()
}

/// The filled shapes of this colour whose middles are in `part`.
fn filled(ink: &Ink, colour: Rgba8, part: Rect) -> Vec<&Shape> {
    let of = |fill: &&Shape| fill.colour == colour && part.contains(fill.over.centre());
    ink.fills.iter().filter(of).collect()
}

/// The middles of the two figures of the pitch `deg` above (or below) the horizon: left and right.
fn pitch_figures(ink: &Ink, above: bool) -> [Point; 2] {
    let between = Rect::new(132.0, 48.0, 336.0, 430.0);
    let of = |word: &&Word| word.text == "10" && between.contains(word.over.centre());
    let mut found: Vec<_> = ink.words.iter().filter(of).collect();
    found.sort_by(|one, other| one.over.centre().y.total_cmp(&other.over.centre().y));
    assert_eq!(found.len(), 4, "{found:?}");
    let two = if above { &found[..2] } else { &found[2..] };
    let mut two = [two[0].over.centre(), two[1].over.centre()];
    two.sort_by(|one, other| one.x.total_cmp(&other.x));
    two
}

/// Figures 2-22 and 1-2: speed at the left, altitude at the right, heading above.
#[test]
fn each_instrument_stands_in_its_place() {
    let frame = faces().standby(&view(|_| {})).unwrap();
    assert_eq!(frame.size, STANDBY);
    let ink = Ink::of(&frame);
    assert_eq!(at_rest(&ink, AIRSPEED), "108");
    assert_eq!(at_rest(&ink, ALTITUDE), "2620");
    let middle = |text: &str| ink.word(text).over.centre();
    assert!((middle("078").x - CENTRE.x).abs() < 5.0);
    assert!(ink.word("078").over.bottom() < 40.0);
    let foot = |x: f32| Rect::new(x, 438.0, 132.0, 40.0);
    let values = |part: Rect| read(&ink, part).replace(['K', 'T', 'I', 'N'], "");
    assert_eq!(values(foot(0.0)), "GS121");
    assert_eq!(values(foot(490.0)), "29.92");
    assert!(!ink.says("ALIGNING"));
}

/// Fig. 2-25: in a bank to the right the horizon rises at the right, and the arc goes with it while
/// its pointer stands still.
#[test]
fn a_bank_turns_the_horizon_the_other_way() {
    let [left, right] = pitch_figures(&seen(attitude(0.0, 0.0)), true);
    assert!((left.y - right.y).abs() < 0.1 && left.y < CENTRE.y);
    let [left, right] = pitch_figures(&seen(attitude(0.0, 20.0)), true);
    assert!(left.y > right.y + 40.0, "{left:?} {right:?}");
    // The mark of ten degrees up leans to the left.
    assert!((left.x + right.x) / 2.0 < CENTRE.x - 20.0);
    let [left, right] = pitch_figures(&seen(attitude(0.0, -20.0)), true);
    assert!(left.y < right.y - 40.0);

    let tips = |roll_deg: f64| {
        let ink = seen(attitude(0.0, roll_deg));
        let arc = Rect::new(150.0, 48.0, 340.0, 60.0);
        let triangles = filled(&ink, Theme::WHITE, arc).into_iter();
        let mut triangles = triangles.filter(|it| it.over.w > 20.0 && it.over.h > 18.0);
        [(); 2].map(|()| triangles.next().unwrap().over.centre())
    };
    let [zero, pointer] = tips(0.0);
    assert!((zero.x - CENTRE.x).abs() < 0.1 && zero.y < pointer.y);
    let [turned, still] = tips(20.0);
    assert!(turned.x < CENTRE.x - 50.0);
    assert_eq!(still, pointer);
}

#[test]
fn the_horizon_falls_when_the_nose_rises() {
    let up = pitch_figures(&seen(attitude(5.0, 0.0)), true)[0].y;
    let down = pitch_figures(&seen(attitude(5.0, 0.0)), false)[0].y;
    assert!((up - (CENTRE.y - 37.0)).abs() < 0.5, "{up}");
    assert!((down - (CENTRE.y + 111.0)).abs() < 0.5, "{down}");
}

/// Sec. 2.1.4: in a turn at three degrees a second the bar ends at the mark. The ball falls to the
/// side away from the pull.
#[test]
fn the_turn_and_the_ball_go_to_their_sides() {
    let foot = Rect::new(132.0, 460.0, 336.0, 18.0);
    let turning = |turn_rate_dps: f64, lateral_g: f64| {
        seen(|inputs| {
            inputs.attitude = Some(Attitude {
                turn_rate_dps,
                lateral_g,
                ..Attitude::default()
            });
        })
    };
    let bar = |rate: f64| filled(&turning(rate, 0.0), Theme::MAGENTA, foot)[0].over;
    assert_eq!([bar(3.0).x, bar(3.0).right()], [CENTRE.x, CENTRE.x + 84.0]);
    assert_eq!(
        [bar(-3.0).x, bar(-3.0).right()],
        [CENTRE.x - 84.0, CENTRE.x]
    );
    assert!(filled(&turning(0.0, 0.0), Theme::MAGENTA, foot).is_empty());

    let row = Rect::new(200.0, 420.0, 240.0, 22.0);
    let ball = |pull: f64| {
        let ink = turning(0.0, pull);
        let round = filled(&ink, Theme::WHITE, row).into_iter();
        let mut round = round.filter(|it| (it.over.w - it.over.h).abs() < 0.1);
        round.next().unwrap().over.centre().x
    };
    assert_eq!(ball(0.0), CENTRE.x);
    assert!(ball(0.05) < CENTRE.x - 10.0 && ball(-0.05) > CENTRE.x + 10.0);
}

/// Sec. 2.1.1: the colours by the speeds of the aircraft, the pointer red from the never exceed speed
/// on, and its figures yellow when the trend goes beyond.
#[test]
fn the_airspeed_has_the_colours_of_its_ranges() {
    let at = |ias_kt: f64, trend_kt: f64| {
        let mut view = view(|_| {});
        if let Some(air) = &mut view.air {
            (air.ias_kt, air.trend_kt) = (ias_kt, trend_kt);
        }
        ink(&view)
    };
    let strip = Rect::new(118.0, 0.0, 14.0, 438.0);
    let y = |shown: f32, kt: f32| CENTRE.y - (kt - shown) * 8.0;
    let ink = at(70.0, 0.0);
    let green = filled(&ink, Theme::GREEN, strip);
    assert_eq!(green[0].over.bottom(), 416.0, "from 48 knots");
    assert_eq!(green[0].over.right(), 126.0, "beside the white");
    assert_eq!(green[1].over.bottom(), y(70.0, 85.0));
    let red = filled(&ink, Theme::RED, strip);
    assert!(red.is_empty(), "it is not in view");
    let ink = at(140.0, 0.0);
    let yellow = filled(&ink, Theme::YELLOW, strip)[0].over;
    assert_eq!(
        [yellow.y, yellow.bottom()],
        [y(140.0, 163.0), y(140.0, 129.0)]
    );
    assert_eq!(filled(&ink, Theme::RED, strip)[0].over.bottom(), yellow.y);

    let pointer = |ink: &Ink| {
        let grounds = ink.fills.iter();
        let mut grounds = grounds.filter(|fill| fill.over.w > 110.0 && fill.over.h > 110.0);
        grounds
            .rfind(|fill| fill.over.x > 5.0 && fill.over.x < 12.0)
            .unwrap()
            .colour
    };
    let figure = |ink: &Ink| {
        let of = |word: &&Word| word.text == "1" && AIRSPEED.contains(word.over.centre());
        ink.words.iter().rfind(of).unwrap().colour
    };
    for (ias_kt, trend_kt, ground, colour) in [
        (158.0, 0.0, Theme::BLACK, Theme::WHITE),
        (158.0, 6.0, Theme::BLACK, Theme::YELLOW),
        (163.0, 0.0, Theme::RED, Theme::WHITE),
    ] {
        let ink = at(ias_kt, trend_kt);
        assert_eq!((pointer(&ink), figure(&ink)), (ground, colour), "{ias_kt}");
    }
}

/// Sec. 2.1.1.1: each reference beside its speed, and all at the foot of the tape without one.
#[test]
fn the_references_stand_at_their_speeds_or_at_the_foot() {
    let ink = seen(|it| it.air.as_mut().unwrap().ias_kt = 70.0);
    for (letter, kt) in [("X", 62.0), ("G", 68.0), ("Y", 74.0)] {
        let flag = ink.word(letter).over;
        assert_eq!(flag.centre().y, CENTRE.y - (kt - 70.0) * 8.0);
        assert!(flag.x > 132.0 && ink.word(letter).colour == Theme::CYAN);
    }
    let ink = seen(|it| it.air.as_mut().unwrap().ias_kt = 5.0);
    assert_eq!(at_rest(&ink, AIRSPEED), "---");
    let y = |text: &str| ink.word(text).over.centre().y;
    for (letter, value) in [("X", "62"), ("G", "68"), ("Y", "74")] {
        assert_eq!(y(letter), y(value));
        assert!(ink.word(letter).over.right() < 132.0);
    }
    assert!(y("Y") < y("G") && y("G") < y("X") && y("Y") > 300.0);
}

/// Sec. 2.1.3: the figures of the tens roll, and the arrow of the vertical speed stands at its scale.
#[test]
fn the_altitude_rolls_and_the_arrow_shows_how_fast() {
    let at = |feet: f64, fpm: f64| {
        seen(|inputs| {
            inputs.air = Some(Air {
                pressure_alt_ft: feet,
                vertical_fpm: fpm,
                ..Air::default()
            });
        })
    };
    for (feet, reads) in [
        (0.0, "00"),
        (80.0, "80"),
        (12_340.0, "12340"),
        (-20.0, "-20"),
        (-120.0, "-120"),
    ] {
        assert_eq!(at_rest(&at(feet, 0.0), ALTITUDE), reads);
    }
    let window = Rect::new(572.0, 191.0, 53.0, 98.0);
    let middle = |ink: &Ink, text: &str| {
        let of = |word: &&Word| word.text == text && window.contains(word.over.centre());
        ink.words.iter().find(of).unwrap().over.centre().y
    };
    let ink = at(2_630.0, 0.0);
    assert!(middle(&ink, "40") < CENTRE.y && middle(&ink, "20") > CENTRE.y);
    // More than its wheels can show is no number at all.
    assert_eq!(at_rest(&at(250_050.0, 0.0), ALTITUDE), "-----");

    let edge = Rect::new(625.0, 0.0, 15.0, 438.0);
    let arrow = |fpm: f64| {
        let ink = at(2_600.0, fpm);
        let white = filled(&ink, Theme::WHITE, edge);
        white.last().unwrap().over.centre().y
    };
    assert_eq!(arrow(0.0), CENTRE.y);
    let five = |above: bool| {
        let ink = at(2_600.0, 0.0);
        let of = |word: &&Word| word.text == "5" && (word.over.y < CENTRE.y) == above;
        ink.words.iter().find(of).unwrap().over.centre().y
    };
    assert_eq!(arrow(500.0), five(true));
    assert_eq!(arrow(-500.0), five(false));
    assert_eq!(arrow(9_000.0), arrow(1_300.0), "it stays at the end");
}

/// Sec. 2.1.5: the heading, or the track where there is no magnetometer.
#[test]
fn the_strip_goes_by_the_heading_or_else_by_the_track() {
    let ink = seen(|_| {});
    assert_eq!(ink.word("078").colour, Theme::WHITE);
    let y = Rect::new(132.0, 30.0, 336.0, 20.0);
    let track = filled(&ink, Theme::MAGENTA, y)[0].over.centre().x;
    assert_eq!(track, CENTRE.x + 30.0);
    let of = |deg: f64, is_doubtful: bool| {
        seen(move |it| it.heading = Some(Heading { deg, is_doubtful }))
    };
    assert_eq!(of(78.0, true).word("078").colour, Theme::YELLOW);
    let north = of(0.2, false);
    assert!(north.words.iter().filter(|word| word.text == "360").count() == 2);
    assert!(north.word("350").over.x < CENTRE.x && north.word("010").over.x > CENTRE.x);

    let ink = seen(|it| it.heading = None);
    assert!((ink.word("081").over.centre().x - CENTRE.x).abs() < 5.0);
    assert!(filled(&ink, Theme::MAGENTA, y).is_empty());
    let ink = seen(|it| (it.heading, it.ground) = (None, None));
    assert!(ink.says("HEADING FAIL"));
}
