//! Where the pages of the terrain and of the traffic have what they show.

use sim_glass::{Point, Rect, Theme, pt};

use sim3x_avionics::command::AlertCommand;
use sim3x_avionics::navdata::Obstacle;
use sim3x_avionics::sensed::Sensed;

use super::super::album::show_page;
use super::super::crew::Crew;
use super::super::drawn::{on_screen, projection};
use super::super::hazards::{among, other, over_hills, silence};
use super::super::ink::{Fill, Ink};
use super::super::painted::Shape;
use super::{assert_near, from, placed};
use crate::unit::act::Page;
use crate::unit::painter::SCREEN;
use crate::unit::screen;

/// The only filled shape within `area` that `wanted` accepts.
fn filled(crew: &Crew, area: Rect, wanted: impl Fn(&Fill) -> bool) -> Rect {
    let mut fills = Ink::of(crew.frame()).fills;
    fills.retain(|fill| area.contains(fill.at) && wanted(fill));
    let [fill] = &fills[..] else {
        panic!("{fills:?}");
    };
    fill.over
}

/// Page 218: the map above and the ground seen from the side beneath it are equally high, and
/// the scale stands at the left edge, thirty pixels above the foot of the map.
#[test]
fn the_ground_seen_from_the_side_has_half_of_the_page() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Terrain);
    let page = Rect::new(720.0, 60.0, 560.0, 652.0);
    let map = projection(&crew).rect;
    assert_near("map", from(page, map), [0.0, 0.0, 560.0, 328.0]);
    let beside = Rect::new(map.x, map.bottom() - 90.0, 71.0, 90.0);
    let red = filled(&crew, beside, |fill| fill.colour == Theme::RED);
    assert_near("red", from(map, red), [54.0, 253.0, 17.0, 16.0]);
    let edge = Rect::new(page.x, map.bottom() - 1.0, page.w, 3.0);
    let edge = filled(&crew, edge, |fill| fill.over.w > 500.0 && fill.over.h < 3.0);
    assert_near("edge", from(page, edge), [0.0, 328.0, 560.0, 1.0]);
}

/// The aircraft stands in the middle of the heights at the left, whatever its own is.
#[test]
fn the_ground_seen_from_the_side_is_measured_from_the_aircraft() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Terrain);
    // Five nautical miles, as in the figure.
    crew.unit.state.map.zoom(-1);
    for (altitude_ft, lowest, highest) in [(5_000.0, "2000", "8000"), (9_000.0, "6000", "12000")] {
        crew.flier.altitude_ft = altitude_ft;
        crew.pass(0.5);
        assert!((crew.unit.state.map.scale_nm() - 5.0).abs() < 1e-9);
        let side = Rect::new(720.0, 388.0, 560.0, 324.0);
        let own = filled(&crew, side, |fill| {
            fill.colour == Theme::WHITE && fill.corners == 3
        });
        assert_near("aircraft", from(side, own), [65.0, 146.0, 16.0, 10.0]);
        let ink = Ink::of(crew.frame());
        let height = |text: &str| {
            let mut words = ink.words_in(side).filter(|word| word.text == text);
            words.next().unwrap().at
        };
        let [low, high] = [lowest, highest].map(height);
        assert_near(
            "heights",
            [low.x - side.x, high.y - side.y, low.y - high.y, 0.0],
            [51.0, 9.0, 284.0, 0.0],
        );
    }
}

