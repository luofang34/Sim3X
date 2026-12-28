//! The flight instruments where the wide engine strip leaves them a narrower pane.

use sim_glass::{Rect, pt};

use sim3x_avionics::aircraft::n642sp;
use sim3x_avionics::command::{AlertCommand, Command};
use sim3x_avionics::demo::Flier;

use super::super::album::instruments::cautions;
use super::super::crew::Crew;
use super::layout;
use crate::unit::act::Act;
use crate::unit::painter::SCREEN;
use crate::unit::pfd::Layout;
use crate::unit::screen::panes;

/// In the air with alerts, beside the wide strip.
fn beside_wide_strip() -> Crew {
    let mut crew = Crew::aboard();
    crew.flier = Flier::touring_in(n642sp());
    crew.flier.fault = cautions;
    crew.pass(2.0);
    crew
}

fn at(crew: &Crew, split: bool) -> Layout {
    Layout::new(panes(&crew.flier.suite, split).instruments)
}

/// The window of the alerts: a touch on it answers them.
fn alerts(crew: &Crew) -> Rect {
    let seen = Command::Alert(AlertCommand::Acknowledge);
    let mut hits = crew.unit.hits.iter();
    let window = hits.find(|hit| match &hit.action {
        Act::Send(command) => *command == seen,
        Act::All(acts) => acts.contains(&Act::Send(seen.clone())),
        _ => false,
    });
    window.unwrap().rect
}

#[test]
fn the_tapes_and_the_alerts_keep_their_distance_from_the_edges_of_the_half() {
    let mut usual = Crew::aboard();
    usual.flier.fault = cautions;
    usual.pass(2.0);
    let edges = |crew: &Crew| {
        let at = at(crew, true);
        let area = at.area;
        let window = alerts(crew);
        [
            at.airspeed.x - area.x,
            area.right() - at.altitude.right(),
            area.right() - at.vertical.right(),
            area.right() - window.right(),
            window.w,
        ]
    };
    let narrow = beside_wide_strip();
    assert_eq!(edges(&narrow), edges(&usual));
    assert_eq!(edges(&narrow), [8.5, 32.5, 6.5, 7.5, 134.5]);
    // So they stand nearer to the compass.
    let from = |crew: &Crew| alerts(crew).x - at(crew, true).compass.x;
    assert_eq!((from(&usual), from(&narrow)), (138.5, 124.5));
}

#[test]
fn the_windows_beside_the_compass_leave_the_boxes_round_it_their_place() {
    let mut crew = beside_wide_strip();
    crew.flier.fault = |_| {};
    crew.pass(2.0);
    assert!(crew.flier.suite.alerts.crew.is_empty());
    let narrow = at(&crew, false);
    let suite = &crew.flier.suite;
    for at in [narrow, layout()] {
        let [left, right] = at.insets(suite);
        // The wind and the minimums reach 249 pixels from the middle.
        assert!(left.right() <= at.compass.x - 253.0, "{left:?}");
        assert!(right.x >= at.compass.x + 253.0, "{right:?}");
        assert_eq!(left.x - at.area.x, at.area.right() - right.right());
    }
    let widths = |at: Layout| at.insets(suite).map(|window| window.w);
    assert_eq!((widths(layout()), widths(narrow)), ([299.0; 2], [271.0; 2]));
    assert!(SCREEN.contains(pt(narrow.area.right() - 1.0, narrow.compass.y)));
}

#[test]
fn in_a_wider_half_the_tapes_stay_beside_the_attitude_indicator() {
    let tapes = |wide: f32| {
        let at = Layout::new(Rect::new(0.0, 60.0, wide, 686.0));
        [at.airspeed.x, at.altitude.x].map(|x| x - at.centre.x)
    };
    assert_eq!(tapes(561.0), [-272.0, 151.0]);
    assert_eq!(tapes(640.0), tapes(561.0));
    assert_eq!(tapes(533.0), [-258.0, 137.0]);
}
