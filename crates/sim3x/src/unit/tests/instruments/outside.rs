//! The view through the windscreen: ground, airports, towers, traffic and the way ahead.

use sim_glass::{FaceId, Faces, MapContent, Rect, Rgba8, Theme, UnitFrame, pt};

use sim3x_avionics::demo::FIELD;
use sim3x_avionics::sensed::{Sensed, Traffic};
use sim3x_avionics::suite::alerts::AlertLevel;
use sim3x_avionics::suite::hazards::HazardKind;

use super::super::album::instruments::{approaching, busy_sky, masts, ridge};
use super::super::ink::Ink;
use super::super::painted::{Mark, Shape};
use super::{Crew, follow_localizer, full, hold_attitude, layout, set_up};

/// The faint colour of the net over the ground.
pub(super) const NET: Rgba8 = Rgba8::rgba(10, 14, 10, 90);
/// The board of an airport's sign.
pub(super) const BOARD: Rgba8 = Rgba8::rgb(0, 98, 176);

pub(super) fn view() -> Rect {
    layout().area
}

/// Quadrilaterals drawn in `colour` in the view: the gates of the way ahead.
fn gates(crew: &Crew, colour: Rgba8) -> Vec<Mark> {
    let mut found = crew.painted_in(view(), colour);
    found.retain(|mark| mark.shape == Shape::Outline && mark.at.len() == 4);
    found
}

#[test]
fn a_net_lies_over_the_ground_with_synthetic_vision() {
    let mut crew = full().over_ground();
    assert!(crew.painted_in(view(), NET).len() > 10);
    // Its knots stand on whole arc minutes whichever way the aircraft moves.
    set_up(&mut crew, |pfd| pfd.synthetic_vision = false);
    assert!(crew.painted_in(view(), NET).is_empty());
}

/// What the sensors no longer give.
type Fault = fn(&mut Sensed);

/// The host is asked for the ground ahead.
pub(super) fn asks_for_terrain(frame: &UnitFrame) -> bool {
    let mut maps = frame.sheets.iter().flat_map(|sheet| &sheet.maps);
    maps.any(|map| matches!(map.content, MapContent::Conformal(_)))
}

#[test]
fn the_synthetic_view_gives_way_to_blue_over_brown_without_what_it_needs() {
    let halves = |crew: &Crew| {
        // The bands of the sky and of the ground reach far beyond the view.
        let painted = crew.painted();
        [Theme::SKY_LOW, Theme::GROUND_FAR]
            .map(|colour| painted.iter().any(|mark| mark.colour == colour))
    };
    let lost: [(&str, Fault); 3] = [
        ("heading", |sensed| {
            sensed.attitude.as_mut().unwrap().heading_deg = None;
        }),
        ("position", |sensed| sensed.gps = None),
        ("terrain", |sensed| sensed.terrain_failed = true),
    ];
    let mut crew = full().over_ground();
    crew.pass(0.5);
    assert!(asks_for_terrain(crew.frame()));
    for (what, fault) in lost {
        crew.flier.fault = fault;
        crew.pass(3.0);
        assert!(!asks_for_terrain(crew.frame()), "without {what}");
        assert!(crew.painted_in(view(), NET).is_empty(), "without {what}");
        assert_eq!(halves(&crew), [true, true], "without {what}");
        crew.flier.fault = |_| {};
        crew.pass(3.0);
        assert!(asks_for_terrain(crew.frame()), "with {what} again");
    }
    crew.flier.fault = |sensed| sensed.attitude = None;
    crew.pass(0.5);
    assert!(!asks_for_terrain(crew.frame()));
    assert_eq!(
        halves(&crew),
        [false, false],
        "nothing tells which way is up"
    );
}

#[test]
fn the_sign_of_an_airport_comes_is_named_and_goes() {
    let seen = |nm: f64| {
        let crew = approaching("R09", nm, 0.0, 2_000.0);
        let boards = crew.painted_in(view(), BOARD).len();
        (boards > 0, !crew.words("KTST").is_empty())
    };
    for (nm, sign, name) in [
        (15.3, false, false),
        (14.7, true, false),
        (8.3, true, false),
        (7.7, true, true),
        (4.8, true, true),
        (4.2, false, false),
    ] {
        assert_eq!(seen(nm), (sign, name), "{nm}");
    }
}