/// Page 237: the outer ring, with what it stands for beside it, and the aircraft.
#[test]
fn the_rings_leave_room_for_what_they_stand_for() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Traffic);
    let page = screen::panes(&crew.flier.suite, true).page.unwrap();
    let marks = crew.painted_in(page, Theme::WHITE);
    let quarters = marks
        .iter()
        .filter(|mark| mark.shape == Shape::Filled && mark.at.len() == 4);
    let quarters: Vec<_> = quarters.map(|mark| mark.middle()).collect();
    let centre = pt(page.centre().x, page.y + 308.5);
    for (x, y) in [(0.0, -215.0), (215.0, 0.0), (0.0, 215.0), (-215.0, 0.0)] {
        let at = pt(centre.x + x, centre.y + y);
        let mut off = quarters
            .iter()
            .map(|mark| (mark.x - at.x).hypot(mark.y - at.y));
        assert!(off.any(|off| off <= 1.0), "{at:?} of {quarters:?}");
    }
    let own = filled(&crew, Rect::centred(centre, 9.0, 9.0), |fill| {
        fill.corners > 12
    });
    let around = Rect::centred(centre, 42.0, 42.0);
    assert_near("aircraft", from(around, own), [0.0, 3.4, 42.0, 35.7]);
    let beside = Rect::new(centre.x + 168.0, centre.y - 191.0, 36.0, 21.0);
    let plate = filled(&crew, beside, |fill| fill.colour == Theme::BLACK);
    let corner = [plate.x - centre.x, plate.bottom() - centre.y];
    assert_near(
        "range",
        [corner[0], corner[1], plate.h, 0.0],
        [170.5, -170.5, 19.0, 0.0],
    );
}

/// How far out the dashed rings in `window` are.
fn rings(crew: &Crew, window: Rect) -> Vec<(Point, f32)> {
    let arcs = Ink::of(crew.frame()).arcs.into_iter();
    let mut rings: Vec<(Point, f32)> = arcs
        .filter(|arc| window.contains(arc.at) && arc.colour == Theme::WHITE)
        .map(|arc| (arc.at, arc.radius))
        .collect();
    rings.sort_by(|a, b| a.1.total_cmp(&b.1));
    rings.dedup();
    rings
}

/// Another aircraft that comes straight toward this one, fast enough to be an alert.
fn closing(sensed: &mut Sensed, right_deg: f64, nm: f64) {
    const TOWARD_KT: f64 = 900.0;
    let own_kt = sensed.gps.unwrap().ground_speed_kt;
    let mut traffic = other(sensed, "N1", [nm, right_deg, 300.0]);
    let toward = (right_deg + 180.0).to_radians();
    let along = own_kt + TOWARD_KT * toward.cos();
    let across = TOWARD_KT * toward.sin();
    traffic.track_deg = traffic
        .track_deg
        .map(|deg| deg + across.atan2(along).to_degrees());
    traffic.ground_speed_kt = along.hypot(across);
    sensed.traffic = Some(vec![traffic]);
}

/// Pages 222 and 228: the window stands over the name in the bar of the page, a mile is twenty
/// pixels in that of the terrain and thirty in that of the traffic, and the aircraft stands
/// lower in the one that looks ahead. The picture of page 222 is pressed together in its
/// height; its rings, which are round on the display, tell by how much.
#[test]
fn the_windows_of_the_alerts_lie_as_in_the_figures() {
    let near = |sensed: &mut Sensed| closing(sensed, -100.0, 1.78);
    let page = Rect::new(720.0, 60.0, 560.0, 686.0);
    for (crew, command, title, down, mile) in [
        (
            over_hills(),
            AlertCommand::SilenceTerrain,
            "Terrain",
            139.0,
            20.0,
        ),
        (
            among(near),
            AlertCommand::SilenceTraffic,
            "Traffic",
            99.5,
            30.0,
        ),
    ] {
        assert!(crew.offers(|act| *act == silence(command)), "{title}");
        let place = placed(&crew, page, |act| *act == silence(command));
        assert_near(title, place, [1.0, 508.0, 155.0, 177.0]);
        let window = Rect::new(page.x + place[0], page.y + place[1], place[2], place[3]);
        let ink = Ink::of(crew.frame());
        let head = Rect::new(window.x, window.y, window.w, 24.0);
        let word = ink.words_in(head).find(|word| word.text == title).unwrap();
        assert!((word.at.y - window.y - 14.0).abs() < 1.0, "{word:?}");
        let own = [77.5, down];
        let rings = rings(&crew, window);
        assert!(rings.len() > 2, "{title}: {rings:?}");
        for (count, (at, ring)) in (1..=rings.len() as u8).zip(&rings) {
            let off = [at.x - window.x - own[0], at.y - window.y - own[1]];
            assert!(off.iter().all(|off| off.abs() < 1.5), "{title}: {off:?}");
            assert!(
                (ring - f32::from(count) * mile).abs() < 0.1,
                "{title}: {ring}"
            );
        }
    }
}

