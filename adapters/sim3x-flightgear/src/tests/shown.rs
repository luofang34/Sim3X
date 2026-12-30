//! Which way things go on the display, held against the properties of FlightGear: a sense
//! that is turned round somewhere between looks right to each part alone.

use sim_glass::Theme;
use sim3x_avionics::Suite;
use sim3x_avionics::aircraft::c172s;
use sim3x_avionics::command::{Command, NavCommand, RadioCommand, TunerId};
use sim3x_avionics::demo::World;
use sim3x_avionics::sensed::{Servos as Report, Yoke};
use sim3x_avionics::suite::afcs::AfcsKey;
use sim3x_avionics::suite::nav::NavSource;

use super::Tree;
use super::flown::{Aircraft, DT_S};
use crate::{Sensing, Servos};

#[path = "../../../sim3x-aircraft/src/tests/shown/screen.rs"]
mod screen;

use screen::{ALL, Page, Screen};

/// The avionics of the aircraft in `tree`, and the database they know.
struct Aboard {
    suite: Suite,
    world: World,
    sensing: Sensing,
}

impl Aboard {
    fn of(tree: &Tree) -> Self {
        let mut aboard = Self {
            suite: Suite::new(c172s("N642SP")),
            world: World::default(),
            sensing: Sensing::default(),
        };
        aboard.read(tree, Servos::default().report(Yoke::default()));
        aboard
    }

    /// A second of the avionics with the readings of `tree`.
    fn read(&mut self, tree: &Tree, servos: Report) {
        for _ in 0..50 {
            let record = tree.record();
            // Long after the autopilot has tested itself.
            let sensed = self.sensing.sense(&record, servos, 60.0, DT_S);
            self.suite.step(sensed, DT_S, &self.world);
        }
    }

    fn send(&mut self, command: Command) {
        self.suite.command(command, &self.world).unwrap();
    }

    fn screen(&self) -> Screen {
        Screen::on(Page::Map, (&self.suite, &self.world))
    }
}

/// FlightGear's roll is positive with the right wing low, on which side the ground then
/// stands higher.
#[test]
fn the_horizon_rises_toward_the_lower_wing() {
    for right_wing_down_deg in [25.0, -10.0] {
        let mut tree = Tree::flying();
        tree.set("/orientation/roll-deg", right_wing_down_deg);
        let [left, right] = Aboard::of(&tree).screen().horizon();
        let rises = f64::from((left.y - right.y).atan2(right.x - left.x)).to_degrees();
        assert!((rises - right_wing_down_deg).abs() < 0.1, "{rises}");
    }
}

/// FlightGear's trim is positive nose down. The word names the trim that is wanted.
#[test]
fn the_word_of_the_trim_is_the_one_that_is_wanted() {
    for (stands, wanted, other) in [
        (0.7, "TRIM UP", "TRIM DOWN"),
        (-0.7, "TRIM DOWN", "TRIM UP"),
    ] {
        let mut aircraft = Aircraft::at(100.0);
        aircraft.follow(0.0, 2.0);
        for _ in 0..500 {
            aircraft.controls.trim = stands;
            aircraft.fly(DT_S * 1.5);
        }
        let mut aboard = Aboard::of(&aircraft.tree);
        aboard.send(Command::Afcs(AfcsKey::Autopilot));
        aboard.read(&aircraft.tree, aircraft.servos.report(Yoke::default()));
        assert!(aboard.suite.afcs.is_engaged());
        let screen = aboard.screen();
        let words = screen.words(ALL);
        assert!(words.contains(&wanted), "{wanted}: {words:?}");
        assert!(!words.contains(&other), "{other}");
    }
}

/// On the 187 radial of a localizer that leads north by five degrees the aircraft is west of
/// its line, and the bar right of the middle; on the 184 radial it is east of it.
#[test]
fn the_bar_of_a_localizer_is_on_the_side_of_the_course() {
    for (radial_deg, due) in [("187", 0.8), ("184", -0.4)] {
        let mut tree = Tree::flying();
        // Along the course, so that it lies up the display.
        tree.set("/orientation/heading-magnetic-deg", 17.0);
        for (name, value) in [
            ("in-range", "true"),
            ("nav-loc", "true"),
            ("nav-id", "IDOV"),
            ("frequencies/selected-mhz", "110.300003"),
            ("radials/target-radial-deg", "5"),
            ("radials/actual-deg", radial_deg),
        ] {
            tree.set(&format!("/instrumentation/nav[0]/{name}"), value);
        }
        let mut aboard = Aboard::of(&tree);
        let tune = RadioCommand::Active(TunerId::Nav(0), 110_300);
        aboard.send(Command::Radio(tune));
        aboard.send(Command::Nav(NavCommand::Source(NavSource::Vloc(0))));
        aboard.read(&tree, Servos::default().report(Yoke::default()));
        let shown = aboard.screen().deviation(Theme::GREEN);
        // Two degrees and a half are the way to the outer dot.
        assert!((shown - due).abs() < 0.02, "{shown} on {radial_deg}");
    }
}