/// Page 259: the box is the edge of the runway itself, and the number stands upright on the
/// near end of it, nearly as wide.
#[test]
fn the_runway_of_the_approach_stands_in_a_box_and_bears_its_number() {
    let boxes = |crew: &Crew| {
        let mut marks = crew.painted_in(view(), Theme::WHITE);
        marks.retain(|mark| mark.shape == Shape::Outline && mark.at.len() > 20);
        marks
    };
    for (nm, high) in [(1.5, 420.0), (0.7, 180.0)] {
        let crew = approaching("R09", nm, 0.0, high);
        let [edge] = <[Mark; 1]>::try_from(boxes(&crew)).unwrap();
        let foot = edge.at.iter().map(|at| at.y).fold(f32::MIN, f32::max);
        let near = edge.at.iter().filter(|at| at.y > foot - 0.5);
        let (left, right) = near.fold((f32::MAX, f32::MIN), |(left, right), at| {
            (left.min(at.x), right.max(at.x))
        });
        let ink = Ink::of(crew.frame());
        let number = ink.words.iter().find(|word| word.text == "09").unwrap();
        let middle = pt((left + right) / 2.0, foot - number.size / 2.0 - 1.5);
        assert!(
            (number.at.x - middle.x).abs() < 0.5,
            "{number:?} on {edge:?}"
        );
        assert!(
            (number.at.y - middle.y).abs() < 0.5,
            "{number:?} on {edge:?}"
        );
        let letters = Faces::load().unwrap();
        let wide = letters.width(FaceId::Bold, number.size, "09").unwrap() / (right - left);
        assert!((wide - 0.87).abs() < 0.02, "{wide} at {nm} NM");
    }
    let mut crew = approaching("R09", 8.0, 0.0, 2_000.0);
    assert!(crew.words("09").is_empty(), "too far to be read");
    // No approach leads to it.
    crew = full().over_ground();
    crew.flier.at = sim3x_avionics::demo::FIELD.moved(270.0, 2.0);
    crew.flier.heading_true = 90.0;
    crew.flier.altitude_ft = 700.0;
    crew.pass(0.5);
    assert_eq!(boxes(&crew).len(), 1);
}

#[test]
fn a_runway_far_off_the_heading_is_gray() {
    let mut crew = full().over_ground();
    let gray = Rgba8::rgb(138, 142, 146);
    crew.flier.at = sim3x_avionics::demo::FIELD.moved(180.0, 3.0);
    crew.flier.heading_true = 0.0;
    crew.flier.altitude_ft = 1_200.0;
    crew.pass(0.5);
    assert_eq!(crew.painted_in(view(), gray).len(), 1);
}

#[test]
fn towers_stand_in_the_view_and_take_the_colour_of_their_alert() {
    let colours = |crew: &Crew| {
        [Theme::WHITE, Theme::YELLOW, Theme::RED].map(|colour| {
            let at = pt(layout().centre.x, layout().centre.y + 20.0);
            crew.painted_in(Rect::centred(at, 60.0, 120.0), colour)
                .iter()
                .any(|mark| mark.shape == Shape::Stroke && mark.at.len() == 2)
        })
    };
    let crew = masts(0.9);
    let alert = crew.flier.suite.hazards.terrain.unwrap();
    assert_eq!(alert.kind, HazardKind::Obstacle);
    let expected = match alert.level {
        AlertLevel::Warning => 2,
        _ => 1,
    };
    assert!(colours(&crew)[expected], "{alert:?}");
    assert!(crew.words("OBSTACLE").len() == 1 && crew.words("TERRAIN").is_empty());
}

#[test]
fn towers_far_beneath_the_aircraft_are_left_out() {
    // The first of the three stands nine hundred feet above ground at fifty.
    let shown = |altitude_ft: f64| {
        let mut crew = masts(2.6);
        crew.flier.altitude_ft = altitude_ft;
        crew.pass(2.0);
        let near = pt(layout().centre.x, layout().centre.y + 60.0);
        let marks = crew.painted_in(Rect::centred(near, 24.0, 200.0), Theme::WHITE);
        let mast = |mark: &&Mark| mark.shape == Shape::Stroke && mark.at.len() == 2;
        marks.iter().filter(mast).count()
    };
    let [near, far] = [1_930.0, 1_970.0].map(shown);
    assert!(near > far, "{near} {far}");
}