/// The altitude of an alert stands above or beneath it, and it is read wherever that is. No
/// more is taken in than that needs.
#[test]
fn an_alert_is_in_the_window_with_its_altitude_wherever_it_is() {
    type Heard = fn(&mut Sensed);
    let heard: [(f32, Heard); 5] = [
        (30.0, |sensed| closing(sensed, 0.0, 1.4)),
        (20.0, |sensed| closing(sensed, 0.0, 1.9)),
        (20.0, |sensed| closing(sensed, 90.0, 2.4)),
        (15.0, |sensed| closing(sensed, 180.0, 2.8)),
        (12.0, |sensed| closing(sensed, 45.0, 5.0)),
    ];
    for (mile, heard) in heard {
        let crew = among(heard);
        let place = placed(&crew, SCREEN, |act| {
            *act == silence(AlertCommand::SilenceTraffic)
        });
        let window = Rect::new(place[0], place[1], place[2], place[3]);
        let body = window.split_top(24.0).1.inset(2.0);
        let words = crew.painted_in(body, Theme::YELLOW);
        let altitude = Shape::Word("+03".to_owned());
        let word = words.iter().find(|mark| mark.shape == altitude).unwrap();
        let clear = body.inset(5.0);
        assert!(
            clear.contains(word.middle()),
            "{mile}: {word:?} in {body:?}"
        );
        let rings = rings(&crew, window);
        assert!((rings[0].1 - mile).abs() < 0.1, "{mile}: {rings:?}");
    }
}

/// Pages 222 and 257: the words over the attitude stand as far beside its middle as there. On
/// the full screen both are farther out, as the tapes are.
#[test]
fn the_words_of_the_alerts_stand_beside_the_middle_as_in_the_figures() {
    let near = |sensed: &mut Sensed| closing(sensed, -100.0, 1.78);
    for (mut crew, word, aside) in [
        (over_hills(), "TERRAIN", [-87.0, -103.0]),
        (among(near), "TRAFFIC", [75.0, 100.5]),
    ] {
        for (middle, aside) in [439.0, 719.0].into_iter().zip(aside) {
            // The word of the traffic flashes at first.
            let shown = (0..8).any(|_| {
                crew.pass(0.25);
                !crew.words(word).is_empty()
            });
            assert!(shown, "{word}");
            let at = crew.words(word)[0].middle();
            assert!((at.x - middle - aside).abs() < 1.0, "{word}: {at:?}");
            crew.unit.state.toggle_split();
        }
    }
}

/// Page 219 has the symbols of obstacles pixel by pixel, page 218 one of them as large as the
/// display shows it, 1.27 times that. A mast stands on wider feet than a tent.
#[test]
fn an_obstacle_is_as_large_as_in_the_figures() {
    let mut crew = Crew::aboard();
    show_page(&mut crew, Page::Terrain);
    let mut size = |height_ft: f64, corners: usize| {
        let obstacle = Obstacle {
            at: crew.flier.at.moved(crew.flier.heading_true, 0.8),
            top_msl_ft: 9_000.0,
            height_ft,
            lighted: false,
        };
        crew.unit.cache.around.obstacles = vec![obstacle];
        crew.look();
        let map = projection(&crew);
        let foot = on_screen(&map, obstacle.at);
        let around = Rect::centred(pt(foot.x, foot.y - 14.0), 40.0, 40.0);
        let wanted = |fill: &Fill| {
            fill.colour == Theme::RED && fill.corners == corners && fill.over.w > 10.0
        };
        let over = filled(&crew, around, wanted);
        [over.w, over.h]
    };
    for (size, figure) in [
        (size(400.0, 6), [18.3, 14.6]),
        (size(1_400.0, 8), [20.8, 25.5]),
    ] {
        let near = size.iter().zip(figure).all(|(a, b)| (a - b).abs() < 0.2);
        assert!(near, "{size:?} {figure:?}");
    }
}
