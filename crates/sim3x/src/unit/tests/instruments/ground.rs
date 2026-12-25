//! The view through the windscreen gives way to a plain sky and ground wherever the ground is
//! not known.

use sim_glass::{Rect, Rgba8, Theme, pt};

use sim3x_avionics::demo::VARIATION_DEG;
use sim3x_avionics::earth::LatLon;

use super::super::album::instruments::{approaching, busy_sky, masts, ridge};
use super::super::painted::{Mark, Shape};
use super::outside::{BOARD, NET, asks_for_terrain, horizons, view};
use super::{Crew, full, layout};
use crate::unit::HostTerrain;

/// The line of the horizon over a plain ground and a plain sky.
const COVERED: [usize; 3] = [1, 1, 1];
/// The same over the host's picture.
const OPEN: [usize; 3] = [1, 0, 0];

/// A crew over ground its host has drawn whole.
fn over_whole_ground() -> Crew {
    let crew = full().over_ground();
    assert_eq!(horizons(&crew), OPEN);
    crew
}

/// The place `nm` ahead, `side` degrees right of the nose.
fn ahead(crew: &Crew, side: f64, nm: f64) -> LatLon {
    let sensed = &crew.flier.suite.sensed;
    let nose = sensed.attitude.unwrap().heading_deg.unwrap() + VARIATION_DEG;
    sensed.gps.unwrap().at.moved(nose + side, nm)
}

fn net(crew: &Crew) -> bool {
    !crew.painted_in(view(), NET).is_empty()
}

/// The picture of a host does not show what it lacks. The display goes on asking for it, or
/// it would never become whole.
#[test]
fn a_picture_of_the_ground_that_is_not_whole_is_covered_and_asked_for_all_the_same() {
    let mut crew = full();
    let of_host = |crew: &mut Crew, terrain| {
        crew.unit.set_terrain(terrain);
        crew.look();
        (asks_for_terrain(crew.frame()), horizons(crew), net(crew))
    };
    let turns = [
        (HostTerrain::Absent, (false, COVERED, false)),
        (HostTerrain::Coming, (true, COVERED, false)),
        (HostTerrain::Whole, (true, OPEN, true)),
        (HostTerrain::Coming, (true, COVERED, false)),
    ];
    for (terrain, seen) in turns {
        assert_eq!(of_host(&mut crew, terrain), seen, "{terrain:?}");
    }
}

/// All that the display draws, without the pictures it asks its host for.
fn scenes(crew: &Crew) -> Vec<Vec<u8>> {
    let sheets = crew.frame().sheets.iter();
    let slots = sheets.flat_map(|sheet| &sheet.scenes);
    slots.map(|slot| slot.scene.clone()).collect()
}

/// The parts the synthetic view has: the net, the marker of the flight path, the boxes of the
/// way ahead, an airport's sign and the number of a runway, traffic, a tower and the shading
/// of dangerous ground.
fn parts(crew: &Crew) -> [bool; 8] {
    let any = |colour: Rgba8, wanted: fn(&Mark) -> bool| {
        let marks = crew.painted_in(view(), colour);
        marks.iter().any(wanted)
    };
    let dangers = [Theme::RED, Theme::YELLOW];
    let below = layout().centre;
    let ahead = Rect::centred(pt(below.x, below.y + 20.0), 60.0, 120.0);
    let mast = |mark: &Mark| mark.shape == Shape::Stroke && mark.at.len() == 2;
    [
        any(NET, |_| true),
        any(Theme::GREEN, |mark| matches!(mark.shape, Shape::Ring(_))),
        any(Theme::MAGENTA, |mark| {
            mark.shape == Shape::Outline && mark.at.len() == 4
        }),
        any(BOARD, |_| true),
        crew.reads("09", Theme::WHITE),
        any(Theme::YELLOW, |mark| matches!(mark.shape, Shape::Disc(_))),
        dangers.map(|colour| crew.painted_in(ahead, colour).iter().any(mast)) != [false; 2],
        dangers.map(|colour| any(Theme::with_alpha(colour, 150), |_| true)) != [false; 2],
    ]
}

/// Without its ground the synthetic view is off as a whole, as if the crew had switched it
/// off: symbols of what is outside, over a plain brown, would tell of ground that is not there.
#[test]
fn nothing_of_the_synthetic_view_is_left_without_its_ground() {
    let crews: [fn() -> Crew; 4] = [
        || approaching("R09", 7.4, 0.0, 2_000.0),
        || approaching("R09", 1.5, 0.0, 420.0),
        || masts(0.9),
        || ridge(1_100.0, 90.0),
    ];
    let lost: [fn(&mut Crew); 5] = [
        |crew| crew.unit.set_terrain(HostTerrain::Absent),
        |crew| crew.unit.set_terrain(HostTerrain::Coming),
        |crew| crew.flier.world.uncharted = vec![(crew.flier.at, 1.0)],
        |crew| crew.flier.fault = |sensed| sensed.gps = None,
        |crew| {
            crew.flier.fault = |sensed| sensed.attitude.as_mut().unwrap().heading_deg = None;
        },
    ];
    let mut seen = [false; 8];
    for make in crews {
        let mut crew = make();
        crew.flier.fault = busy_sky;
        crew.pass(1.0);
        for (seen, now) in seen.iter_mut().zip(parts(&crew)) {
            *seen |= now;
        }
        for (index, lose) in lost.iter().enumerate() {
            let mut crew = make();
            crew.flier.fault = busy_sky;
            lose(&mut crew);
            // Longer than an answer about the ground must last.
            crew.pass(3.0);
            crew.look();
            let left = scenes(&crew);
            crew.flier.suite.settings.pfd.synthetic_vision = false;
            crew.look();
            assert!(left == scenes(&crew), "loss {index}");
            assert_eq!(parts(&crew), [false; 8], "loss {index}");
        }
    }
    assert_eq!(seen, [true; 8], "each part is there with the ground");
}