/// Where the line of the horizon lies while the wings are level.
fn level(crew: &Crew) -> f32 {
    let painted = crew.painted();
    let across = painted.iter().find(|mark| {
        let wide = mark.at.iter().map(|at| at.x);
        let wide = wide.clone().fold(f32::MIN, f32::max) - wide.fold(f32::MAX, f32::min);
        mark.shape == Shape::Stroke && mark.colour == Theme::WHITE && wide > view().w
    });
    across.unwrap().middle().y
}

#[test]
fn ground_in_conflict_is_shaded_in_the_colour_of_its_alert() {
    let crew = ridge(1_100.0, 90.0);
    let alert = crew.flier.suite.hazards.terrain.unwrap();
    assert_eq!(alert.kind, HazardKind::Terrain);
    let colour = if alert.level == AlertLevel::Warning {
        Theme::RED
    } else {
        Theme::YELLOW
    };
    let shade = Theme::with_alpha(colour, 150);
    let shaded = crew.painted_in(view(), shade);
    // The ridge ahead lies across the whole view and stands above the level of the aircraft.
    assert!(shaded.len() > 40, "{} slices", shaded.len());
    let highest = |mark: &Mark| mark.at.iter().map(|at| at.y).fold(f32::MAX, f32::min);
    let ahead = shaded
        .iter()
        .find(|mark| (mark.middle().x - layout().centre.x).abs() < 12.0);
    assert!(highest(ahead.unwrap()) < level(&crew));
    assert_eq!(crew.words("TERRAIN").len(), 1);
    assert!(full().over_ground().painted_in(view(), shade).is_empty());
}

#[test]
fn only_the_ground_that_threatens_is_shaded() {
    let shade = |crew: &Crew| {
        let marks = [Theme::RED, Theme::YELLOW]
            .map(|colour| crew.painted_in(view(), Theme::with_alpha(colour, 150)));
        marks.concat()
    };
    let ends = |marks: &[Mark]| {
        let across = marks.iter().map(|mark| mark.middle().x);
        [
            across.clone().fold(f32::MAX, f32::min),
            across.fold(f32::MIN, f32::max),
        ]
    };
    // The ridge lies square across the way.
    let [left, right] = ends(&shade(&ridge(1_100.0, 90.0)));
    assert!(left < view().x + 60.0 && right > view().right() - 60.0);
    // This hill rises to the right of it.
    let mut crew = full().over_ground();
    crew.flier.at = FIELD.moved(270.0, 28.5);
    crew.flier.altitude_ft = 880.0;
    crew.pass(3.0);
    let [left, right] = ends(&shade(&crew));
    assert!(left > view().x + 200.0, "from {left}");
    assert!(right > view().right() - 60.0, "to {right}");
}

#[test]
fn all_traffic_of_known_height_is_in_the_view() {
    let mut crew = over_ground_with(busy_sky);
    let tracks = crew.flier.suite.hazards.traffic.len();
    assert_eq!(tracks, 5);
    // The word of the alert no longer flashes.
    crew.pass(6.0);
    let shown = |crew: &Crew| {
        let of = |colour: Rgba8, wanted: fn(&Mark) -> bool| {
            let marks = crew.painted_in(layout().between_tapes(), colour);
            marks.iter().filter(|mark| wanted(mark)).count()
        };
        let diamond = |mark: &Mark| mark.shape == Shape::Filled && mark.at.len() == 4;
        let alert = |mark: &Mark| matches!(mark.shape, Shape::Disc(_));
        [
            of(Theme::YELLOW, alert),
            of(Theme::WHITE, diamond),
            of(Theme::BLACK, diamond),
        ]
    };
    let with = shown(&crew);
    set_up(&mut crew, |pfd| pfd.traffic = false);
    let without = shown(&crew);
    // A disc, a full diamond and a hollow one: one of unknown height and one within
    // 250 feet are left out.
    let traffic = [0, 1, 2].map(|kind| with[kind] - without[kind]);
    assert_eq!(traffic, [1, 2, 1]);
}

/// The same as [`faulty`](super::faulty), over the ground its host draws.
fn over_ground_with(fault: Fault) -> Crew {
    let mut crew = full().over_ground();
    crew.flier.fault = fault;
    crew.pass(1.0);
    crew
}

