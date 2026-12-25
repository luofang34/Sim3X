//! The view ahead.

use sim_glass::{MapContent, Rect, Rgba8, Theme};
use sim_glass_maps::ground_colours_ahead;
use sim3x_avionics::Command;
use sim3x_avionics::command::{Select, Setting};
use sim3x_avionics::demo::{FIELD, Flier, World, point};
use sim3x_avionics::earth::LatLon;
use sim3x_avionics::navdata::{Obstacle, PointKind};
use sim3x_avionics::sensed::{Sensed, Traffic};
use sim3x_avionics::suite::fms::{PlanCommand, PlanEdit};
use sim3x_avionics::suite::settings::PfdSetup;

use super::{Display, NEAR_PX, Printed, shaded};

/// Where the aircraft flies, how high and where to.
const COURSE: f64 = 40.0;
const HIGH_FT: f64 = 3_000.0;
/// What is seen between the tapes, beneath the plates of the alerts, pixels.
const VIEW: Rect = Rect::new(272.0, 114.0, 312.0, 226.0);

fn aircraft() -> LatLon {
    FIELD.moved(90.0, 40.0)
}

/// An aircraft beside its way, which turns not far ahead.
fn flier() -> Flier {
    let mut flier = Flier::at(90.0, 40.0, COURSE);
    let here = aircraft().moved(COURSE + 90.0, 0.03);
    let ahead = here.moved(COURSE, 1.6);
    let points = [
        ("BACK", here.moved(COURSE + 180.0, 9.0)),
        ("TURN", ahead),
        ("NEXT", ahead.moved(COURSE + 25.0, 9.0)),
    ];
    let points = points.map(|(ident, at)| {
        let mut point = point(ident, PointKind::Fix, 0.0, 0.0);
        point.at = at;
        point
    });
    flier.world = World {
        more: points.to_vec(),
        ..World::default()
    };
    flier.altitude_ft = HIGH_FT;
    for (index, point) in points.into_iter().enumerate() {
        let insert = PlanCommand::Edit(PlanEdit::Insert(index, Box::new(point)));
        flier.send(Command::Plan(insert));
    }
    flier.send(Command::Plan(PlanCommand::ActivateLeg(1)));
    flier.send(Command::Select(Select::Altitude(HIGH_FT - 60.0)));
    flier.fault = |sensed| sensed.traffic = Some(Vec::new());
    set(&mut flier, |pfd| {
        (pfd.pathways, pfd.flight_path_marker) = (false, false);
    });
    flier
}

fn set(flier: &mut Flier, change: impl FnOnce(&mut PfdSetup)) {
    let mut pfd = flier.suite.settings.pfd;
    change(&mut pfd);
    flier.send(Command::Set(Setting::Pfd(pfd)));
}

fn traffic(sensed: &mut Sensed) {
    let Some(fix) = sensed.gps else { return };
    let track = |right: f64, nm: f64, above_ft: f64, track_deg: f64| Traffic {
        at: fix.at.moved(COURSE + right, nm),
        altitude_ft: Some(fix.altitude_ft + above_ft),
        track_deg: Some(track_deg),
        ground_speed_kt: 100.0,
        ..Traffic::default()
    };
    sensed.traffic = Some(vec![
        track(-3.0, 0.8, 0.0, COURSE + 177.0),
        track(7.0, 3.0, 300.0, COURSE),
        track(-9.0, 7.0, 1_000.0, COURSE),
    ]);
}

fn masts(flier: &mut Flier) {
    let mast = |right: f64, nm: f64, lighted: bool| Obstacle {
        at: aircraft().moved(COURSE + right, nm),
        top_msl_ft: HIGH_FT - 300.0,
        height_ft: 1_200.0,
        lighted,
    };
    flier.world.obstacles = vec![mast(-8.0, 2.5, true), mast(9.0, 3.5, false)];
}

/// Every colour that can lie behind what is flown by: the ground, bare and shaded because an
/// alert is about it, and the sky.
fn grounds() -> Vec<Rgba8> {
    /// How much the shade covers.
    const ALERT: u8 = 150;
    let bare = ground_colours_ahead();
    let alerts = [Theme::YELLOW, Theme::RED].map(|colour| Theme::with_alpha(colour, ALERT));
    let alerts = alerts.into_iter();
    let shades = alerts.flat_map(|shade| bare.iter().map(move |under| shaded(*under, shade)));
    let shades: Vec<_> = shades.collect();
    [bare, shades, vec![Theme::SKY_LOW, Theme::SKY_HIGH]].concat()
}

/// What is added to the view, how, and what the guide prints it in when that shows less on
/// some ground.
type Thing = (&'static str, fn(&mut Flier), Option<Printed>);

const THINGS: [Thing; 4] = [
    (
        "the gates",
        |flier| set(flier, |pfd| pfd.pathways = true),
        Some(Printed {
            colours: [[182, 80, 163], [33, 7, 20]],
            page: 333,
        }),
    ),
    (
        "the marker",
        |flier| set(flier, |pfd| pfd.flight_path_marker = true),
        None,
    ),
    ("traffic", |flier| flier.fault = traffic, None),
    ("masts", masts, None),
];

#[test]
fn what_is_flown_by_shows_on_every_ground_ahead() {
    let mut bare = Display::new(flier());
    let mut failures = Vec::new();
    for (name, add, printed) in THINGS {
        let mut with = flier();
        add(&mut with);
        let mut with = Display::new(with);
        let mut needed = printed.is_none();
        let frames = [&mut bare, &mut with].map(|display| display.frame(aircraft()));
        for ground in grounds() {
            let mut pictures = [&mut bare, &mut with].into_iter().zip(&frames);
            let mut picture = || {
                let (display, frame) = pictures.next().unwrap();
                let mut maps = frame.maps();
                let map = maps.find(|map| matches!(map.content, MapContent::Conformal(_)));
                display.picture(frame, map.unwrap(), ground)
            };
            let [without, picture] = [picture(), picture()];
            let own = |at: &[i32; 2]| picture.at(*at) != without.at(*at);
            let [left, top] = [VIEW.x as i32, VIEW.y as i32];
            let places = (0..VIEW.h as i32).flat_map(|y| (0..VIEW.w as i32).map(move |x| [x, y]));
            let drawn = places.map(|[x, y]| [left + x, top + y]).filter(own);
            assert!(drawn.count() > 60, "{name} are in the view");
            let lost = picture.lost(VIEW, NEAR_PX).into_iter().filter(own).count();
            if lost == 0 {
                continue;
            }
            if printed.is_some_and(|printed| printed.is_lost_on(picture.ground)) {
                needed = true;
            } else {
                failures.push(format!("{ground:?}: {lost} of {name}"));
            }
        }
        let page = printed.map(|printed| printed.page);
        assert!(needed, "{name} show everywhere, unlike on p. {page:?}");
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