/// A crew flying towards something, and the word that warns of it.
type Danger = (fn() -> Crew, &'static str);

/// Alerts go by the heights aboard. A picture that is late, flat or not there at all keeps
/// none away and delays none.
#[test]
fn ground_and_masts_ahead_alert_whatever_the_picture_of_the_ground_shows() {
    let dangers: [Danger; 2] = [
        (|| ridge(1_100.0, 90.0), "TERRAIN"),
        (|| masts(0.9), "OBSTACLE"),
    ];
    for (make, word) in dangers {
        let warned = |terrain| {
            let mut crew = make();
            crew.unit.set_terrain(terrain);
            // High above the danger, and down to it again.
            crew.flier.altitude_ft += 4_000.0;
            crew.pass(3.0);
            assert_eq!(crew.flier.suite.hazards.terrain, None);
            crew.flier.altitude_ft -= 4_000.0;
            let alerts = [(); 12].map(|()| {
                crew.pass(0.25);
                let alert = crew.flier.suite.hazards.terrain;
                assert_eq!(alert.is_some(), !crew.words(word).is_empty());
                alert
            });
            assert_eq!(horizons(&crew) == OPEN, terrain == HostTerrain::Whole);
            alerts
        };
        let whole = warned(HostTerrain::Whole);
        assert!(whole.iter().any(Option::is_some), "{word}");
        assert_eq!(warned(HostTerrain::Coming), whole, "{word}");
        assert_eq!(warned(HostTerrain::Absent), whole, "{word}");
    }
}

#[test]
fn ground_not_known_here_or_ahead_covers_the_view() {
    let places = [
        (0.0, 0.0, COVERED),
        (0.0, 1.5, COVERED),
        (-30.0, 1.5, COVERED),
        (30.0, 1.5, COVERED),
        (0.0, 8.0, OPEN),
        (180.0, 1.5, OPEN),
    ];
    for parked in [false, true] {
        for (side, nm, seen) in places {
            let mut crew = over_whole_ground();
            if parked {
                crew.flier.fault = |sensed| sensed.gps.as_mut().unwrap().ground_speed_kt = 0.0;
            }
            crew.flier.world.uncharted = vec![(ahead(&crew, side, nm), 0.2)];
            crew.pass(3.0);
            assert_eq!(horizons(&crew), seen, "{nm} NM at {side}, parked {parked}");
            assert!(asks_for_terrain(crew.frame()));
        }
    }
}

/// Longer than one look at the ground holds, and shorter than an answer must last.
const LOOK_S: f64 = 1.25;

/// What the view shows at each of the next three looks.
fn looks(crew: &mut Crew) -> [[usize; 3]; 3] {
    [(); 3].map(|()| {
        crew.pass(LOOK_S);
        horizons(crew)
    })
}

#[test]
fn the_view_does_not_come_and_go_at_the_edge_of_the_known_ground() {
    let mut crew = over_whole_ground();
    let hole = |crew: &Crew| vec![(ahead(crew, 0.0, 1.0), 0.2)];
    for look in 0..8 {
        let unknown = look % 2 == 0;
        crew.flier.world.uncharted = if unknown { hole(&crew) } else { Vec::new() };
        crew.pass(LOOK_S);
        assert_eq!(horizons(&crew), OPEN, "look {look}");
    }
    crew.flier.world.uncharted = hole(&crew);
    assert_eq!(looks(&mut crew), [OPEN, OPEN, COVERED]);
    crew.flier.world.uncharted.clear();
    assert_eq!(looks(&mut crew), [COVERED, COVERED, OPEN]);
}

#[test]
fn put_down_elsewhere_the_view_does_not_wait() {
    let mut crew = over_whole_ground();
    let here = crew.flier.at;
    let there = here.moved(0.0, 60.0);
    crew.flier.world.uncharted = vec![(there, 10.0)];
    for (at, seen) in [(there, COVERED), (here, OPEN)] {
        crew.flier.at = at;
        crew.pass(0.1);
        assert_eq!(horizons(&crew), seen);
    }
}

/// The net needs heights all around. They may come while the aircraft stands.
#[test]
fn the_net_lies_over_the_ground_as_soon_as_its_heights_are_known() {
    let mut crew = over_whole_ground();
    let here = crew.flier.at;
    let there = here.moved(0.0, 60.0);
    crew.flier.world.uncharted = vec![(there.moved(180.0, 4.0), 0.5)];
    for (known, seen) in [(false, false), (true, true)] {
        if known {
            crew.flier.world.uncharted.clear();
        }
        crew.flier.at = there;
        crew.pass(LOOK_S);
        assert_eq!((horizons(&crew), net(&crew)), (OPEN, seen));
    }
}