fn behind(sensed: &mut Sensed) {
    let Some(fix) = sensed.gps else { return };
    // A transponder reports pressure altitude.
    let altitude_ft = sensed.air.map(|air| air.pressure_alt_ft + 100.0);
    sensed.traffic = Some(vec![Traffic {
        // Inside the fifth of a nautical mile kept free around a slow aircraft.
        at: fix.at.moved(fix.track_deg - 120.0, 0.15),
        altitude_ft,
        track_deg: Some(fix.track_deg),
        ground_speed_kt: 110.0,
        ..Traffic::default()
    }]);
}

#[test]
fn the_word_of_a_traffic_alert_flashes_for_five_seconds_and_then_stays() {
    let mut crew = full().over_ground();
    crew.flier.fault = behind;
    // How often it is gone and there in each second.
    let mut seen = [[0, 0]; 10];
    for step in 0..100_usize {
        crew.pass(0.1);
        let shown = crew.words("TRAFFIC").len();
        seen[step / 10][shown] += 1;
    }
    let [first, then] = [&seen[..5], &seen[5..]];
    assert!(
        first.iter().all(|[gone, there]| *gone > 2 && *there > 2),
        "{seen:?}"
    );
    // The time runs from when it was heard, a moment after the first look.
    assert!(
        then[0][0] <= 3 && then[1..].iter().all(|[gone, _]| *gone == 0),
        "{seen:?}"
    );
    crew.flier.fault = |sensed| sensed.traffic = Some(Vec::new());
    crew.pass(1.0);
    assert!(crew.words("TRAFFIC").is_empty());
}

/// Whether an arrow on the plate of an alert points to the left; none without an arrow.
fn arrow(crew: &Crew, word: &str) -> Option<bool> {
    let word = crew.words(word)[0].middle();
    let plate = Rect::centred(word, 130.0, 18.0);
    let mut marks = [Theme::BLACK, Theme::WHITE]
        .map(|ink| crew.painted_in(plate, ink))
        .concat();
    marks.retain(|mark| mark.shape == Shape::Filled && mark.at.len() == 3);
    marks.first().map(|mark| mark.middle().x < word.x)
}

#[test]
fn an_arrow_points_to_traffic_out_of_the_view() {
    let arrow = |mut crew: Crew| {
        crew.pass(6.0);
        arrow(&crew, "TRAFFIC")
    };
    assert_eq!(arrow(over_ground_with(behind)), Some(true), "to the left");
    assert_eq!(arrow(over_ground_with(busy_sky)), None, "it is in the view");
}

/// The nose far to the right or to the left of the way the aircraft goes.
fn nose_aside(crew: &mut Crew, right: bool) {
    crew.flier.fault = if right { nose_right } else { nose_left };
    crew.pass(0.5);
}

fn nose_right(sensed: &mut Sensed) {
    turn_nose(sensed, 70.0);
}

fn nose_left(sensed: &mut Sensed) {
    turn_nose(sensed, -70.0);
}

fn turn_nose(sensed: &mut Sensed, by_deg: f64) {
    if let Some(heading) = sensed
        .attitude
        .as_mut()
        .and_then(|a| a.heading_deg.as_mut())
    {
        *heading = (*heading + by_deg).rem_euclid(360.0);
    }
}

#[test]
fn an_arrow_points_to_ground_and_to_towers_out_of_the_view() {
    for (mut crew, word) in [(ridge(1_100.0, 90.0), "TERRAIN"), (masts(0.9), "OBSTACLE")] {
        assert_eq!(arrow(&crew, word), None, "{word} is in the view");
        for (right, to_the_left) in [(true, true), (false, false)] {
            nose_aside(&mut crew, right);
            assert_eq!(arrow(&crew, word), Some(to_the_left), "{word}");
        }
    }
}

#[test]
fn gates_are_magenta_white_or_green_after_what_they_belong_to() {
    let mut crew = approaching("R09", 7.2, 0.0, 2_000.0);
    assert!(gates(&crew, Theme::MAGENTA).len() >= 4 - gates(&crew, Theme::WHITE).len());
    assert!(!gates(&crew, Theme::MAGENTA).is_empty());
    crew = approaching("R09", 7.0, 0.0, 2_000.0);
    assert!(
        !gates(&crew, Theme::WHITE).is_empty(),
        "of the leg after this"
    );
    crew = approaching("I09", 9.0, 0.0, 1_900.0);
    follow_localizer(&mut crew);
    assert!(gates(&crew, Theme::GREEN).len() >= 4);
    assert!(gates(&crew, Theme::MAGENTA).is_empty());
}

