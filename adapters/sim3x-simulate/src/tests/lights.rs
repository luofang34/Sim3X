//! A display that is wired to a dimmer of the simulator's cockpit.

use std::rc::Rc;

use sim_avionics_bay::{AvionicsMaker, InstalledAvionics, PowerOn, Tail};
use sim_core::ControlWork;
use sim3x_aircraft::{LightLine, LightWiring, LineSetup, OnLine};
use sim3x_avionics::aircraft;
use sim3x_avionics::command::Setting;
use sim3x_avionics::suite::settings::BacklightControl;
use sim3x_stack::Fitting;

use super::*;
use crate::aboard::Aboard;

/// The same display with its light on the line of the panel's lights, and no unit beside it.
struct Wired(Rc<Aboard>);

impl AvionicsMaker for Wired {
    fn fits(&self, _tail: &Tail<'_>) -> bool {
        true
    }

    fn switch_on(&self, _tail: &Tail<'_>, power: PowerOn) -> Box<dyn InstalledAvionics> {
        let database = self.0.database(&power.ground);
        let suite = self.0.wake(aircraft::n642sp());
        let lights = LightWiring {
            displays: Some(OnLine {
                line: LightLine::Panel,
                setup: LineSetup::ON_28_VOLTS,
            }),
            ..LightWiring::NONE
        };
        let fitted = (suite, Fitting::default(), lights);
        let aboard = Rc::clone(&self.0);
        Box::new(FlightDeck::on(aboard, fitted, database, power))
    }
}

#[test]
fn a_display_on_a_line_follows_the_dimmer_that_the_crew_turns() {
    let aboard = Rc::new(Aboard::with(Options::default()));
    let panel = DeckPanel::new(Rc::clone(&aboard));
    let equipment = Equipment::default().with(Rc::new(Wired(aboard)), Box::new(panel));
    let mut bench = Bench::new(equipment).unwrap();
    let mut setup = suite(&bench).settings.display;
    setup.backlight_control = BacklightControl::LightBus;
    let choose = Command::Set(Setting::Display(setup));
    deck_mut(&mut bench).command(choose).unwrap();
    let mut turned = |name, percent| {
        assert!(bench.work(name, ControlWork::To(percent)));
        fly(&mut bench, 15.0);
        sensed(&bench).light_bus.unwrap()
    };
    let near = |light: f32, expected: f32| (light - expected).abs() < 0.01;
    assert!(near(turned("elec.lighting.radio", 100.0), 0.0));
    let half = turned("elec.lighting.panel", 60.0);
    assert!((0.5..0.8).contains(&half), "{half}");
    assert!(near(turned("elec.lighting.panel", 100.0), 1.0));
    assert!(near(turned("elec.lighting.panel", 0.0), 0.0));
}