#[test]
fn the_view_lies_beneath_the_tapes() {
    let crew = approaching("R09", 11.5, 0.45, 2_100.0);
    let painted = crew.painted();
    let last_gate = painted.iter().rposition(|mark| {
        mark.colour == Theme::MAGENTA && mark.shape == Shape::Outline && mark.at.len() == 4
    });
    let tape = painted
        .iter()
        .position(|mark| mark.shape == Shape::Word("TAS".to_owned()));
    assert!(last_gate.unwrap() < tape.unwrap());
}

#[test]
fn a_band_of_the_other_half_stays_in_the_view() {
    let area = view();
    let foot = pt(layout().centre.x + 400.0, area.bottom() - 6.0);
    let head = pt(layout().centre.x + 400.0, area.y + 6.0);
    let last_over = |crew: &Crew, at: sim_glass::Point| {
        let painted = crew.painted();
        let filled = painted.iter().filter(|mark| mark.shape == Shape::Filled);
        let over = filled.filter(|mark| inside(&mark.at, at));
        over.map(|mark| mark.colour).next_back().unwrap()
    };
    // The plain scale is closer, and shows the horizon for longer.
    for (mut crew, pitch) in [(full().over_ground(), 40.0), (full(), 85.0)] {
        hold_attitude(&mut crew, 0.0, pitch);
        assert_eq!(last_over(&crew, foot), Theme::GROUND_FAR, "{pitch}");
        hold_attitude(&mut crew, 0.0, -pitch);
        assert_eq!(last_over(&crew, head), Theme::SKY_LOW, "{pitch}");
    }
}

/// Over drawn terrain, where the lines of the view must lie on the picture.
fn over_terrain(roll: f64, pitch: f64) -> Crew {
    let mut crew = full().over_ground();
    hold_attitude(&mut crew, roll, pitch);
    crew
}

/// How often the line of the horizon shows, and a band of the ground or of the sky in its
/// stead. All of them reach across the whole view.
pub(super) fn horizons(crew: &Crew) -> [usize; 3] {
    let painted = crew.painted();
    let count = |shape: Shape, colour: Rgba8| {
        let same = |mark: &&Mark| mark.shape == shape && mark.colour == colour;
        let across = |mark: &&Mark| {
            let xs = mark.at.iter().map(|at| at.x);
            xs.clone().fold(f32::MIN, f32::max) - xs.fold(f32::MAX, f32::min) > view().w
        };
        painted.iter().filter(same).filter(across).count()
    };
    [
        count(Shape::Stroke, Theme::WHITE),
        count(Shape::Filled, Theme::GROUND_FAR),
        count(Shape::Filled, Theme::SKY_LOW),
    ]
}

#[test]
fn over_drawn_terrain_the_horizon_or_a_band_in_its_stead_always_shows() {
    let missed: Vec<_> = (-100..=100_i32)
        .map(|half| f64::from(half) / 2.0)
        .filter(|pitch| horizons(&over_terrain(0.0, *pitch)).iter().sum::<usize>() != 1)
        .collect();
    assert!(missed.is_empty(), "nose at {missed:?}");
}

/// Whether `at` is inside the polygon `corners`.
fn inside(corners: &[sim_glass::Point], at: sim_glass::Point) -> bool {
    let next = corners.iter().cycle().skip(1);
    let crossed = corners.iter().zip(next).filter(|(a, b)| {
        (a.y > at.y) != (b.y > at.y) && at.x < (b.x - a.x) * (at.y - a.y) / (b.y - a.y) + a.x
    });
    crossed.count() % 2 == 1
}

#[test]
fn a_busy_view_fits_in_its_scene() {
    let mut crew = masts(2.6);
    crew.flier.fault = busy_sky;
    crew.pass(1.0);
    let scenes = crew.frame().sheets.iter().flat_map(|sheet| &sheet.scenes);
    let largest = scenes.map(|slot| slot.scene.len()).max().unwrap();
    assert!(largest < 48 * 1_024, "{largest} of 65536 bytes");
    // Close to the runway its numbers, centreline and box are drawn as well.
    let mut crew = approaching("R09", 1.5, 0.0, 420.0);
    crew.flier.fault = busy_sky;
    crew.pass(1.0);
    for crew in [crew, masts(2.6)] {
        let commands = super::super::painted::most_commands(crew.frame());
        assert!(commands < 3_000, "{commands} of 4096 commands");
    }
}
